use std::path::Path;

use super::super::{Check, Expectation, StdoutMatch};
use crate::domain::environment::EnvironmentVariable;

#[test]
fn request_uses_check_fields_and_workdir() {
    let check = Check {
        name: "env",
        argv: vec!["-c".to_owned(), "echo $X".to_owned()],
        env: vec![EnvironmentVariable::new("X", "1")],
        stdin: b"in".to_vec(),
        expectation: Expectation {
            exit_code: 0,
            stdout: StdoutMatch::Any,
        },
    };
    let request = check.request(Path::new("work"));
    assert_eq!(request.argv, check.argv);
    assert_eq!(request.cwd, Path::new("work"));
    assert_eq!(request.env, check.env);
    assert_eq!(request.stdin, b"in".to_vec());
}
