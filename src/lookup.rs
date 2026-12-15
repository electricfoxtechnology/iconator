use std::path::Path;

use crate::maps;
use crate::path::{basename, extension};

pub fn get_icon_for_file(path: impl AsRef<Path>) -> Option<u64> {
    lookup_file_str(path.as_ref().to_str()?)
}

pub fn get_icon_for_folder(path: impl AsRef<Path>) -> Option<u64> {
    lookup_folder_str(path.as_ref().to_str()?)
}

pub(crate) fn lookup_file_str(path: &str) -> Option<u64> {
    let name = basename(path)?;
    maps::filename(name.as_bytes())
        .or_else(|| extension(name).and_then(|ext| maps::extension(ext.as_bytes())))
}

pub(crate) fn lookup_folder_str(path: &str) -> Option<u64> {
    let name = basename(path)?;
    maps::folder(name.as_bytes())
}
