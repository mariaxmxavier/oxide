use super::*;

#[test]
fn creates_windows_table_in_empty_document() {
    assert_eq!(shell_path_of(&merged("")).as_deref(), Some(SHELL));
}

#[test]
fn preserves_comments_and_unrelated_keys() {
    let existing = "# top comment\nmodel = \"gpt\" # inline\n\n[windows]\n# keep me\nsandbox = \"elevated\"\n\n[profiles.fast]\nmodel = \"mini\"\n";
    let result = merged(existing);
    for kept in [
        "# top comment",
        "model = \"gpt\" # inline",
        "# keep me",
        "sandbox = \"elevated\"",
        "[profiles.fast]",
        "model = \"mini\"",
    ] {
        assert!(result.contains(kept), "{kept} missing from {result}");
    }
    assert_eq!(shell_path_of(&result).as_deref(), Some(SHELL));
}

#[test]
fn updates_existing_value_in_place() {
    let result = merged("[windows]\nshell_path = \"old\"\nsandbox = \"x\"\n");
    assert_eq!(
        result,
        format!(
            "[windows]\nshell_path = {}\nsandbox = \"x\"\n",
            toml_edit::value(SHELL)
        )
    );
}

#[test]
fn is_idempotent() {
    let once = merged("[windows]\nshell_path = \"old\"\n");
    let twice = merge_shell_path(&once, SHELL).unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(once, twice);
}

#[test]
fn rejects_windows_that_is_not_a_table() {
    let error = merge_shell_path("windows = 1\n", SHELL)
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(error.contains("not a table"), "{error}");
}

#[test]
fn rejects_invalid_toml() {
    assert!(matches!(
        merge_shell_path("[windows\n", SHELL),
        Err(ConfigurationError::Toml(_))
    ));
}
