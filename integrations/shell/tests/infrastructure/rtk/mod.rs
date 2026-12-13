//! Unit tests for the RTK rewriter: the answer policy, environment switches and the
//! fail-open spawn path. No test starts a real `rtk`.

use super::*;

fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
    let map: Vec<(String, String)> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    move |name: &str| {
        map.iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }
}

#[test]
fn exit_zero_with_a_changed_answer_is_used_without_its_line_ending() {
    assert_eq!(
        interpret(Some(0), "rtk git status\r\n", "git status"),
        Some("rtk git status".to_owned())
    );
}

#[test]
fn exit_three_with_a_changed_answer_is_used() {
    assert_eq!(
        interpret(Some(3), "rtk cargo test\n", "cargo test"),
        Some("rtk cargo test".to_owned())
    );
}

#[test]
fn other_exit_codes_keep_the_original() {
    for code in [Some(1), Some(2), Some(4), Some(-1), None] {
        assert_eq!(interpret(code, "rtk ls\n", "ls"), None, "exit {code:?}");
    }
}

#[test]
fn empty_or_unchanged_answers_keep_the_original() {
    assert_eq!(interpret(Some(0), "", "ls"), None);
    assert_eq!(interpret(Some(0), "\n", "ls"), None);
    assert_eq!(interpret(Some(0), "ls\n", "ls"), None);
}

#[test]
fn rtk_disabled_turns_rewriting_off() {
    for value in ["1", "true", "YES", " on "] {
        let rewriter = RtkRewriter::from_environment(env_of(&[("RTK_DISABLED", value)]));
        assert_eq!(rewriter.rewrite("ls"), None, "RTK_DISABLED={value}");
    }
}

#[test]
fn oxide_rtk_false_values_turn_rewriting_off() {
    for value in ["0", "false", "off", "no", "NO"] {
        let rewriter = RtkRewriter::from_environment(env_of(&[("OXIDE_RTK", value)]));
        assert!(!rewriter.enabled, "OXIDE_RTK={value}");
    }
}

#[test]
fn unrelated_switch_values_keep_rewriting_on() {
    let rewriter =
        RtkRewriter::from_environment(env_of(&[("RTK_DISABLED", "0"), ("OXIDE_RTK", "1")]));
    assert!(rewriter.enabled);
}

#[test]
fn a_missing_program_fails_open() {
    let rewriter = RtkRewriter::from_environment(env_of(&[(
        "OXIDE_RTK_PATH",
        "Z:/definitely/missing/rtk.exe",
    )]));
    assert_eq!(rewriter.program, PathBuf::from("rtk"));
    let missing = RtkRewriter {
        program: PathBuf::from("Z:/definitely/missing/rtk-test-only.exe"),
        enabled: true,
    };
    assert_eq!(missing.rewrite("git status"), None);
}

#[test]
fn the_tool_dir_is_the_pinned_programs_directory_and_none_when_found_on_path() {
    let exe = std::env::current_exe().unwrap_or_default();
    let pinned = RtkRewriter::from_environment(env_of(&[(
        "OXIDE_RTK_PATH",
        exe.to_str().unwrap_or_default(),
    )]));
    assert_eq!(pinned.tool_dir(), exe.parent().map(Path::to_path_buf));
    assert_eq!(RtkRewriter::from_environment(env_of(&[])).tool_dir(), None);
}
