//! Unit tests for the PATH helpers that make a tool directory resolvable.

use super::*;

const RTK_DIR: &str = r"C:\Users\dudax\AppData\Local\Oxide\rtk\1.3.0";

#[test]
fn an_entry_matches_case_separator_and_trailing_separator_insensitively() {
    let dir = Path::new(RTK_DIR);
    assert!(on_path(
        dir,
        Some(r"C:\tools;c:/users/DUDAX/appdata/local/oxide/rtk/1.3.0\")
    ));
    assert!(on_path(
        dir,
        Some(&format!(r"C:\Windows; {RTK_DIR} ;C:\git"))
    ));
}

#[test]
fn a_different_version_or_a_prefix_is_not_a_match() {
    let dir = Path::new(RTK_DIR);
    assert!(!on_path(
        dir,
        Some(r"C:\Users\dudax\AppData\Local\Oxide\rtk\1.2.0")
    ));
    assert!(!on_path(
        dir,
        Some(r"C:\Users\dudax\AppData\Local\Oxide\rtk\1.3.0x")
    ));
    assert!(!on_path(dir, None));
    assert!(!on_path(dir, Some("")));
}

#[test]
fn path_with_puts_the_directory_first_and_keeps_the_rest() {
    let dir = Path::new(RTK_DIR);
    assert_eq!(
        path_with(dir, Some(r"C:\tools;C:\Windows")),
        format!(r"{RTK_DIR};C:\tools;C:\Windows")
    );
    assert_eq!(path_with(dir, Some("  ")), RTK_DIR);
    assert_eq!(path_with(dir, None), RTK_DIR);
}

#[test]
fn export_prefix_uses_double_quotes_and_a_posix_colon_path() {
    assert_eq!(
        export_prefix(Path::new(RTK_DIR)).as_deref(),
        Some(r#"export PATH="/c/Users/dudax/AppData/Local/Oxide/rtk/1.3.0:$PATH"; "#)
    );
}

#[test]
fn export_prefix_refuses_directories_that_cannot_sit_in_double_quotes() {
    for bad in [r"C:\a$b", r"C:\a`b", r#"C:\a"b"#, "C:\\a\nb"] {
        assert_eq!(export_prefix(Path::new(bad)), None, "{bad:?}");
    }
}

#[test]
fn resolvable_prefix_is_empty_when_no_directory_or_already_on_path() {
    let dir = Path::new(RTK_DIR);
    assert_eq!(resolvable_prefix(None, None).as_deref(), Some(""));
    assert_eq!(
        resolvable_prefix(Some(dir), Some(RTK_DIR)).as_deref(),
        Some("")
    );
}

#[test]
fn resolvable_prefix_exports_a_missing_directory_and_fails_open_on_unsafe_ones() {
    let dir = Path::new(RTK_DIR);
    assert_eq!(
        resolvable_prefix(Some(dir), Some(r"C:\tools")),
        export_prefix(dir)
    );
    assert_eq!(
        resolvable_prefix(Some(Path::new(r"C:\a$b")), Some(r"C:\tools")),
        None
    );
}
