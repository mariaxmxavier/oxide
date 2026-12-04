use super::super::{LOG_COMPONENT, LogRecord};

#[test]
fn records_are_attributed_to_oxide_shell() {
    let record = LogRecord::new("2026-12-04T10:11:12Z", "verify", "ok", "13 checks");
    assert_eq!(record.component, LOG_COMPONENT);
    assert_eq!(record.component, "oxide-shell");
    assert_eq!(record.command, "verify");
    assert_eq!(record.outcome, "ok");
    assert_eq!(record.detail, "13 checks");
}
