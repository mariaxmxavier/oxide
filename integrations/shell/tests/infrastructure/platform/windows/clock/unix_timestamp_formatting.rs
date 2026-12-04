use super::*;

#[test]
fn formats_unix_epoch() {
    assert_eq!(format_rfc3339(0), "1970-01-01T00:00:00Z");
}

#[test]
fn formats_leap_day_2024() {
    assert_eq!(format_rfc3339(1_709_164_800), "2024-02-29T00:00:00Z");
}

#[test]
fn formats_project_date_with_time() {
    // 2026-12-04T10:11:12Z
    assert_eq!(format_rfc3339(1_796_379_072), "2026-12-04T10:11:12Z");
    assert_eq!(format_compact(1_796_379_072), "20261204T101112Z");
}

#[test]
fn formats_before_epoch() {
    assert_eq!(format_rfc3339(-1), "1969-12-31T23:59:59Z");
}
