use axum::Json;

use crate::lookup;

use super::dtos::HealthStatus;

#[utoipa::path(
    get,
    path = "/healthz",
    responses((status = 200, description = "Process is up", body = HealthStatus))
)]
pub async fn healthz() -> Json<HealthStatus> {
    Json(HealthStatus {
        status: "ok".to_string(),
    })
}

#[utoipa::path(
    get,
    path = "/readyz",
    responses((status = 200, description = "Lookup maps are loaded", body = HealthStatus))
)]
pub async fn readyz() -> Json<HealthStatus> {
    lookup::ensure_loaded();
    Json(HealthStatus {
        status: "ready".to_string(),
    })
}
