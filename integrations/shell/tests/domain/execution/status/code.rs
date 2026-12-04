use super::super::ExitStatus;

#[test]
fn code_is_preserved() {
    assert_eq!(ExitStatus::new(Some(7)).code(), Some(7));
    assert_eq!(ExitStatus::new(None).code(), None);
}
