use std::path::PathBuf;

use crate::lookup::{get_icon_for_file, get_icon_for_folder};

use super::dtos::{
    BatchEntry, BatchRequest, BatchResponse, BatchResult, IconKind, IconMatch, IconMeta, svg_url,
};
use super::error::IconError;
use super::state::AppState;

#[derive(Clone)]
pub struct IconService {
    icons_dir: PathBuf,
    max_path_len: usize,
    max_batch_size: usize,
}

impl IconService {
    pub fn new(state: AppState) -> Self {
        Self {
            icons_dir: state.icons_dir,
            max_path_len: state.max_path_len,
            max_batch_size: state.max_batch_size,
        }
    }

    pub fn lookup_file(&self, path: &str) -> Result<IconMatch, IconError> {
        self.validate_lookup_path(path)?;
        let icon_id = get_icon_for_file(path).ok_or_else(|| IconError::NotFound {
            path: path.to_string(),
        })?;
        tracing::debug!(path, icon_id, kind = "file", "icon lookup hit");
        Ok(IconMatch {
            kind: IconKind::File,
            path: path.to_string(),
            icon_id,
            svg_url: svg_url(icon_id),
        })
    }

    pub fn lookup_folder(&self, path: &str) -> Result<IconMatch, IconError> {
        self.validate_lookup_path(path)?;
        let icon_id = get_icon_for_folder(path).ok_or_else(|| IconError::NotFound {
            path: path.to_string(),
        })?;
        tracing::debug!(path, icon_id, kind = "folder", "icon lookup hit");
        Ok(IconMatch {
            kind: IconKind::Folder,
            path: path.to_string(),
            icon_id,
            svg_url: svg_url(icon_id),
        })
    }

    pub fn lookup_batch(&self, request: BatchRequest) -> Result<BatchResponse, IconError> {
        if request.entries.len() > self.max_batch_size {
            return Err(IconError::BatchTooLarge {
                max: self.max_batch_size,
            });
        }

        let results = request
            .entries
            .into_iter()
            .map(|entry| self.lookup_one(entry))
            .collect();
        Ok(BatchResponse { results })
    }

    fn lookup_one(&self, entry: BatchEntry) -> BatchResult {
        let resolved = match entry.kind {
            IconKind::File => self.lookup_file(&entry.path).ok(),
            IconKind::Folder => self.lookup_folder(&entry.path).ok(),
        };
        BatchResult {
            path: entry.path,
            kind: entry.kind,
            icon_id: resolved.as_ref().map(|m| m.icon_id),
            svg_url: resolved.map(|m| m.svg_url),
        }
    }

    pub fn metadata(&self, id: u64) -> Result<IconMeta, IconError> {
        let path = self.svg_path(id)?;
        if !path.is_file() {
            return Err(IconError::IconMissing { id });
        }
        Ok(IconMeta {
            icon_id: id,
            svg_url: svg_url(id),
        })
    }

    pub fn svg_bytes(&self, id: u64) -> Result<Vec<u8>, IconError> {
        let path = self.svg_path(id)?;
        std::fs::read(&path).map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                IconError::IconMissing { id }
            } else {
                IconError::Io(err)
            }
        })
    }

    fn validate_lookup_path(&self, path: &str) -> Result<(), IconError> {
        if path.is_empty() {
            return Err(IconError::InvalidPath {
                detail: "path must not be empty".to_string(),
            });
        }
        if path.len() > self.max_path_len {
            return Err(IconError::InvalidPath {
                detail: format!("path exceeds {} bytes", self.max_path_len),
            });
        }
        if path.contains('\0') {
            return Err(IconError::InvalidPath {
                detail: "path must not contain NUL".to_string(),
            });
        }
        Ok(())
    }

    fn svg_path(&self, id: u64) -> Result<PathBuf, IconError> {
        let name = format!("{id}.svg");
        if name.contains("..") || name.contains('/') || name.contains('\\') || name.contains('\0') {
            return Err(IconError::InvalidIconId {
                detail: "icon id produced an unsafe file name".to_string(),
            });
        }

        let candidate = self.icons_dir.join(&name);
        let canonical = match candidate.canonicalize() {
            Ok(path) => path,
            Err(_) => return Err(IconError::IconMissing { id }),
        };
        if !canonical.starts_with(&self.icons_dir) {
            return Err(IconError::InvalidIconId {
                detail: "icon path escaped ICONS_DIR".to_string(),
            });
        }
        Ok(canonical)
    }
}
