#[cfg(all(feature = "wasm", feature = "worker"))]
compile_error!("features `wasm` and `worker` are mutually exclusive");

pub mod api;
mod lookup;
pub(crate) mod maps;
mod path;

#[cfg(feature = "wasm")]
mod wasm;

#[cfg(feature = "worker")]
mod worker;

pub use lookup::{get_icon_for_file, get_icon_for_folder};

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn common_languages() {
        assert_eq!(get_icon_for_file("./test.js"), Some(296));
        assert_eq!(get_icon_for_file("./test.ts"), Some(633));
        assert_eq!(get_icon_for_file("./test.jsx"), Some(508));
        assert_eq!(get_icon_for_file("./test.tsx"), Some(529));
        assert_eq!(get_icon_for_file("./test.json"), Some(284));
        assert_eq!(get_icon_for_file("./test.yaml"), Some(708));
        assert_eq!(get_icon_for_file("./test.yml"), Some(708));
        assert_eq!(get_icon_for_file("./test.md"), Some(361));
        assert_eq!(get_icon_for_file("./test.css"), Some(116));
        assert_eq!(get_icon_for_file("./test.html"), Some(255));
        assert_eq!(get_icon_for_file("./test.rs"), Some(525));
    }

    #[test]
    fn common_folders() {
        assert_eq!(get_icon_for_folder("./.github"), Some(862));
        assert_eq!(get_icon_for_folder("./src"), Some(1054));
        assert_eq!(get_icon_for_folder("./tests"), Some(1084));
    }
}
