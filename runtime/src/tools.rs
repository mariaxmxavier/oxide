//! In-process `awk`, `diff`, `grep`, `sed`, `which` and `chmod` for the Oxide shell.

use std::ffi::{OsStr, OsString};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;

use diffutilslib::params::{Format, parse_params};
use diffutilslib::{context_diff, ed_diff, normal_diff, side_by_side_diff, unified_diff};

/// The command table entry shape used by the bundled-command registry.
pub type Command = fn(Vec<OsString>) -> i32;

/// The commands this module adds to the uutils and findutils set.
#[must_use]
pub fn commands() -> Vec<(&'static str, Command)> {
    vec![
        ("grep", grep as Command),
        ("sed", sed as Command),
        ("awk", awk as Command),
        ("diff", diff as Command),
        ("which", which_command as Command),
        ("chmod", chmod as Command),
    ]
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "signature fixed by the bundled-command table"
)]
fn grep(args: Vec<OsString>) -> i32 {
    uu_grep::uumain(args.into_iter())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "signature fixed by the bundled-command table"
)]
fn sed(args: Vec<OsString>) -> i32 {
    sed::sed::uumain(args.into_iter())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "signature fixed by the bundled-command table"
)]
fn diff(args: Vec<OsString>) -> i32 {
    let params = match parse_params(args.into_iter().peekable()) {
        Ok(params) => params,
        Err(error) => {
            eprintln!("{error}");
            return 2;
        }
    };
    let identical = |params: &diffutilslib::params::Params| {
        if params.report_identical_files {
            println!(
                "Files {} and {} are identical",
                params.from.to_string_lossy(),
                params.to.to_string_lossy()
            );
        }
    };
    if (params.from == "-" && params.to == "-")
        || same_file::is_same_file(&params.from, &params.to).unwrap_or(false)
    {
        identical(&params);
        return 0;
    }
    let read = |path: &OsString| -> io::Result<Vec<u8>> {
        if path == "-" {
            let mut content = Vec::new();
            io::stdin().read_to_end(&mut content)?;
            Ok(content)
        } else {
            std::fs::read(path)
        }
    };
    let mut failed = false;
    let mut load = |path: &OsString| {
        read(path).unwrap_or_else(|error| {
            eprintln!("diff: {}: {error}", path.to_string_lossy());
            failed = true;
            Vec::new()
        })
    };
    let from = load(&params.from);
    let to = load(&params.to);
    if failed {
        return 2;
    }
    let result = match params.format {
        Format::Normal => normal_diff(&from, &to, &params),
        Format::Unified => unified_diff(&from, &to, &params),
        Format::Context => context_diff(&from, &to, &params),
        Format::Ed => match ed_diff(&from, &to, &params) {
            Ok(result) => result,
            Err(error) => {
                eprintln!("{error}");
                return 2;
            }
        },
        Format::SideBySide => {
            let mut output = io::stdout().lock();
            side_by_side_diff(&from, &to, &mut output, &params)
        }
    };
    if params.brief && !result.is_empty() {
        println!(
            "Files {} and {} differ",
            params.from.to_string_lossy(),
            params.to.to_string_lossy()
        );
    } else if io::stdout().write_all(&result).is_err() {
        return 2;
    }
    if result.is_empty() {
        identical(&params);
        0
    } else {
        1
    }
}

/// Unescapes the value of an `awk -v name=value` assignment like a string literal.
fn unescape_assignment(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "signature fixed by the bundled-command table"
)]
fn awk(args: Vec<OsString>) -> i32 {
    match run_awk(&args[1..]) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("awk: {message}");
            2
        }
    }
}

