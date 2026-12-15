use anyhow::Result;
use axum::Router;
use tower_http::cors::CorsLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::config::Config;
use crate::health;
use crate::icons;
use crate::lookup;

pub fn router(config: Config) -> Result<Router> {
    lookup::ensure_loaded();
    let state = icons::AppState::new(config)?;

    let mut openapi = icons::ApiDoc::openapi();
    openapi.merge(health::ApiDoc::openapi());

    Ok(Router::new()
        .merge(health::routes())
        .merge(icons::routes(state))
        .merge(SwaggerUi::new("/docs").url("/api-doc/openapi.json", openapi))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid)))
}
