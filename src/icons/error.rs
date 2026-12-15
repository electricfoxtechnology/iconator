use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use thiserror::Error;

use crate::error::Problem;

#[derive(Debug, Error)]
pub enum IconError {
    #[error("icon not found for path")]
    NotFound { path: String },
    #[error("invalid path")]
    InvalidPath { detail: String },
    #[error("invalid icon id")]
    InvalidIconId { detail: String },
    #[error("icon asset missing")]
    IconMissing { id: u64 },
    #[error("batch too large")]
    BatchTooLarge { max: usize },
    #[error("io error")]
    Io(#[from] std::io::Error),
}

impl IntoResponse for IconError {
    fn into_response(self) -> Response {
        let (status, type_, title, detail) = match &self {
            IconError::NotFound { path } => (
                StatusCode::NOT_FOUND,
                "https://iconator.local/problems/not-found",
                "Icon not found",
                format!("No icon mapping for {path}"),
            ),
            IconError::InvalidPath { detail } => (
                StatusCode::BAD_REQUEST,
                "https://iconator.local/problems/invalid-path",
                "Invalid path",
                detail.clone(),
            ),
            IconError::InvalidIconId { detail } => (
                StatusCode::BAD_REQUEST,
                "https://iconator.local/problems/invalid-icon-id",
                "Invalid icon id",
                detail.clone(),
            ),
            IconError::IconMissing { id } => (
                StatusCode::NOT_FOUND,
                "https://iconator.local/problems/icon-missing",
                "Icon asset missing",
                format!("No SVG on disk for icon {id}"),
            ),
            IconError::BatchTooLarge { max } => (
                StatusCode::BAD_REQUEST,
                "https://iconator.local/problems/batch-too-large",
                "Batch too large",
                format!("At most {max} entries are allowed"),
            ),
            IconError::Io(_) => {
                tracing::error!(error = %self, "icon io failure");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "https://iconator.local/problems/internal",
                    "Internal error",
                    "Failed to read icon asset".to_string(),
                )
            }
        };

        if !matches!(self, IconError::Io(_)) {
            tracing::warn!(error = %self, status = status.as_u16(), "icon request failed");
        }

        Problem::new(type_, title, status, detail).into_response()
    }
}
