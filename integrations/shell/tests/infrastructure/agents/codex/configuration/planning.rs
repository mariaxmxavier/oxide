use super::super::{CodexCapabilityProbe, ShellPathSupport};
use super::*;

pub(super) struct Supported;

impl CodexCapabilityProbe for Supported {
    fn shell_path_support(&self) -> Result<ShellPathSupport, ConfigurationError> {
        Ok(ShellPathSupport::Supported)
    }
}

#[test]
fn plan_reads_but_never_writes() {
    let (files, shell, home) = fixture();
    let before = files.files.borrow().clone();
    let support = Supported;
    let plan = CodexConfigurator::with_capability(&files, &FixedClock, &support)
        .plan(&shell, &home)
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert!(plan.status.changed());
    assert_eq!(plan.target, Some(home.join("config.toml")));
    assert_eq!(*files.files.borrow(), before);
}

#[test]
fn plan_rejects_sh_exe_and_missing_shell() {
    let (files, _, home) = fixture();
    let support = Supported;
    let configurator = CodexConfigurator::with_capability(&files, &FixedClock, &support);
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
