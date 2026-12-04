use super::*;

#[test]
fn first_line_skips_blank_lines_and_trims() {
    assert_eq!(
        first_line(b"\r\ncodex-cli 0.173.0\r\nextra\n").as_deref(),
        Some("codex-cli 0.173.0")
    );
    assert_eq!(first_line(b""), None);
}
