use super::*;

#[test]
fn check_names_are_unique_and_cover_the_spec_list() {
    let checks = BrushContract.checks();
    let names: BTreeSet<&str> = checks.iter().map(|check| check.name).collect();
    assert_eq!(names.len(), checks.len());
    for required in [
        "argv-c",
        "argv-lc",
        "argv-c-l-snapshot-shape",
        "exit-status",
        "utf8",
        "pipes",
        "redirect-append",
        "redirect-clobber",
        "redirect-stderr",
        "cwd-inheritance",
        "env-passthrough",
        "env-passthrough-no-defaults",
        "crlf-stdin-passthrough",
    ] {
        assert!(names.contains(required), "missing {required}");
    }
}
