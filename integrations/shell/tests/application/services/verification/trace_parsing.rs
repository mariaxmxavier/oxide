use super::super::{integer_field, probe_trace_mismatch};

#[test]
fn probe_trace_ignores_records_of_other_processes() {
    let appended = "\
{\"pid\":5,\"argv\":[\"bash.exe\",\"-c\",\"ls\"],\"event\":\"start\"}
{\"pid\":9,\"argv\":[\"bash.exe\",\"-c\",\"echo oxide-trace-probe\"],\"event\":\"start\"}
{\"ts\":\"t\",\"pid\":5,\"event\":\"exit\",\"exit_code\":0,\"duration_ms\":1}
";
    assert_eq!(
        probe_trace_mismatch(appended).as_deref(),
        Some("no exit record for probe pid 9")
    );
    let complete = format!(
        "{appended}{{\"ts\":\"t\",\"pid\":9,\"event\":\"exit\",\"exit_code\":0,\"duration_ms\":1}}\n"
    );
    assert_eq!(probe_trace_mismatch(&complete), None);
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
