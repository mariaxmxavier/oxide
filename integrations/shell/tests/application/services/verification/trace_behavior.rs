use super::super::CheckStatus;
use super::fixtures::*;
use std::collections::HashMap;
use std::path::PathBuf;

#[test]
fn empty_trace_variable_is_treated_as_unset() {
    let runner = ScriptedRunner::new();
    let files = MemoryFiles::default();
    let env = Env(HashMap::from([(
        "OXIDE_TRACE_PATH".to_owned(),
        String::new(),
    )]));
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
fn trace_passes_with_the_argument_free_runtime_schema() {
    let files = MemoryFiles::default();
    let mut runner = ScriptedRunner::new();
    runner.files = Some(&files);
    runner.runtime_schema = true;
    let env = Env::with_trace();
    let report = service(&runner, Vec::new(), &files, &env).verify(&shell());
    assert_eq!(
        report.results[0].status,
        CheckStatus::Passed,
        "{:?}",
        report.results[0]
    );
    let written = files
        .content
        .borrow()
        .get(&PathBuf::from(TRACE))
        .cloned()
        .unwrap_or_default();
    assert!(!written.contains("argv"), "{written}");
}

#[test]
fn trace_fails_when_the_shell_reports_no_probe_pid() {
    let files = MemoryFiles::default();
    let mut runner = ScriptedRunner::new();
    runner.files = Some(&files);
    runner.report_pid = false;
    let env = Env::with_trace();
    let report = service(&runner, Vec::new(), &files, &env).verify(&shell());
    assert_eq!(report.results[0].status, CheckStatus::Failed);
    assert!(
        report.results[0]
            .detail
            .contains("did not report the probe process id")
    );
}

#[test]
fn concurrent_records_from_other_processes_do_not_stand_in_for_the_probe() {
    let files = MemoryFiles::default();
    files.append(
        TRACE,
        "{\"pid\":99,\"event\":\"start\"}\n{\"pid\":99,\"event\":\"exit\",\"exit_code\":0}\n",
    );
    let runner = ScriptedRunner::new();
    let env = Env::with_trace();
    let report = service(&runner, Vec::new(), &files, &env).verify(&shell());
    assert_eq!(report.results[0].status, CheckStatus::Failed);
    assert!(
        report.results[0]
            .detail
            .contains("no start record for probe pid 41")
    );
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
