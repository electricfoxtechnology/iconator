use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub icons_dir: PathBuf,
    pub max_path_len: usize,
    pub max_batch_size: usize,
}

impl AppState {
    pub fn new(config: Config) -> Result<Self> {
        let icons_dir = config
            .icons_dir
            .canonicalize()
            .with_context(|| format!("canonicalize ICONS_DIR {}", config.icons_dir.display()))?;
        Ok(Self {
            icons_dir,
            max_path_len: config.max_path_len,
            max_batch_size: config.max_batch_size,
        })
    }
}
