pub mod dtos;
pub mod handlers;

use axum::routing::get;
use axum::Router;
use utoipa::OpenApi;

pub fn routes() -> Router {
    Router::new()
        .route("/healthz", get(handlers::healthz))
        .route("/readyz", get(handlers::readyz))
}

#[derive(OpenApi)]
#[openapi(
    paths(handlers::healthz, handlers::readyz),
    components(schemas(dtos::HealthStatus))
)]
pub struct ApiDoc;
