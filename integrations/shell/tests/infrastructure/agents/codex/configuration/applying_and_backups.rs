use super::planning::Supported;
use super::*;

#[test]
fn apply_backs_up_existing_file_before_writing() {
    let (files, shell, home) = fixture();
    let target = home.join("config.toml");
    files
        .files
        .borrow_mut()
        .insert(target.clone(), "model = \"m\"\n".to_owned());
    let configurator = CodexConfigurator::with_capability(&files, &FixedClock, &Supported);
    let plan = configurator
        .plan(&shell, &home)
        .unwrap_or_else(|error| unreachable!("{error}"));
    let backup = configurator
        .apply(&plan)
        .unwrap_or_else(|error| unreachable!("{error}"));
    let expected_backup = home.join("config.toml.oxide-bak-20261204T101112Z");
    assert_eq!(backup, Some(expected_backup.clone()));
    let stored = files.files.borrow();
    assert_eq!(
        stored.get(&expected_backup).map(String::as_str),
        Some("model = \"m\"\n")
    );
    assert_eq!(stored.get(&target), plan.content.as_ref());
}

#[test]
fn apply_without_existing_file_writes_no_backup() {
    let (files, shell, home) = fixture();
    let configurator = CodexConfigurator::with_capability(&files, &FixedClock, &Supported);
    let plan = configurator
        .plan(&shell, &home)
        .unwrap_or_else(|error| unreachable!("{error}"));
    let backup = configurator
        .apply(&plan)
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(backup, None);
    assert_eq!(files.files.borrow().len(), 2);
}

#[test]
fn second_backup_in_the_same_second_gets_a_new_name() {
    let (files, shell, home) = fixture();
    let target = home.join("config.toml");
    files
        .files
        .borrow_mut()
        .insert(target, "model = \"m\"\n".to_owned());
    let configurator = CodexConfigurator::with_capability(&files, &FixedClock, &Supported);
    let first_plan = configurator
        .plan(&shell, &home)
        .unwrap_or_else(|error| unreachable!("{error}"));
    let first = configurator
        .apply(&first_plan)
        .unwrap_or_else(|error| unreachable!("{error}"));
    let other = ShellPath::new(home.join("other").join("bash.exe"))
        .unwrap_or_else(|error| unreachable!("{error}"));
    files
        .files
        .borrow_mut()
        .insert(other.as_path().to_path_buf(), String::new());
    let second_plan = configurator
        .plan(&other, &home)
        .unwrap_or_else(|error| unreachable!("{error}"));
    let second = configurator
        .apply(&second_plan)
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(
        first,
        Some(home.join("config.toml.oxide-bak-20261204T101112Z"))
    );
    assert_eq!(
        second,
        Some(home.join("config.toml.oxide-bak-20261204T101112Z-1"))
    );
    assert_eq!(
        files
            .files
            .borrow()
            .get(&home.join("config.toml.oxide-bak-20261204T101112Z"))
            .map(String::as_str),
        Some("model = \"m\"\n")
    );
}

#[test]
fn failed_backup_leaves_target_untouched() {
    let (mut files, shell, home) = fixture();
    files.fail_copy = true;
    let target = home.join("config.toml");
    files
        .files
        .borrow_mut()
        .insert(target.clone(), "model = \"m\"\n".to_owned());
    let configurator = CodexConfigurator::with_capability(&files, &FixedClock, &Supported);
    let plan = configurator
        .plan(&shell, &home)
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert!(matches!(
        configurator.apply(&plan),
        Err(ConfigurationError::Io { .. })
    ));
    assert_eq!(
        files.files.borrow().get(&target).map(String::as_str),
        Some("model = \"m\"\n")
    );
}
