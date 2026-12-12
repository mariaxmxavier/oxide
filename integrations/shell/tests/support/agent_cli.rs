//! Agent CLI fixtures for isolated configuration tests.

use std::fs;
use std::path::Path;

pub(super) fn stub_agent(bin: &Path, name: &str, message: &str, exit_code: u8) {
    #[cfg(windows)]
    let (name, script) = (
        format!("{name}.cmd"),
        format!("@echo off\r\necho {message}\r\nexit /b {exit_code}\r\n"),
    );
    #[cfg(unix)]
    let script = format!("#!/bin/sh\nprintf '%s\\n' '{message}'\nexit {exit_code}\n");
    let path = bin.join(name);
    fs::write(&path, script).unwrap_or_else(|error| unreachable!("{error}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|error| unreachable!("{error}"));
    }
}