fn run_awk(args: &[OsString]) -> Result<i32, String> {
    let text: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let mut field_separator = " ".to_string();
    let mut program: Option<String> = None;
    let mut files: Vec<String> = Vec::new();
    let mut variables: Vec<(String, String)> = Vec::new();
    let mut index = 0;
    let value_of = |index: &mut usize, flag: &str| -> Result<String, String> {
        *index += 1;
        text.get(*index)
            .cloned()
            .ok_or_else(|| format!("option {flag} requires an argument"))
    };
    while index < text.len() {
        let arg = text[index].as_str();
        match arg {
            "--version" => {
                println!("awk (awk-rs {})", env!("CARGO_PKG_VERSION"));
                return Ok(0);
            }
            "-F" => field_separator = value_of(&mut index, "-F")?,
            "-v" => {
                let assignment = value_of(&mut index, "-v")?;
                let (name, value) = assignment
                    .split_once('=')
                    .ok_or_else(|| format!("invalid variable assignment: {assignment}"))?;
                variables.push((name.to_string(), unescape_assignment(value)));
            }
            "-f" => {
                let path = value_of(&mut index, "-f")?;
                program = Some(std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?);
            }
            "--" => {
                files.extend(text[index + 1..].iter().cloned());
                break;
            }
            _ if arg.starts_with("-F") => field_separator = arg[2..].to_string(),
            _ if arg.starts_with('-') && arg != "-" => {
                return Err(format!("unknown option: {arg}"));
            }
            _ if program.is_none() => program = Some(arg.to_string()),
            _ => files.push(arg.to_string()),
        }
        index += 1;
    }
    let source = program.ok_or("no program provided")?;
    let tokens = awk_rs::Lexer::new(&source)
        .tokenize()
        .map_err(|e| e.to_string())?;
    let parsed = awk_rs::Parser::new(tokens)
        .parse()
        .map_err(|e| e.to_string())?;
    let mut interpreter = awk_rs::Interpreter::new(&parsed);
    interpreter.set_fs(&field_separator);
    let mut script_args = vec!["awk".to_string()];
    script_args.extend(files.iter().cloned());
    interpreter.set_args(script_args);
    for (name, value) in &variables {
        interpreter.set_variable(name, value);
    }
    let mut inputs: Vec<Box<dyn BufRead>> = Vec::new();
    let mut names = Vec::new();
    if files.is_empty() {
        inputs.push(Box::new(BufReader::new(io::stdin())));
        names.push(String::new());
    }
    for file in &files {
        if file == "-" {
            inputs.push(Box::new(BufReader::new(io::stdin())));
        } else {
            let opened = std::fs::File::open(file).map_err(|e| format!("{file}: {e}"))?;
            inputs.push(Box::new(BufReader::new(opened)));
        }
        names.push(file.clone());
    }
    interpreter.set_filenames(names);
    let stdout = io::stdout();
    let mut output = stdout.lock();
    interpreter
        .run(inputs, &mut output)
        .map_err(|e| e.to_string())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "signature fixed by the bundled-command table"
)]
fn which_command(args: Vec<OsString>) -> i32 {
    let mut all = false;
    let mut status = 0;
    let mut names = Vec::new();
    for arg in &args[1..] {
        match arg.to_str() {
            Some("-a" | "--all") => all = true,
            Some("-s" | "--silent" | "-q") => {}
            _ => names.push(arg.clone()),
        }
    }
    if names.is_empty() {
        return 1;
    }
    for name in names {
        let found: Vec<_> = which::which_all(&name).map_or_else(|_| Vec::new(), Iterator::collect);
        if found.is_empty() {
            status = 1;
        }
        for path in found.iter().take(if all { usize::MAX } else { 1 }) {
            println!("{}", path.display().to_string().replace('\\', "/"));
        }
    }
    status
}

/// Applies a `chmod` mode to the only permission Windows has, the read-only attribute.
#[allow(
    clippy::needless_pass_by_value,
    reason = "signature fixed by the bundled-command table"
)]
fn chmod(args: Vec<OsString>) -> i32 {
    let mut operands: Vec<&OsString> = Vec::new();
    for arg in &args[1..] {
        let text = arg.to_string_lossy();
        // Options (-R, -f, -v) are accepted; a symbolic mode such as -w is not an option.
        if matches!(text.as_ref(), "-R" | "-f" | "-v" | "-c" | "--recursive") {
            continue;
        }
        operands.push(arg);
    }
    let Some((mode, files)) = operands.split_first() else {
        eprintln!("chmod: missing operand");
        return 1;
    };
    let Some(writable) = writable_after(&mode.to_string_lossy()) else {
        eprintln!("chmod: invalid mode: '{}'", mode.to_string_lossy());
        return 1;
    };
    let mut status = 0;
    for file in files {
        let result = std::fs::metadata(file).and_then(|meta| {
            let mut permissions = meta.permissions();
            match writable {
                Change::Writable(writable) => permissions.set_readonly(!writable),
                Change::Keep => return Ok(()),
            }
            std::fs::set_permissions(file, permissions)
        });
        if let Err(error) = result {
            eprintln!("chmod: cannot access '{}': {error}", display(file));
            status = 1;
        }
    }
    status
}

fn display(path: &OsStr) -> String {
    Path::new(path).display().to_string()
}

/// What a chmod mode does to the read-only attribute.
enum Change {
    Keep,
    Writable(bool),
}

/// The effect of `mode` on write permission, or `None` when the mode is invalid.
fn writable_after(mode: &str) -> Option<Change> {
    if !mode.is_empty() && mode.chars().all(|c| c.is_digit(8)) {
        let bits = u32::from_str_radix(mode, 8).ok()?;
        return Some(Change::Writable(bits & 0o200 != 0));
    }
    let mut result = Change::Keep;
    for clause in mode.split(',') {
        let split = clause.find(['+', '-', '='])?;
        let (who, rest) = clause.split_at(split);
        if !who.chars().all(|c| "ugoa".contains(c)) {
            return None;
        }
        let mut chars = rest.chars();
        let op = chars.next()?;
        let perms: String = chars.collect();
        if !perms.chars().all(|c| "rwxXstugo".contains(c)) {
            return None;
        }
        let affects_owner = who.is_empty() || who.contains('u') || who.contains('a');
        if affects_owner && (perms.contains('w') || op == '=') {
            result = Change::Writable(match op {
                '+' => true,
                '-' => false,
                _ => perms.contains('w'),
            });
        }
    }
    Some(result)
}
