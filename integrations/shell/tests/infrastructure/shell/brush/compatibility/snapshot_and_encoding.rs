use super::*;

#[test]
fn snapshot_check_uses_claude_argv_shape() {
    let checks = BrushContract.checks();
    let snapshot = checks
        .iter()
        .find(|check| check.name == "argv-c-l-snapshot-shape");
    let argv = snapshot.map(|check| check.argv[..2].to_vec());
    assert_eq!(argv, Some(vec!["-c".to_owned(), "-l".to_owned()]));
}

#[test]
fn utf8_check_expects_exact_bytes() {
    let checks = BrushContract.checks();
    let utf8 = checks.iter().find(|check| check.name == "utf8");
    assert_eq!(
        utf8.map(|check| check.expectation.stdout.clone()),
        Some(crate::domain::checks::StdoutMatch::Equals(vec![
            0x68, 0xc3, 0xa9, 0x6c, 0x6c, 0x6f, 0x0a
        ]))
    );
}
