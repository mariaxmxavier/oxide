use std::path::PathBuf;

use super::super::ExecutionRequest;

#[test]
fn new_request_has_no_extra_env_or_stdin() {
    let request = ExecutionRequest::new(vec!["-c".to_owned()], PathBuf::from("work"));
    assert_eq!(request.argv, vec!["-c".to_owned()]);
    assert_eq!(request.cwd, PathBuf::from("work"));
    assert_eq!(request.env, Vec::new());
    assert_eq!(request.stdin, Vec::<u8>::new());
}
