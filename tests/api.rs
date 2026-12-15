use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use iconator::app;
use iconator::config::Config;
use insta::assert_json_snapshot;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn call(uri: &str) -> (StatusCode, String, Vec<u8>) {
    call_request(
        Request::builder()
            .uri(uri)
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

async fn call_request(request: Request<Body>) -> (StatusCode, String, Vec<u8>) {
    let app = app::router(Config::for_tests()).expect("router");
    let response = app.oneshot(request).await.expect("response");
    let status = response.status();
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body")
        .to_vec();
    (status, content_type, body)
}

fn json_body(body: &[u8]) -> Value {
    serde_json::from_slice(body).expect("json")
}

#[tokio::test]
async fn health_and_ready() {
    let (status, _, body) = call("/healthz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json_body(&body)["status"], "ok");

    let (status, _, body) = call("/readyz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json_body(&body)["status"], "ready");
}

#[tokio::test]
async fn file_lookup_hit() {
    let (status, content_type, body) = call("/v1/icons/file?path=src/main.rs").await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.starts_with("application/json"));
    let value = json_body(&body);
    assert_json_snapshot!("file_lookup_rs", value);
}

#[tokio::test]
async fn folder_lookup_hit() {
    let (status, _, body) = call("/v1/icons/folder?path=.github").await;
    assert_eq!(status, StatusCode::OK);
    assert_json_snapshot!("folder_lookup_github", json_body(&body));
}

#[tokio::test]
async fn file_lookup_miss() {
    let (status, content_type, body) = call("/v1/icons/file?path=unknown.nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(content_type.contains("application/problem+json"));
    assert_json_snapshot!("file_lookup_miss", json_body(&body));
}

#[tokio::test]
async fn missing_path_is_unprocessable_or_bad_request() {
    let (status, _, _) = call("/v1/icons/file").await;
    assert!(
        status == StatusCode::BAD_REQUEST || status == StatusCode::UNPROCESSABLE_ENTITY,
        "unexpected status {status}"
    );
}

#[tokio::test]
async fn empty_path_is_bad_request() {
    let (status, content_type, body) = call("/v1/icons/file?path=").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(content_type.contains("application/problem+json"));
    assert_json_snapshot!("empty_path", json_body(&body));
}

#[tokio::test]
async fn svg_and_metadata() {
    let (status, content_type, body) = call("/v1/icons/525/svg").await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.starts_with("image/svg+xml"));
    let svg = String::from_utf8(body).unwrap();
    assert!(svg.contains("<svg"));
    assert!(svg.len() > 32);

    let (status, _, body) = call("/v1/icons/525").await;
    assert_eq!(status, StatusCode::OK);
    assert_json_snapshot!("icon_meta_525", json_body(&body));
}

#[tokio::test]
async fn invalid_icon_id_rejected() {
    let (status, _, body) = call("/v1/icons/not-a-number").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_json_snapshot!("invalid_icon_id", json_body(&body));
}

#[tokio::test]
async fn missing_svg_is_not_found() {
    let (status, _, body) = call("/v1/icons/999999/svg").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_json_snapshot!("missing_svg", json_body(&body));
}

#[tokio::test]
async fn batch_mixed_results() {
    let request = Request::builder()
        .method("POST")
        .uri("/v1/icons/lookup")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "entries": [
                    {"path": "src/main.rs", "kind": "file"},
                    {"path": "unknown.nope", "kind": "file"},
                    {"path": "src", "kind": "folder"}
                ]
            })
            .to_string(),
        ))
        .unwrap();
    let (status, _, body) = call_request(request).await;
    assert_eq!(status, StatusCode::OK);
    assert_json_snapshot!("batch_mixed", json_body(&body));
}

#[tokio::test]
async fn batch_too_large() {
    let entries: Vec<Value> = (0..257)
        .map(|i| json!({"path": format!("f{i}.rs"), "kind": "file"}))
        .collect();
    let request = Request::builder()
        .method("POST")
        .uri("/v1/icons/lookup")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "entries": entries }).to_string()))
        .unwrap();
    let (status, _, body) = call_request(request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_json_snapshot!("batch_too_large", json_body(&body));
}
