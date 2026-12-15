//! Cloudflare Workers fetch adapter. Lookup stays in `api.rs`.

use js_sys::Date;
use worker::*;

use crate::api::{self, Dispatch, ResponseParts};

#[event(start)]
fn start() {
    console_error_panic_hook::set_once();
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let started = Date::now();
    let request_id = request_id(&req);
    let method = req.method().to_string();
    let url = req.url()?;
    let path = url.path().to_string();
    let query = url.query().unwrap_or("").to_string();
    let body = if method.eq_ignore_ascii_case("POST") {
        Some(req.bytes().await?)
    } else {
        None
    };

    let outcome = api::dispatch(&method, &path, &query, body.as_deref());
    let mut resp = match outcome {
        Dispatch::Response(parts) => parts_to_response(parts)?,
        Dispatch::Asset { id, as_svg } => serve_asset(&env, id, as_svg).await?,
    };
    apply_cors(resp.headers_mut(), &request_id)?;
    let status = resp.status_code();
    let ms = (Date::now() - started).round() as i64;
    console_log!(
        "{{\"request_id\":\"{}\",\"method\":\"{}\",\"path\":\"{}\",\"status\":{},\"ms\":{}}}",
        request_id,
        method,
        path,
        status,
        ms
    );
    Ok(resp)
}

async fn serve_asset(env: &Env, id: u64, as_svg: bool) -> Result<Response> {
    let bucket = env.bucket("ICONS")?;
    let key = format!("{id}.svg");
    match bucket.get(&key).execute().await? {
        Some(object) if as_svg => {
            let body = object
                .body()
                .ok_or_else(|| Error::RustError(format!("empty R2 body for {key}")))?;
            let bytes = body.bytes().await?;
            parts_to_response(api::svg_body(bytes))
        }
        Some(_) => parts_to_response(api::icon_meta(id)),
        None => parts_to_response(api::icon_missing(id)),
    }
}

fn parts_to_response(parts: ResponseParts) -> Result<Response> {
    let mut resp = Response::from_bytes(parts.body)?;
    resp = resp.with_status(parts.status);
    resp.headers_mut().set("content-type", parts.content_type)?;
    if let Some(cache_control) = parts.cache_control {
        resp.headers_mut().set("cache-control", cache_control)?;
    }
    Ok(resp)
}

fn apply_cors(headers: &mut Headers, request_id: &str) -> Result<()> {
    headers.set("access-control-allow-origin", "*")?;
    headers.set("access-control-allow-methods", "GET, POST, OPTIONS")?;
    headers.set("access-control-allow-headers", "content-type, x-request-id")?;
    headers.set("access-control-expose-headers", "x-request-id")?;
    headers.set("x-request-id", request_id)?;
    Ok(())
}

fn request_id(req: &Request) -> String {
    header_nonempty(req, "x-request-id")
        .or_else(|| header_nonempty(req, "cf-ray"))
        .unwrap_or_else(|| format!("local-{}", Date::now() as u64))
}

fn header_nonempty(req: &Request, name: &str) -> Option<String> {
    req.headers()
        .get(name)
        .ok()
        .flatten()
        .filter(|value| !value.is_empty())
}
