use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};

use super::dtos::{BatchRequest, BatchResponse, IconMatch, IconMeta, PathQuery};
use super::error::IconError;
use super::service::IconService;

#[utoipa::path(
    get,
    path = "/v1/icons/file",
    params(("path" = String, Query, description = "File path to look up")),
    responses(
        (status = 200, description = "Matching file icon", body = IconMatch),
        (status = 400, description = "Invalid path", body = crate::error::Problem),
        (status = 404, description = "No icon for this file", body = crate::error::Problem)
    )
)]
pub async fn get_file_icon(
    State(service): State<IconService>,
    Query(query): Query<PathQuery>,
) -> Result<Json<IconMatch>, IconError> {
    Ok(Json(service.lookup_file(&query.path)?))
}

#[utoipa::path(
    get,
    path = "/v1/icons/folder",
    params(("path" = String, Query, description = "Folder path to look up")),
    responses(
        (status = 200, description = "Matching folder icon", body = IconMatch),
        (status = 400, description = "Invalid path", body = crate::error::Problem),
        (status = 404, description = "No icon for this folder", body = crate::error::Problem)
    )
)]
pub async fn get_folder_icon(
    State(service): State<IconService>,
    Query(query): Query<PathQuery>,
) -> Result<Json<IconMatch>, IconError> {
    Ok(Json(service.lookup_folder(&query.path)?))
}

#[utoipa::path(
    post,
    path = "/v1/icons/lookup",
    request_body = BatchRequest,
    responses(
        (status = 200, description = "Per-entry lookup results", body = BatchResponse),
        (status = 400, description = "Invalid batch", body = crate::error::Problem)
    )
)]
pub async fn batch_lookup(
    State(service): State<IconService>,
    Json(request): Json<BatchRequest>,
) -> Result<Json<BatchResponse>, IconError> {
    Ok(Json(service.lookup_batch(request)?))
}

#[utoipa::path(
    get,
    path = "/v1/icons/{id}",
    params(("id" = String, Path, description = "Numeric icon id")),
    responses(
        (status = 200, description = "Icon metadata", body = IconMeta),
        (status = 400, description = "Invalid icon id", body = crate::error::Problem),
        (status = 404, description = "SVG missing on disk", body = crate::error::Problem)
    )
)]
pub async fn get_icon_meta(
    State(service): State<IconService>,
    Path(id): Path<String>,
) -> Result<Json<IconMeta>, IconError> {
    let id = parse_icon_id(&id)?;
    Ok(Json(service.metadata(id)?))
}

#[utoipa::path(
    get,
    path = "/v1/icons/{id}/svg",
    params(("id" = String, Path, description = "Numeric icon id")),
    responses(
        (status = 200, description = "SVG body"),
        (status = 400, description = "Invalid icon id", body = crate::error::Problem),
        (status = 404, description = "SVG missing on disk", body = crate::error::Problem)
    )
)]
pub async fn get_icon_svg(
    State(service): State<IconService>,
    Path(id): Path<String>,
) -> Result<Response, IconError> {
    let id = parse_icon_id(&id)?;
    let bytes = service.svg_bytes(id)?;
    Ok((
        StatusCode::OK,
        [
            (CONTENT_TYPE, "image/svg+xml"),
            (CACHE_CONTROL, "public, max-age=86400"),
        ],
        bytes,
    )
        .into_response())
}

fn parse_icon_id(raw: &str) -> Result<u64, IconError> {
    if raw.is_empty()
        || !raw.bytes().all(|b| b.is_ascii_digit())
        || (raw.len() > 1 && raw.starts_with('0'))
    {
        return Err(IconError::InvalidIconId {
            detail: "icon id must be an unsigned integer".to_string(),
        });
    }
    raw.parse().map_err(|_| IconError::InvalidIconId {
        detail: "icon id must be an unsigned integer".to_string(),
    })
}
