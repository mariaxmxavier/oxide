use super::super::{integer_field, probe_trace_mismatch};

#[test]
fn probe_trace_ignores_records_of_other_processes() {
    let appended = "\
{\"pid\":5,\"argv\":[\"bash.exe\",\"-c\",\"ls\"],\"event\":\"start\"}
{\"pid\":9,\"argv\":[\"bash.exe\",\"-c\",\"echo oxide-trace-probe\"],\"event\":\"start\"}
{\"ts\":\"t\",\"pid\":5,\"event\":\"exit\",\"exit_code\":0,\"duration_ms\":1}
";
    assert_eq!(
        probe_trace_mismatch(appended, 9).as_deref(),
        Some("no exit record for probe pid 9")
    );
    let complete = format!(
        "{appended}{{\"ts\":\"t\",\"pid\":9,\"event\":\"exit\",\"exit_code\":0,\"duration_ms\":1}}\n"
    );
    assert_eq!(probe_trace_mismatch(&complete, 9), None);
}

#[test]
fn probe_trace_accepts_the_argument_free_runtime_schema() {
    // The runtime's versioned schema carries no argv, so only the pid can match.
    let appended = "\
{\"schema_version\":1,\"ts\":\"t\",\"component\":\"oxide-runtime\",\"event\":\"start\",\"pid\":41}
{\"schema_version\":1,\"ts\":\"t\",\"component\":\"oxide-runtime\",\"event\":\"exit\",\"pid\":41,\"exit_code\":0}
";
    assert_eq!(probe_trace_mismatch(appended, 41), None);
    assert_eq!(
        probe_trace_mismatch(appended, 42).as_deref(),
        Some("no start record for probe pid 42 appended to the trace file")
    );
}

#[test]
fn probe_trace_reports_a_nonzero_exit_for_the_probe_pid() {
    let appended = "\
{\"schema_version\":1,\"event\":\"start\",\"pid\":7}
{\"schema_version\":1,\"event\":\"exit\",\"pid\":7,\"exit_code\":3}
";
    assert_eq!(
        probe_trace_mismatch(appended, 7).as_deref(),
        Some("exit record for probe pid 7 has exit_code Some(3), expected 0")
    );
}

#[test]
fn integer_field_reads_only_exact_keys() {
    let line = "{\"ppid\":3,\"pid\": 42,\"exit_code\":-1}";
    assert_eq!(integer_field(line, "pid"), Some(42));
    assert_eq!(integer_field(line, "ppid"), Some(3));
    assert_eq!(integer_field(line, "exit_code"), Some(-1));
    assert_eq!(integer_field(line, "duration_ms"), None);
    assert_eq!(integer_field("{\"pid\":\"x\"}", "pid"), None);
}
