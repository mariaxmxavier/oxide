//! Environment variable retrieval for Windows.
//!
//! On Windows, well-known environment variable names are normalized to their
//! canonical POSIX forms (e.g. `Path` → `PATH`), and `HOME` is synthesized
//! from `USERPROFILE` or `HOMEDRIVE`+`HOMEPATH` if not already present.

use std::collections::BTreeMap;

/// Retrieves environment variables from the host process, applying
/// Windows-specific fixups.
///
/// Normalizes well-known variable names to POSIX conventions, copies
/// `TEMP`/`TMP` to `TMPDIR` (preserving originals for native Windows apps),
/// and synthesizes `HOME` if it is not natively defined.
///
/// A [`BTreeMap`] is used (rather than `HashMap`) so iteration order is
/// deterministic across runs. If two source variables collide under the same
/// canonical name (e.g. both `Path` and `PATH` are set to different values),
/// the conflict is logged and the last-seen value wins.
pub(crate) fn get_host_env_vars() -> impl Iterator<Item = (String, String)> {
    collect_host_env_vars(std::env::vars())
}

/// Collects and normalizes a set of environment variables. Exposed as a
/// pure function (taking the source iterator) so it can be unit-tested
/// without touching the process environment.
fn collect_host_env_vars<I>(source: I) -> std::collections::btree_map::IntoIter<String, String>
where
    I: IntoIterator<Item = (String, String)>,
{
    let mut vars = BTreeMap::new();

    // Normalize host env vars and inject them into the map.
    for (k, v) in source {
        let normalized = normalize_env_name(&k);
        let v = if normalized == "PATH" {
            shell_path_list(&v)
        } else {
            v
        };
        if let Some(existing) = vars.get(&normalized)
            && existing != &v
        {
            tracing::warn!(
                "environment variable collision under canonical name {normalized}: \
                 two different values were supplied (last-write wins)"
            );
        }
        vars.insert(normalized, v);
    }

    // Synthesize HOME from Windows-native variables if not already present.
    if !vars.contains_key("HOME") {
        let home = vars.get("USERPROFILE").cloned().or_else(|| {
            let d = vars.get("HOMEDRIVE")?;
            let p = vars.get("HOMEPATH")?;
            Some(format!("{d}{p}"))
        });
        if let Some(home) = home {
            vars.insert("HOME".to_string(), home);
        }
    }

    // Copy TEMP/TMP to TMPDIR if TMPDIR doesn't already exist.
    if !vars.contains_key("TMPDIR")
        && let Some(tmp) = vars.get("TEMP").or_else(|| vars.get("TMP")).cloned()
    {
        vars.insert("TMPDIR".to_string(), tmp);
    }

    vars.into_iter()
}

/// Converts a Windows PATH-style list (`C:\a;D:\b`) to the POSIX form the shell shows (`/c/a:/d/b`).
///
/// Entries that are not drive paths are kept as written, with backslashes made forward slashes.
/// A list that is already POSIX style (no `;`, no drive letters) is returned unchanged.
pub(crate) fn shell_path_list(value: &str) -> String {
    split_entries(value)
        .into_iter()
        .map(|entry| posix_entry(&entry))
        .collect::<Vec<_>>()
        .join(":")
}

/// Converts a shell PATH-style list (`/c/a:/d/b`, or any mix with `;` and drive paths) to the
/// Windows form (`C:\a;D:\b`) that spawned programs expect.
pub(crate) fn native_path_list(value: &str) -> String {
    split_entries(value)
        .into_iter()
        .map(|entry| native_entry(&entry))
        .collect::<Vec<_>>()
        .join(";")
}

