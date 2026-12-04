use super::super::ExitStatus;

#[test]
fn only_zero_is_success() {
    assert!(ExitStatus::new(Some(0)).success());
    assert!(!ExitStatus::new(Some(7)).success());
    assert!(!ExitStatus::new(None).success());
}
