use super::*;

#[test]
fn plan_reads_but_never_writes() {
    let (files, shell, home) = fixture();
    let before = files.files.borrow().clone();
    let plan = CodexConfigurator::new(&files, &FixedClock)
        .plan(&shell, &home)
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert!(plan.changed);
    assert_eq!(plan.target, Some(home.join("config.toml")));
    assert_eq!(*files.files.borrow(), before);
}

#[test]
fn plan_rejects_sh_exe_and_missing_shell() {
    let (files, _, home) = fixture();
    let configurator = CodexConfigurator::new(&files, &FixedClock);
    let sh = ShellPath::new(std::env::temp_dir().join("sh.exe"))
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert!(matches!(
        configurator.plan(&sh, &home),
        Err(ConfigurationError::InvalidShell(_))
    ));
    let missing = ShellPath::new(std::env::temp_dir().join("absent").join("bash.exe"))
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert!(matches!(
        configurator.plan(&missing, &home),
        Err(ConfigurationError::InvalidShell(_))
    ));
}
