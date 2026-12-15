//! Browser- and OS-portable path normalisation for icon lookup.
//!
//! The lookup only needs a UTF-8 basename (and optional extension). There is no
//! filesystem, so this rejects traversal and treats `\` the same as `/`.

pub const MAX_PATH_LEN: usize = 4096;

/// Last path component after normalisation, or `None` if the path is unusable.
pub fn basename(path: &str) -> Option<&str> {
    if path.is_empty() || path.len() > MAX_PATH_LEN || path.contains('\0') {
        return None;
    }

    let mut last: Option<&str> = None;
    for component in path.split(['/', '\\']) {
        if component.is_empty() || component == "." {
            continue;
        }
        if component == ".." {
            return None;
        }
        last = Some(component);
    }
    last
}

/// File extension of a basename: the substring after the last `.` when that
/// dot is not the first character (so `.github` has no extension).
pub fn extension(basename: &str) -> Option<&str> {
    let (head, tail) = basename.rsplit_once('.')?;
    if head.is_empty() { None } else { Some(tail) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_dots_and_empty_segments() {
        assert_eq!(basename("./src/main.rs"), Some("main.rs"));
        assert_eq!(basename("src//main.rs"), Some("main.rs"));
        assert_eq!(basename("src/./lib.rs"), Some("lib.rs"));
        assert_eq!(basename("C:\\tmp\\app.ts"), Some("app.ts"));
        assert_eq!(basename("foo/bar/"), Some("bar"));
    }

    #[test]
    fn rejects_traversal_and_junk() {
        assert_eq!(basename(""), None);
        assert_eq!(basename("/"), None);
        assert_eq!(basename("."), None);
        assert_eq!(basename(".."), None);
        assert_eq!(basename("foo/../bar.rs"), None);
        assert_eq!(basename("foo/\0bar.rs"), None);
        assert_eq!(basename(&"a".repeat(MAX_PATH_LEN + 1)), None);
    }

    #[test]
    fn extension_ignores_dotfiles() {
        assert_eq!(extension("main.rs"), Some("rs"));
        assert_eq!(extension("package.json"), Some("json"));
        assert_eq!(extension(".github"), None);
        assert_eq!(extension("Makefile"), None);
    }
}
