use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum IconKind {
    File,
    Folder,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PathQuery {
    pub path: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IconMatch {
    pub kind: IconKind,
    pub path: String,
    pub icon_id: u64,
    pub svg_url: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IconMeta {
    pub icon_id: u64,
    pub svg_url: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchRequest {
    pub entries: Vec<BatchEntry>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchEntry {
    pub path: String,
    pub kind: IconKind,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BatchResponse {
    pub results: Vec<BatchResult>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BatchResult {
    pub path: String,
    pub kind: IconKind,
    pub icon_id: Option<u64>,
    pub svg_url: Option<String>,
}

pub fn svg_url(id: u64) -> String {
    format!("/v1/icons/{id}/svg")
}
