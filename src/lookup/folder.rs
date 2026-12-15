use std::path::Path;

use super::maps;

pub fn get_icon_for_folder(path: impl AsRef<Path>) -> Option<u64> {
    let path = path.as_ref();
    let basename = path.file_name()?;

    maps::folder(basename.as_encoded_bytes())
}
