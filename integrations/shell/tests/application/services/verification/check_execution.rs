use super::super::CheckStatus;
use super::fixtures::*;
use crate::domain::checks::StdoutMatch;
use std::path::PathBuf;

#[test]
fn passing_checks_and_unset_trace_pass_with_trace_skipped() {
    let runner = ScriptedRunner::new();
    let files = MemoryFiles::default();
    let env = Env::empty();
    let checks = vec![
        check("echo", "echo hi", 0, StdoutMatch::Equals(b"hi\n".to_vec())),
        check("exit", "exit 7", 7, StdoutMatch::Any),
    ];
    let report = service(&runner, checks, &files, &env).verify(&shell());
    let statuses: Vec<_> = report
        .results
        .iter()
        .map(|result| (result.name.as_str(), result.status))
        .collect();
    assert_eq!(
        statuses,
        vec![
            ("echo", CheckStatus::Passed),
            ("exit", CheckStatus::Passed),
            ("trace-start-exit", CheckStatus::Skipped),
        ]
    );
    assert_eq!(report.results[2].detail, "OXIDE_TRACE_PATH not set");
    assert!(report.passed(), "skipped checks must not fail the report");
}

#[test]
fn checks_run_in_the_configured_workdir() {
    let runner = ScriptedRunner::new();
    let files = MemoryFiles::default();
    let env = Env::empty();
    let checks = vec![check("echo", "echo hi", 0, StdoutMatch::Any)];
    let _ = service(&runner, checks, &files, &env).verify(&shell());
    let requests = runner.requests.borrow();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].cwd, PathBuf::from("workdir"));
}

#[test]
fn mismatch_fails_report_with_reason() {
    let runner = ScriptedRunner::new();
    let files = MemoryFiles::default();
    let env = Env::empty();
    let checks = vec![check("exit", "exit 3", 7, StdoutMatch::Any)];
    let report = service(&runner, checks, &files, &env).verify(&shell());
    assert!(!report.passed());
    assert_eq!(report.results[0].status, CheckStatus::Failed);
    assert_eq!(report.results[0].detail, "exit code Some(3), expected 7");
}

#[test]
fn spawn_failure_is_a_failed_check_not_a_panic() {
    let mut runner = ScriptedRunner::new();
    runner.fail_spawn = true;
    let files = MemoryFiles::default();
    let env = Env::empty();
    let checks = vec![check("echo", "echo hi", 0, StdoutMatch::Any)];
    let report = service(&runner, checks, &files, &env).verify(&shell());
    assert!(!report.passed());
    assert!(report.results[0].detail.contains("access denied"));
}
