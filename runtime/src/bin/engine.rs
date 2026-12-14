//! Direct Brush interpreter process launched by Oxide's Bash compatibility binaries.

use std::ffi::OsString;

use brush_shell::bundled::{self, BundledFn, DISPATCH_FLAG};

fn main() {
    bundled::install(oxide_runtime::bundled_commands());
    if std::env::args_os()
        .nth(1)
        .is_some_and(|flag| flag == DISPATCH_FLAG)
    {
        let code = dispatch(&std::env::args_os().skip(2).collect::<Vec<_>>());
        std::process::exit(code);
    }
    brush_shell::entry::run();
}

/// Runs one bundled utility, translating POSIX-style path operands first.
fn dispatch(rest: &[OsString]) -> i32 {
    let Some((name, operands)) = rest.split_first() else {
        eprintln!("oxide: {DISPATCH_FLAG} requires a command name");
        return 2;
    };
    let name_text = name.to_string_lossy();
    let Some(function) = bundled::registry().and_then(|registry| registry.get(name_text.as_ref()))
    else {
        eprintln!("oxide: unknown bundled command: {name_text}");
        return 127;
    };
    let function: BundledFn = *function;
    let mut argv = vec![name.clone()];
    if oxide_runtime::takes_mixed_operands(&name_text) {
        argv.extend(
            operands
                .iter()
                .map(|arg| oxide_runtime::native_operand_if_file(arg)),
        );
    } else if oxide_runtime::takes_paths(&name_text) {
        argv.extend(
            operands
                .iter()
                .map(|arg| oxide_runtime::native_operand(arg)),
        );
    } else {
        argv.extend(operands.iter().cloned());
    }
    function(argv)
}
