use std::path::PathBuf;

use anyhow::{Context, Result, bail};

const DEFAULT_PORT: u16 = 3000;
const DEFAULT_MAX_PATH_LEN: usize = 4096;
const DEFAULT_MAX_BATCH_SIZE: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Json,
    Pretty,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub icons_dir: PathBuf,
    pub log_format: LogFormat,
    pub max_path_len: usize,
    pub max_batch_size: usize,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let port = parse_env("PORT", DEFAULT_PORT)?;
        let icons_dir = std::env::var("ICONS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("icons"));
        let log_format = match std::env::var("LOG_FORMAT")
            .unwrap_or_else(|_| "pretty".to_string())
            .to_ascii_lowercase()
            .as_str()
        {
            "json" => LogFormat::Json,
            "pretty" => LogFormat::Pretty,
            other => bail!("LOG_FORMAT must be json or pretty, got {other}"),
        };
        let max_path_len = parse_env("MAX_PATH_LEN", DEFAULT_MAX_PATH_LEN)?;
        let max_batch_size = parse_env("MAX_BATCH_SIZE", DEFAULT_MAX_BATCH_SIZE)?;

        let config = Self {
            port,
            icons_dir,
            log_format,
            max_path_len,
            max_batch_size,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn for_tests() -> Self {
        let icons_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("icons");
        let config = Self {
            port: 0,
            icons_dir,
            log_format: LogFormat::Pretty,
            max_path_len: DEFAULT_MAX_PATH_LEN,
            max_batch_size: DEFAULT_MAX_BATCH_SIZE,
        };
        config.validate().expect("test icons dir must exist");
        config
    }

    pub fn validate(&self) -> Result<()> {
        if !self.icons_dir.is_dir() {
            bail!(
                "ICONS_DIR is not a directory: {}",
                self.icons_dir.display()
            );
        }
        if self.max_path_len == 0 {
            bail!("MAX_PATH_LEN must be greater than 0");
        }
        if self.max_batch_size == 0 {
            bail!("MAX_BATCH_SIZE must be greater than 0");
        }
        Ok(())
    }
}

fn parse_env<T>(key: &str, default: T) -> Result<T>
where
    T: std::str::FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    match std::env::var(key) {
        Ok(value) => value
            .parse()
            .with_context(|| format!("{key} must be a valid {}", std::any::type_name::<T>())),
        Err(_) => Ok(default),
    }
}
