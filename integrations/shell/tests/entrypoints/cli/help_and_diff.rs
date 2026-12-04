use super::super::{Invocation, line_diff};
use super::fixtures::*;

#[test]
fn help_wins_anywhere() {
    assert_eq!(parsed(&["--help"]), Ok(Invocation::Help));
    assert_eq!(parsed(&["verify", "-h"]), Ok(Invocation::Help));
}

#[test]
fn diff_lists_only_changed_lines_in_order() {
    let before = "# c\nmodel = \"m\"\n[windows]\nshell_path = \"old\"\n";
    let after = "# c\nmodel = \"m\"\n[windows]\nshell_path = \"new\"\n";
    assert_eq!(
        line_diff(before, after),
        vec![
            "-shell_path = \"old\"".to_owned(),
            "+shell_path = \"new\"".to_owned()
        ]
    );
}

#[test]
fn diff_of_new_file_adds_every_line() {
    assert_eq!(
        line_diff("", "[windows]\nshell_path = \"x\"\n"),
        vec!["+[windows]".to_owned(), "+shell_path = \"x\"".to_owned()]
    );
    assert_eq!(line_diff("a\n", "a\n"), Vec::<String>::new());
}