/// Splits a PATH-style list on `;` and on `:`, except for the colon of a drive letter (`C:\x`, `C:/x`).
fn split_entries(value: &str) -> Vec<String> {
    let chars: Vec<char> = value.chars().collect();
    let mut entries = Vec::new();
    let mut current = String::new();
    for (index, &c) in chars.iter().enumerate() {
        let drive_colon = c == ':'
            && current.len() == 1
            && current.chars().all(|l| l.is_ascii_alphabetic())
            && matches!(chars.get(index + 1), Some('\\' | '/'));
        if c == ';' || (c == ':' && !drive_colon) {
            entries.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    entries.push(current);
    entries.retain(|entry| !entry.is_empty());
    entries
}

fn posix_entry(entry: &str) -> String {
    let bytes = entry.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let rest = entry[2..].replace('\\', "/");
        let rest = rest.trim_end_matches('/');
        let rest = if rest.starts_with('/') || rest.is_empty() {
            rest.to_string()
        } else {
            format!("/{rest}")
        };
        format!("/{}{rest}", (bytes[0] as char).to_ascii_lowercase())
    } else {
        entry.replace('\\', "/")
    }
}

fn native_entry(entry: &str) -> String {
    match super::fs::translate_posix_path(std::path::Path::new(entry)) {
        Some(native) => native.to_string_lossy().into_owned(),
        None => entry.to_string(),
    }
}

/// Normalizes the case of well-known environment variable names to their
/// canonical POSIX forms (`Path` → `PATH`, `home` → `HOME`).
///
/// # Arguments
///
/// * `name` - The environment variable name to normalize.
fn normalize_env_name(name: &str) -> String {
    // Normalize well-known variable names so that later lookups by
    // canonical (uppercase) spelling always succeed regardless of the
    // host's original casing.
    const WELL_KNOWN: &[&str] = &[
        "PATH",
        "HOME",
        "USERPROFILE",
        "HOMEDRIVE",
        "HOMEPATH",
        "TEMP",
        "TMP",
        "TMPDIR",
    ];

    for &canonical in WELL_KNOWN {
        if name.eq_ignore_ascii_case(canonical) {
            return canonical.to_string();
        }
    }

    name.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(source: &[(&str, &str)]) -> BTreeMap<String, String> {
        collect_host_env_vars(
            source
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string())),
        )
        .collect()
    }

    #[test]
    fn path_lists_round_trip_between_native_and_shell_forms() {
        let native = r"C:\Program Files\Git\bin;D:\tools;\\server\share";
        let shell = shell_path_list(native);
        assert_eq!(shell, "/c/Program Files/Git/bin:/d/tools://server/share");
        assert_eq!(
            native_path_list("/c/Program Files/Git/bin:/d/tools"),
            r"C:\Program Files\Git\bin;D:\tools"
        );
        assert_eq!(native_path_list(r"C:\a;/d/b:C:/c"), r"C:\a;D:\b;C:/c");
        assert_eq!(shell_path_list("/c/a:/d/b"), "/c/a:/d/b");
    }

    #[test]
    fn normalize_env_name_canonicalizes_well_known() {
        assert_eq!(normalize_env_name("Path"), "PATH");
        assert_eq!(normalize_env_name("path"), "PATH");
        assert_eq!(normalize_env_name("PATH"), "PATH");
        assert_eq!(normalize_env_name("Home"), "HOME");
        assert_eq!(normalize_env_name("UserProfile"), "USERPROFILE");
        assert_eq!(normalize_env_name("Temp"), "TEMP");
        assert_eq!(normalize_env_name("Tmp"), "TMP");
        assert_eq!(normalize_env_name("TmpDir"), "TMPDIR");
    }

    #[test]
    fn normalize_env_name_leaves_unknown_alone() {
        assert_eq!(normalize_env_name("FOO"), "FOO");
        assert_eq!(normalize_env_name("myVar"), "myVar");
        // Does not uppercase unknown names.
        assert_eq!(normalize_env_name("AppData"), "AppData");
    }

    #[test]
    fn synthesizes_home_from_userprofile() {
        let vars = run(&[("UserProfile", r"C:\Users\reuben")]);
        assert_eq!(
            vars.get("HOME").map(String::as_str),
            Some(r"C:\Users\reuben")
        );
        assert_eq!(
            vars.get("USERPROFILE").map(String::as_str),
            Some(r"C:\Users\reuben")
        );
    }

    #[test]
    fn synthesizes_home_from_homedrive_homepath_when_no_userprofile() {
        let vars = run(&[("HomeDrive", "C:"), ("HomePath", r"\Users\reuben")]);
        assert_eq!(
            vars.get("HOME").map(String::as_str),
            Some(r"C:\Users\reuben")
        );
    }

    #[test]
    fn preserves_existing_home() {
        let vars = run(&[("HOME", "/already/set"), ("UserProfile", r"C:\Users\other")]);
        assert_eq!(vars.get("HOME").map(String::as_str), Some("/already/set"));
    }

    #[test]
    fn copies_temp_to_tmpdir() {
        let vars = run(&[("Temp", r"C:\Windows\Temp")]);
        assert_eq!(
            vars.get("TMPDIR").map(String::as_str),
            Some(r"C:\Windows\Temp")
        );
    }

    #[test]
    fn prefers_temp_over_tmp_for_tmpdir() {
        let vars = run(&[("TEMP", "one"), ("TMP", "two")]);
        assert_eq!(vars.get("TMPDIR").map(String::as_str), Some("one"));
    }

    #[test]
    fn falls_back_to_tmp_when_no_temp() {
        let vars = run(&[("TMP", "two")]);
        assert_eq!(vars.get("TMPDIR").map(String::as_str), Some("two"));
    }

    #[test]
    fn preserves_existing_tmpdir() {
        let vars = run(&[("TMPDIR", "original"), ("TEMP", "other")]);
        assert_eq!(vars.get("TMPDIR").map(String::as_str), Some("original"));
    }

    #[test]
    fn deterministic_iteration_order() {
        // BTreeMap iteration order is determined by the sorted key order,
        // so the outputs must be identical across invocations regardless of
        // input ordering.
        let a = run(&[("Path", "first"), ("ZETA", "zz"), ("Alpha", "aa")]);
        let b = run(&[("ZETA", "zz"), ("Alpha", "aa"), ("Path", "first")]);
        let keys_a: Vec<_> = a.keys().collect();
        let keys_b: Vec<_> = b.keys().collect();
        assert_eq!(keys_a, keys_b);
    }

    #[test]
    fn collision_last_write_wins() {
        // When two source names normalize to the same canonical key,
        // the later one should overwrite the earlier one (and it should not
        // panic).
        let vars = run(&[("Path", "first"), ("PATH", "second")]);
        assert_eq!(vars.get("PATH").map(String::as_str), Some("second"));
    }
}
