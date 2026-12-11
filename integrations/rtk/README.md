# oxide-rtk

Installs [rtk (Rust Token Killer)](https://github.com/rtk-ai/rtk) for Oxide on
native Windows. rtk is a CLI proxy that compresses command output before the
agent reads it. The pinned release lives in `dependencies/rtk/dependency.toml`.
`oxide install` runs it as step 15 (and `oxide uninstall` removes it), so you normally do not
run `oxide-rtk` by hand.

## Commands

```
oxide-rtk install [--dry-run] [--home <dir>] [--local-app-data <dir>]
oxide-rtk status [--home <dir>] [--local-app-data <dir>]
oxide-rtk --help
```

- `install` runs each step and prints `[n/N] <step> ... ok|skipped (already done)|planned|FAILED: <reason>`.
  It stops at the first failed step. `--dry-run` prints the plan and writes nothing.
- `status` is read-only. It checks that `rtk.exe` exists and reports the pinned version.
- `--home` and `--local-app-data` default to `USERPROFILE` and `LOCALAPPDATA`.

Exit codes: `0` ok, `1` a step failed, `2` usage error.

## Where files go

- `~\.oxide\bin\rtk.exe`: the installed binary.
- `%LOCALAPPDATA%\Oxide\rtk\<version>\`: the downloaded zip and its extraction.

The zip is downloaded with `curl.exe` over HTTPS, checked against the pinned
SHA-256 with `certutil.exe`, and extracted with `tar.exe`.

## What `init` writes

Unless `--home` or `--local-app-data` is given, `install` runs:

- `rtk init -g --auto-patch`: adds the Claude Code PreToolUse hook (`rtk hook claude`).
- `rtk init -g --codex`: adds the Codex hook.

Passing `--home` or `--local-app-data` skips both, so `~\.claude` and `~\.codex`
are not touched.

## Savings

Run `rtk gain` to see how much output rtk has saved.

## Removing the hooks

```
rtk init -g --uninstall
rtk init -g --codex --uninstall
```
