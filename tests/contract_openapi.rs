use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use iconator::app;
use iconator::config::Config;
use insta::assert_json_snapshot;
use tower::ServiceExt;

#[tokio::test]
async fn openapi_contract_snapshot() {
    let app = app::router(Config::for_tests()).expect("router");
    let response = app
        .oneshot(
            Request::builder()
                .uri("/api-doc/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let value: serde_json::Value = serde_json::from_slice(&body).expect("openapi json");
    assert_json_snapshot!("openapi", value);
}
