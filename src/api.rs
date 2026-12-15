//! HTTP dispatch shared by the Worker adapter and native contract tests.
//!
//! JSON shapes and problem+json URIs match the Axum service on `web-server`.
//! Path safety follows this crate's shim (`path.rs`), so `foo/../bar.rs` is
//! rejected rather than reduced to `bar.rs`.

use serde::{Deserialize, Serialize};

use crate::lookup::{lookup_file_str, lookup_folder_str};
use crate::maps;
use crate::path::{self, basename};

pub const MAX_BATCH_SIZE: usize = 256;
pub const SVG_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";
const OPENAPI_JSON: &str = include_str!("../openapi/openapi.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconKind {
    File,
    Folder,
}

#[derive(Debug, Serialize)]
pub struct IconMatch {
    pub icon_id: u64,
    pub kind: IconKind,
    pub path: String,
    pub svg_url: String,
}

#[derive(Debug, Serialize)]
pub struct IconMeta {
    pub icon_id: u64,
    pub svg_url: String,
}

#[derive(Debug, Deserialize)]
pub struct BatchRequest {
    pub entries: Vec<BatchEntry>,
}

#[derive(Debug, Deserialize)]
pub struct BatchEntry {
    pub path: String,
    pub kind: IconKind,
}

#[derive(Debug, Serialize)]
pub struct BatchResult {
    pub icon_id: Option<u64>,
    pub kind: IconKind,
    pub path: String,
    pub svg_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BatchResponse {
    pub results: Vec<BatchResult>,
}

#[derive(Debug, Serialize)]
pub struct Problem {
    pub detail: String,
    pub status: u16,
    pub title: String,
    #[serde(rename = "type")]
    pub type_: String,
}

#[derive(Debug, Clone)]
pub struct ResponseParts {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
    pub cache_control: Option<&'static str>,
}

#[derive(Debug)]
pub enum Dispatch {
    Response(ResponseParts),
    Asset { id: u64, as_svg: bool },
}

pub fn dispatch(method: &str, path: &str, query: &str, body: Option<&[u8]>) -> Dispatch {
    let method = method.to_ascii_uppercase();
    let path = normalize_path(path);

    if method == "OPTIONS" {
        return Dispatch::Response(empty(204));
    }

    match (method.as_str(), path) {
        ("GET", "/healthz") => Dispatch::Response(json(200, &serde_json::json!({"status": "ok"}))),
        ("GET", "/readyz") => Dispatch::Response(readyz()),
        ("GET", "/api-doc/openapi.json") => Dispatch::Response(ResponseParts {
            status: 200,
            content_type: "application/json",
            body: OPENAPI_JSON.as_bytes().to_vec(),
            cache_control: None,
        }),
        ("GET", "/v1/icons/file") => Dispatch::Response(lookup(IconKind::File, query)),
        ("GET", "/v1/icons/folder") => Dispatch::Response(lookup(IconKind::Folder, query)),
        ("POST", "/v1/icons/lookup") => Dispatch::Response(batch(body)),
        ("GET", p) if p.starts_with("/v1/icons/") => icon_route(p),
        ("GET" | "POST", _) => Dispatch::Response(problem(
            404,
            "https://iconator.local/problems/not-found",
            "Not found",
            "No such route",
        )),
        _ => Dispatch::Response(problem(
            405,
            "https://iconator.local/problems/method-not-allowed",
            "Method not allowed",
            format!("{method} is not allowed on {path}"),
        )),
    }
}

pub fn svg_url(id: u64) -> String {
    format!("/v1/icons/{id}/svg")
}

pub fn icon_meta(id: u64) -> ResponseParts {
    json(
        200,
        &IconMeta {
            icon_id: id,
            svg_url: svg_url(id),
        },
    )
}

pub fn svg_body(bytes: Vec<u8>) -> ResponseParts {
    ResponseParts {
        status: 200,
        content_type: "image/svg+xml",
        body: bytes,
        cache_control: Some(SVG_CACHE_CONTROL),
    }
}

pub fn icon_missing(id: u64) -> ResponseParts {
    problem(
        404,
        "https://iconator.local/problems/icon-missing",
        "Icon asset missing",
        format!("No SVG on disk for icon {id}"),
    )
}

fn readyz() -> ResponseParts {
    maps::ensure_loaded();
    let _ = lookup_file_str("src/main.rs");
    json(200, &serde_json::json!({"status": "ready"}))
}

fn lookup(kind: IconKind, query: &str) -> ResponseParts {
    let Some(path) = query_param(query, "path") else {
        return problem(
            400,
            "https://iconator.local/problems/invalid-path",
            "Invalid path",
            "path query parameter is required",
        );
    };
    if let Err(parts) = validate_lookup_path(&path) {
        return parts;
    }
    let icon_id = match kind {
        IconKind::File => lookup_file_str(&path),
        IconKind::Folder => lookup_folder_str(&path),
    };
    match icon_id {
        Some(icon_id) => json(
            200,
            &IconMatch {
                icon_id,
                kind,
                path,
                svg_url: svg_url(icon_id),
            },
        ),
        None => problem(
            404,
            "https://iconator.local/problems/not-found",
            "Icon not found",
            format!("No icon mapping for {path}"),
        ),
    }
}

fn batch(body: Option<&[u8]>) -> ResponseParts {
    let Some(body) = body else {
        return problem(
            400,
            "https://iconator.local/problems/invalid-request",
            "Invalid request",
            "JSON body is required",
        );
    };
    let request: BatchRequest = match serde_json::from_slice(body) {
        Ok(request) => request,
        Err(_) => {
            return problem(
                400,
                "https://iconator.local/problems/invalid-request",
                "Invalid request",
                "body must be JSON {\"entries\":[{\"path\",\"kind\"}]}",
            );
        }
    };
    if request.entries.len() > MAX_BATCH_SIZE {
        return problem(
            400,
            "https://iconator.local/problems/batch-too-large",
            "Batch too large",
            format!("At most {MAX_BATCH_SIZE} entries are allowed"),
        );
    }
    let results = request
        .entries
        .into_iter()
        .map(|entry| {
            let resolved = match entry.kind {
                IconKind::File => lookup_file_str(&entry.path),
                IconKind::Folder => lookup_folder_str(&entry.path),
            }
            .filter(|_| validate_lookup_path(&entry.path).is_ok());
            BatchResult {
                icon_id: resolved,
                kind: entry.kind,
                path: entry.path,
                svg_url: resolved.map(svg_url),
            }
        })
        .collect();
    json(200, &BatchResponse { results })
}

fn icon_route(path: &str) -> Dispatch {
    let rest = &path["/v1/icons/".len()..];
    if rest.is_empty() || rest == "file" || rest == "folder" || rest == "lookup" {
        return Dispatch::Response(problem(
            404,
            "https://iconator.local/problems/not-found",
            "Not found",
            "No such route",
        ));
    }
    let (id_raw, as_svg) = match rest.strip_suffix("/svg") {
        Some(id) => (id, true),
        None => (rest, false),
    };
    if id_raw.contains('/') {
        return Dispatch::Response(problem(
            404,
            "https://iconator.local/problems/not-found",
            "Not found",
            "No such route",
        ));
    }
    match parse_icon_id(id_raw) {
        Ok(id) => Dispatch::Asset { id, as_svg },
        Err(parts) => Dispatch::Response(parts),
    }
}

pub fn parse_icon_id(raw: &str) -> Result<u64, ResponseParts> {
    if raw.is_empty()
        || !raw.bytes().all(|b| b.is_ascii_digit())
        || (raw.len() > 1 && raw.starts_with('0'))
    {
        return Err(problem(
            400,
            "https://iconator.local/problems/invalid-icon-id",
            "Invalid icon id",
            "icon id must be an unsigned integer",
        ));
    }
    raw.parse().map_err(|_| {
        problem(
            400,
            "https://iconator.local/problems/invalid-icon-id",
            "Invalid icon id",
            "icon id must be an unsigned integer",
        )
    })
}

fn validate_lookup_path(path: &str) -> Result<(), ResponseParts> {
    if path.is_empty() {
        return Err(problem(
            400,
            "https://iconator.local/problems/invalid-path",
            "Invalid path",
            "path must not be empty",
        ));
    }
    if path.len() > path::MAX_PATH_LEN {
        return Err(problem(
            400,
            "https://iconator.local/problems/invalid-path",
            "Invalid path",
            format!("path exceeds {} bytes", path::MAX_PATH_LEN),
        ));
    }
    if path.contains('\0') {
        return Err(problem(
            400,
            "https://iconator.local/problems/invalid-path",
            "Invalid path",
            "path must not contain NUL",
        ));
    }
    if basename(path).is_none() {
        return Err(problem(
            400,
            "https://iconator.local/problems/invalid-path",
            "Invalid path",
            "path is invalid",
        ));
    }
    Ok(())
}

fn query_param(query: &str, key: &str) -> Option<String> {
    if query.is_empty() {
        return None;
    }
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        let k = parts.next().unwrap_or("");
        if percent_decode(k) == key {
            return Some(percent_decode(parts.next().unwrap_or("")));
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(h), Some(l)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
                    out.push((h << 4) | l);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn normalize_path(path: &str) -> &str {
    if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    }
}

fn json<T: Serialize>(status: u16, value: &T) -> ResponseParts {
    ResponseParts {
        status,
        content_type: "application/json",
        body: serde_json::to_vec(value).expect("json"),
        cache_control: None,
    }
}

fn problem(status: u16, type_: &str, title: &str, detail: impl Into<String>) -> ResponseParts {
    json(
        status,
        &Problem {
            detail: detail.into(),
            status,
            title: title.to_string(),
            type_: type_.to_string(),
        },
    )
    .with_content_type("application/problem+json")
}

fn empty(status: u16) -> ResponseParts {
    ResponseParts {
        status,
        content_type: "text/plain",
        body: Vec::new(),
        cache_control: None,
    }
}

impl ResponseParts {
    fn with_content_type(mut self, content_type: &'static str) -> Self {
        self.content_type = content_type;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn call(method: &str, path: &str) -> (u16, &'static str, Value) {
        call_q(method, path, "")
    }

    fn call_q(method: &str, path: &str, query: &str) -> (u16, &'static str, Value) {
        match dispatch(method, path, query, None) {
            Dispatch::Response(parts) => parts_json(parts),
            Dispatch::Asset { .. } => panic!("unexpected asset dispatch"),
        }
    }

    fn parts_json(parts: ResponseParts) -> (u16, &'static str, Value) {
        let value = serde_json::from_slice(&parts.body).unwrap_or(Value::Null);
        (parts.status, parts.content_type, value)
    }

    #[test]
    fn health_and_ready() {
        let (status, _, value) = call("GET", "/healthz");
        assert_eq!(status, 200);
        assert_eq!(value["status"], "ok");

        let (status, _, value) = call("GET", "/readyz");
        assert_eq!(status, 200);
        assert_eq!(value["status"], "ready");
    }

    #[test]
    fn file_lookup_rs() {
        let (status, ct, value) = call_q("GET", "/v1/icons/file", "path=src/main.rs");
        assert_eq!(status, 200);
        assert_eq!(ct, "application/json");
        assert_eq!(
            value,
            json!({
                "icon_id": 525,
                "kind": "file",
                "path": "src/main.rs",
                "svg_url": "/v1/icons/525/svg"
            })
        );
    }

    #[test]
    fn file_lookup_package_json() {
        let (_, _, value) = call_q("GET", "/v1/icons/file", "path=package.json");
        assert_eq!(value["icon_id"], 381);
    }

    #[test]
    fn folder_lookup_github() {
        let (status, _, value) = call_q("GET", "/v1/icons/folder", "path=.github");
        assert_eq!(status, 200);
        assert_eq!(
            value,
            json!({
                "icon_id": 862,
                "kind": "folder",
                "path": ".github",
                "svg_url": "/v1/icons/862/svg"
            })
        );
    }

    #[test]
    fn file_lookup_miss() {
        let (status, ct, value) = call_q("GET", "/v1/icons/file", "path=unknown.nope");
        assert_eq!(status, 404);
        assert_eq!(ct, "application/problem+json");
        assert_eq!(
            value,
            json!({
                "detail": "No icon mapping for unknown.nope",
                "status": 404,
                "title": "Icon not found",
                "type": "https://iconator.local/problems/not-found"
            })
        );
    }

    #[test]
    fn empty_path_is_bad_request() {
        let (status, ct, value) = call_q("GET", "/v1/icons/file", "path=");
        assert_eq!(status, 400);
        assert_eq!(ct, "application/problem+json");
        assert_eq!(value["detail"], "path must not be empty");
        assert_eq!(
            value["type"],
            "https://iconator.local/problems/invalid-path"
        );
    }

    #[test]
    fn missing_path_query_is_bad_request() {
        let (status, _, value) = call("GET", "/v1/icons/file");
        assert_eq!(status, 400);
        assert_eq!(value["detail"], "path query parameter is required");
    }

    #[test]
    fn traversal_is_rejected() {
        let (status, _, value) = call_q("GET", "/v1/icons/file", "path=foo/../bar.rs");
        assert_eq!(status, 400);
        assert_eq!(
            value["type"],
            "https://iconator.local/problems/invalid-path"
        );
    }

    #[test]
    fn percent_decoded_path() {
        let (_, _, value) = call_q("GET", "/v1/icons/file", "path=src%2Fmain.rs");
        assert_eq!(value["icon_id"], 525);
        assert_eq!(value["path"], "src/main.rs");
    }

    #[test]
    fn invalid_icon_id_rejected() {
        match dispatch("GET", "/v1/icons/not-a-number", "", None) {
            Dispatch::Response(parts) => {
                assert_eq!(parts.status, 400);
                let (_, _, value) = parts_json(parts);
                assert_eq!(
                    value,
                    json!({
                        "detail": "icon id must be an unsigned integer",
                        "status": 400,
                        "title": "Invalid icon id",
                        "type": "https://iconator.local/problems/invalid-icon-id"
                    })
                );
            }
            Dispatch::Asset { .. } => panic!("id must be rejected"),
        }
    }

    #[test]
    fn icon_meta_and_svg_dispatch() {
        match dispatch("GET", "/v1/icons/525", "", None) {
            Dispatch::Asset { id, as_svg } => {
                assert_eq!(id, 525);
                assert!(!as_svg);
                let (status, _, value) = parts_json(icon_meta(id));
                assert_eq!(status, 200);
                assert_eq!(
                    value,
                    json!({"icon_id": 525, "svg_url": "/v1/icons/525/svg"})
                );
            }
            Dispatch::Response(_) => panic!("expected asset"),
        }
        match dispatch("GET", "/v1/icons/525/svg", "", None) {
            Dispatch::Asset { id, as_svg } => {
                assert_eq!(id, 525);
                assert!(as_svg);
            }
            Dispatch::Response(_) => panic!("expected asset"),
        }
        let (status, ct, value) = parts_json(icon_missing(999999));
        assert_eq!(status, 404);
        assert_eq!(ct, "application/problem+json");
        assert_eq!(value["detail"], "No SVG on disk for icon 999999");
    }

    #[test]
    fn batch_mixed_results() {
        let body = serde_json::to_vec(&json!({
            "entries": [
                {"path": "src/main.rs", "kind": "file"},
                {"path": "unknown.nope", "kind": "file"},
                {"path": "src", "kind": "folder"}
            ]
        }))
        .unwrap();
        match dispatch("POST", "/v1/icons/lookup", "", Some(&body)) {
            Dispatch::Response(parts) => {
                assert_eq!(parts.status, 200);
                let value: Value = serde_json::from_slice(&parts.body).unwrap();
                assert_eq!(
                    value,
                    json!({
                        "results": [
                            {
                                "icon_id": 525,
                                "kind": "file",
                                "path": "src/main.rs",
                                "svg_url": "/v1/icons/525/svg"
                            },
                            {
                                "icon_id": null,
                                "kind": "file",
                                "path": "unknown.nope",
                                "svg_url": null
                            },
                            {
                                "icon_id": 1054,
                                "kind": "folder",
                                "path": "src",
                                "svg_url": "/v1/icons/1054/svg"
                            }
                        ]
                    })
                );
            }
            Dispatch::Asset { .. } => panic!("batch is json"),
        }
    }

    #[test]
    fn batch_too_large() {
        let entries: Vec<Value> = (0..257)
            .map(|i| json!({"path": format!("f{i}.rs"), "kind": "file"}))
            .collect();
        let body = serde_json::to_vec(&json!({ "entries": entries })).unwrap();
        match dispatch("POST", "/v1/icons/lookup", "", Some(&body)) {
            Dispatch::Response(parts) => {
                assert_eq!(parts.status, 400);
                let (_, _, value) = parts_json(parts);
                assert_eq!(value["detail"], "At most 256 entries are allowed");
                assert_eq!(
                    value["type"],
                    "https://iconator.local/problems/batch-too-large"
                );
            }
            Dispatch::Asset { .. } => panic!("batch is json"),
        }
    }

    #[test]
    fn openapi_is_static_json() {
        let (status, ct, value) = call("GET", "/api-doc/openapi.json");
        assert_eq!(status, 200);
        assert_eq!(ct, "application/json");
        assert_eq!(value["openapi"], "3.1.0");
        assert!(value["paths"]["/v1/icons/file"].is_object());
    }

    #[test]
    fn options_is_no_content() {
        match dispatch("OPTIONS", "/v1/icons/file", "", None) {
            Dispatch::Response(parts) => assert_eq!(parts.status, 204),
            Dispatch::Asset { .. } => panic!("cors preflight"),
        }
    }
}
