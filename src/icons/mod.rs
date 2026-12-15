pub mod dtos;
pub mod error;
pub mod handlers;
pub mod service;
pub mod state;

pub use error::IconError;
pub use service::IconService;
pub use state::AppState;

use axum::Router;
use axum::routing::{get, post};
use utoipa::OpenApi;

pub fn routes(state: AppState) -> Router {
    let service = IconService::new(state);

    Router::new()
        .route("/v1/icons/file", get(handlers::get_file_icon))
        .route("/v1/icons/folder", get(handlers::get_folder_icon))
        .route("/v1/icons/lookup", post(handlers::batch_lookup))
        .route("/v1/icons/{id}", get(handlers::get_icon_meta))
        .route("/v1/icons/{id}/svg", get(handlers::get_icon_svg))
        .with_state(service)
}

#[derive(OpenApi)]
#[openapi(
    paths(
        handlers::get_file_icon,
        handlers::get_folder_icon,
        handlers::batch_lookup,
        handlers::get_icon_meta,
        handlers::get_icon_svg,
    ),
    components(schemas(
        dtos::IconKind,
        dtos::PathQuery,
        dtos::IconMatch,
        dtos::IconMeta,
        dtos::BatchRequest,
        dtos::BatchEntry,
        dtos::BatchResponse,
        dtos::BatchResult,
        crate::error::Problem,
    ))
)]
pub struct ApiDoc;
