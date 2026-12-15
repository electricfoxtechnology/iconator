use wasm_bindgen::prelude::*;

use crate::lookup::{lookup_file_str, lookup_folder_str};

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen(js_name = lookupFile)]
pub fn lookup_file(path: &str) -> Option<u32> {
    lookup_file_str(path).and_then(|id| u32::try_from(id).ok())
}

#[wasm_bindgen(js_name = lookupFolder)]
pub fn lookup_folder(path: &str) -> Option<u32> {
    lookup_folder_str(path).and_then(|id| u32::try_from(id).ok())
}
