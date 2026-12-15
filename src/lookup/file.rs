use std::path::Path;

use super::maps;

pub fn get_icon_for_file(path: impl AsRef<Path>) -> Option<u64> {
    let path = path.as_ref();
    let basename = path.file_name()?;

    maps::filename(basename.as_encoded_bytes()).or_else(|| {
        path.extension()
            .and_then(|ext| maps::extension(ext.as_encoded_bytes()))
    })
}
