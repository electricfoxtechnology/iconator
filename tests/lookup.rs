use iconator::{get_icon_for_file, get_icon_for_folder};
use rstest::rstest;

#[rstest]
#[case("./test.js", Some(296))]
#[case("src/main.rs", Some(525))]
#[case("/tmp/nested/app.ts", Some(633))]
#[case(r"src\main.rs", Some(525))]
#[case("C:/tmp/app.ts", Some(633))]
#[case("package.json", Some(381))]
#[case("unknown.definitely-not-an-icon", None)]
#[case("Makefile", None)]
#[case("", None)]
#[case("/", None)]
#[case("foo/../bar.rs", None)]
#[case("foo/\0bar.rs", None)]
fn file_lookup(#[case] path: &str, #[case] expected: Option<u64>) {
    assert_eq!(get_icon_for_file(path), expected);
}

#[rstest]
#[case("./.github", Some(862))]
#[case("project/src", Some(1054))]
#[case(r"project\src", Some(1054))]
#[case("not-a-special-folder", None)]
#[case("", None)]
#[case("/", None)]
#[case("foo/../src", None)]
fn folder_lookup(#[case] path: &str, #[case] expected: Option<u64>) {
    assert_eq!(get_icon_for_folder(path), expected);
}

#[test]
fn filename_mapping_beats_extension() {
    assert_eq!(get_icon_for_file("package.json"), Some(381));
    assert_eq!(get_icon_for_file("other.json"), Some(284));
}
