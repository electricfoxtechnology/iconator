use std::net::SocketAddr;

use anyhow::Context;
use tokio::net::TcpListener;

use iconator::app;
use iconator::config::Config;
use iconator::telemetry;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let config = Config::from_env()?;
    telemetry::init(&config);

    let port = config.port;
    let app = app::router(config)?;
    let addr = SocketAddr::from(([0, 0, 0, 0], port));

    tracing::info!(%addr, "listening");
    tracing::info!(docs = %format!("http://{addr}/docs"), "swagger ui");

    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("bind {addr}"))?;
    axum::serve(listener, app)
        .await
        .context("serve http")?;
    Ok(())
}
