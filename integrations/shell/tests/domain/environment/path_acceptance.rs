use super::super::ShellPath;
use super::fixtures::absolute;

#[test]
fn accepts_absolute_bash_exe() {
    let path = absolute("bash.exe");
    let shell = ShellPath::new(path.clone()).unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(shell.as_path(), path.as_path());
    assert_eq!(shell.display(), path.display().to_string());
    assert!(shell.is_bash());
}

#[test]
fn accepts_sh_exe_but_reports_it_is_not_bash() {
    let shell = ShellPath::new(absolute("sh.exe")).unwrap_or_else(|error| unreachable!("{error}"));
    assert!(!shell.is_bash());
}

#[test]
fn file_name_comparison_ignores_case() {
    let shell =
        ShellPath::new(absolute("BASH.EXE")).unwrap_or_else(|error| unreachable!("{error}"));
    assert!(shell.is_bash());
}
