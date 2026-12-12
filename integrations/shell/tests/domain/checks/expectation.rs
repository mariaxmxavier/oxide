use super::super::{Expectation, StdoutMatch};
use crate::domain::execution::output::ExecutionOutput;
use crate::domain::execution::status::ExitStatus;

fn output(code: Option<i32>, stdout: &[u8]) -> ExecutionOutput {
    ExecutionOutput {
        stdout: stdout.to_vec(),
        stderr: Vec::new(),
        status: ExitStatus::new(code),
        pid: None,
    }
}

fn expect(exit_code: i32, stdout: StdoutMatch) -> Expectation {
    Expectation { exit_code, stdout }
}

#[test]
fn any_stdout_passes_on_matching_exit_code() {
    assert_eq!(
        expect(7, StdoutMatch::Any).mismatch(&output(Some(7), b"x")),
        None
    );
}

#[test]
fn exit_code_mismatch_is_reported_first() {
    let reason = expect(0, StdoutMatch::Equals(b"ok\n".to_vec()))
        .mismatch(&output(Some(1), b"ok\n"))
        .unwrap_or_default();
    assert_eq!(reason, "exit code Some(1), expected 0");
}

#[test]
fn missing_exit_code_fails() {
    let reason = expect(0, StdoutMatch::Any).mismatch(&output(None, b""));
    assert_eq!(reason.as_deref(), Some("exit code None, expected 0"));
}

#[test]
fn equals_is_byte_exact() {
    let expectation = expect(0, StdoutMatch::Equals(b"a\r\nb\n".to_vec()));
    assert_eq!(expectation.mismatch(&output(Some(0), b"a\r\nb\n")), None);
    assert!(expectation.mismatch(&output(Some(0), b"a\nb\n")).is_some());
}

#[test]
fn equals_accepts_utf8_bytes() {
    let expectation = expect(
        0,
        StdoutMatch::Equals(vec![0x68, 0xc3, 0xa9, 0x6c, 0x6c, 0x6f]),
    );
    assert_eq!(
        expectation.mismatch(&output(Some(0), "h\u{e9}llo".as_bytes())),
        None
    );
}

#[test]
fn contains_matches_substring() {
    let expectation = expect(0, StdoutMatch::Contains("/usr/bin".to_owned()));
    assert_eq!(
        expectation.mismatch(&output(Some(0), b"export PATH=/usr/bin:/bin")),
        None
    );
    let reason = expectation
        .mismatch(&output(Some(0), b"export PATH=/c/Windows"))
        .unwrap_or_default();
    assert!(reason.contains("does not contain"), "{reason}");
}
