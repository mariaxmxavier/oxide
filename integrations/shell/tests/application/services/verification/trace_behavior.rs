use super::super::CheckStatus;
use super::fixtures::*;
use std::collections::HashMap;

#[test]
fn empty_trace_variable_is_treated_as_unset() {
    let runner = ScriptedRunner::new();
    let files = MemoryFiles::default();
    let env = Env(HashMap::from([("SILL_TRACE".to_owned(), String::new())]));
    let report = service(&runner, Vec::new(), &files, &env).verify(&shell());
    assert_eq!(report.results[0].status, CheckStatus::Skipped);
}

#[test]
fn trace_passes_when_start_and_exit_share_the_probe_pid() {
    let files = MemoryFiles::default();
    files.append(TRACE, "{\"pid\":1,\"event\":\"start\"}\n");
    let mut runner = ScriptedRunner::new();
    runner.files = Some(&files);
    let env = Env::with_trace();
    let report = service(&runner, Vec::new(), &files, &env).verify(&shell());
    assert_eq!(report.results.len(), 1);
    assert_eq!(
        report.results[0].status,
        CheckStatus::Passed,
        "{:?}",
        report.results[0]
    );
}

#[test]
fn trace_fails_when_nothing_is_appended() {
    let runner = ScriptedRunner::new();
    let files = MemoryFiles::default();
    let env = Env::with_trace();
    let report = service(&runner, Vec::new(), &files, &env).verify(&shell());
    assert_eq!(report.results[0].status, CheckStatus::Failed);
    assert!(report.results[0].detail.contains("no start record"));
    assert!(!report.passed());
}

#[test]
fn trace_fails_on_nonzero_probe_exit_record() {
    let files = MemoryFiles::default();
    let mut runner = ScriptedRunner::new();
    runner.files = Some(&files);
    runner.trace_exit_code = 2;
    let env = Env::with_trace();
    let report = service(&runner, Vec::new(), &files, &env).verify(&shell());
    assert_eq!(report.results[0].status, CheckStatus::Failed);
    assert!(report.results[0].detail.contains("exit_code Some(2)"));
}

#[test]
fn unreadable_trace_fails() {
    let runner = ScriptedRunner::new();
    let files = MemoryFiles {
        unreadable: true,
        ..MemoryFiles::default()
    };
    let env = Env::with_trace();
    let report = service(&runner, Vec::new(), &files, &env).verify(&shell());
    assert_eq!(report.results[0].status, CheckStatus::Failed);
    assert!(report.results[0].detail.starts_with("cannot read trace"));
}
