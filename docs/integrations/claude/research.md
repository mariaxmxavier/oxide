# Claude Code Bash tool on Windows: running Sill via CLAUDE_CODE_GIT_BASH_PATH

Phase 01 research. Read-only. Claude Code 2.1.336 (`claude --version`), install `%USERPROFILE%\.local\bin\claude.exe` (single 378 MB native binary, bundled JS is greppable with `grep -a`).

## 1. Official docs

Sources: https://code.claude.com/docs/en/setup (Set up on Windows), https://code.claude.com/docs/en/env-vars, https://code.claude.com/docs/en/settings, https://code.claude.com/docs/en/tools-reference (Bash tool behavior).

- `CLAUDE_CODE_GIT_BASH_PATH` (env-vars): "Windows only: path to the Git Bash executable (`bash.exe`). ... If the path doesn't exist or the file isn't named `bash.exe`, `sh.exe`, `bash`, or `sh`, Claude Code ignores the variable and auto-detects Git Bash as if it were unset, logging a warning visible with `--debug`. Before v2.1.219, Claude Code exited at startup when the path didn't exist."
- setup: with Git for Windows Claude Code uses Git Bash for the Bash tool; "If Claude Code can't find Git Bash, set the path in your settings.json" using `{"env":{"CLAUDE_CODE_GIT_BASH_PATH":"C:\\Program Files\\Git\\bin\\bash.exe"}}`. Without Git for Windows, shell commands go through the PowerShell tool. When Git is installed, PowerShell tool is also available (default on for claude.ai/Console accounts; `CLAUDE_CODE_USE_POWERSHELL_TOOL=1/0` toggles it).
- env block: values copied as written, no shell expansion (`~`, `$HOME` stay literal), use absolute paths. User scope file `~/.claude/settings.json`. `env` is an ordinary settings key (settings, "Settings precedence").
- tools-reference "Bash tool behavior": each command runs in a separate process; `cd` persists only from a foreground exit-0 command ending inside the project; env vars do not persist; "Claude Code starts a non-interactive shell, sources `~/.bashrc` for Bash, and applies the aliases, functions, and shell options it captures".
- `defaultShell` (`bash` | `powershell`): only routes input-box `!` commands; "Defaults to 'bash' on all platforms (no Windows auto-flip)" (schema description in the binary; tools-reference: requires PowerShell tool enabled). It does not select the Bash tool's binary.
- Sandboxing is not supported on native Windows (setup table).
- The docs do not document the exact argv, snapshot format, or cygpath. Those come from the binary (section 2).

## 2. Binary evidence (2.1.336, `claude.exe`)

Path resolution `function x()`:
```
if(env.CLAUDE_CODE_GIT_BASH_PATH){ i=basename(p).toLowerCase(); o=["bash.exe","sh.exe","bash","sh"].includes(i);
  if(o && h(p) && existsSync(p)) return p;
  warn(`CLAUDE_CODE_GIT_BASH_PATH "${p}" ${o?"not found, or not a fixed absolute path":"is not a bash/sh binary"}; falling back to auto-detection`) }
candidates: C:\Program Files\Git\bin\bash.exe, C:\Program Files (x86)\Git\bin\bash.exe, then <git on PATH>\..\..\bin\bash.exe
```
- Rules: basename must be bash.exe/sh.exe/bash/sh (case-insensitive); `h()` requires a fixed absolute path (relative and drive-relative rejected; exact semantics of `h` not recovered, assume `C:\...` or UNC); file must exist. No git check, no `...\bin\bash.exe` layout check, no execution/version probe. On failure it silently falls back to real Git Bash (so a bad path yields Git's bash, not an error: verify by evidence, section 4).
- Result is cached in global config `gitBashPath` for the session (`e.gitBashPath===void 0 && (e.gitBashPath=x())`).
- The directory of the bash is prepended to PATH (`g4n`: `PATH = dirname(bash) + ; + PATH`). So `bash.exe` sibling tools are found first.
- Missing shell: error text "set CLAUDE_CODE_GIT_BASH_PATH to your bash.exe, then quit Claude Code and start it again" (the lookup happens at startup; restart needed).
- Snapshot creation (once per session, file under `~/.claude/shell-snapshots/snapshot-bash-<...>.sh`): logs `Creating snapshot at: ...` and spawns the shell as
  `bash -c -l <snapshot-script>`  (`pxi("shell", bash, ["-c","-l",script])`).
  Windows paths passed to it go through a win-to-posix converter in JS (`C:\x` -> `/c/x`; `\\server` -> `//server`); no `cygpath` string exists in the binary (0 hits), so Sill needs no cygpath.
- Snapshot output is parsed and validated; failure throws `shell_setup`/"snapshot" and snapshot is skipped. Required: every line is `#...`, `unalias -a ...`, `shopt -u ...`, or a function/alias/export definition it recognises; an `export PATH=` line (single-quoted or plain) whose entries include `/usr/bin` or `/bin`; every PATH entry before it must match `^/([a-z]/|mingw64/|ucrt64/|clangarm64/|usr/|opt/)`; output must not contain `# Shadow find/grep`. Hence Sill's `-c -l` run should emit POSIX-style PATH (`/c/...`, `/usr/bin`) in `export PATH=`.
- Per-command invocation: not a plain `-c cmd`. The command is built as `<prefix parts> && eval '<quoted command>' && pwd -P >| <cwdfile>` and run through the snapshot-sourcing shell (source snapshot, then `eval`). `CLAUDE_CODE_SHELL_PREFIX` wraps it. So Sill must support: `-c`, `-l`, `source`/`.`, `eval` with quoted strings, `&&`, `pwd -P`, `>|` (noclobber override) to a temp file given as a posix path, `$(...)`, stdin redirection, `export`, `declare -f`/`alias`/`shopt` (snapshot content; unknown lines make the snapshot invalid and Claude falls back, per above). `BASH_ENV`, `SHELLOPTS`, `PS4`, `BASHOPTS` are scrubbed/managed by Claude.
- Startup-files head start: `CLAUDE_CODE_DISABLE_SHELL_HEAD_START=1` disables early shell startup (v2.1.327+).
- `CLAUDE_CODE_GIT_BASH_PATH` is on a list of variables treated as paths (`sp=new Set(["CLAUDE_CODE_GIT_BASH_PATH"])`); not on the ignored-in-env list found (ignored list shown in docs applies to telemetry and a few others).

## 3. Repo harness image

- `<oxide-repo>/ai/harnesses/claude/harness.toml`: `dotfiles claude apply` makes `~/.claude/settings.json` a copy (`mode = "copy"`) of `ai/harnesses/claude/settings.json`; "Nothing outside this file is allowed to change Claude's behavior from the user directory." `clean` moves foreign top-level items to `~/.claude-backups/`. harness.toml currently contains unresolved merge markers (`<<<<<<< HEAD` near the ruflo-mcp entry): fix before apply.
- `ai/harnesses/claude/settings.json` has no `env` block (also no `defaultShell`/`shell` keys). `settings.json.md` only says user settings; `hooks` and `permissions` are rendered from shared intent (rendered from `ai/shared`; edit the source, not the generated JSON, if the repo's generator owns those keys).
- `~/.claude/settings.json` (read-only, keys only): $schema, skillListingBudgetFraction, attribution, permissions, model, hooks, enableWorkflows, statusLine, subagentStatusLine, enabledPlugins, outputStyle, viewMode, modelSettings, pluginConfigs, plansDirectory, tui, timeFormat, showThinkingSummaries, skipWorkflowUsageWarning, theme, verbose, preferredNotifChannel, autoCompactEnabled, switchModelsOnFlag, remoteControlAtStartup, inputNeededNotifEnabled, agentPushNotifEnabled. No `env` key. User-level env var `CLAUDE_CODE_GIT_BASH_PATH` is unset; this Git Bash session has none either.
- Because `apply` resets the copy, an `env` entry added by hand to `~/.claude/settings.json` would be reverted. It must be added to `ai/harnesses/claude/settings.json` (source of truth) as `"env": {"CLAUDE_CODE_GIT_BASH_PATH": "<abs path to sill bash.exe>"}`, with a doc note in `settings.json.md`.

## 4. Recommended place to set it

Settings `env` in the harness-managed user settings (JSON needs `\\` escaping, or forward slashes `C:/...` if `h()` accepts them: test). Reasons: applies regardless of how `claude` was launched (docs), is versioned in the repo, and survives `apply`. The lookup is lazy (first shell use, cached) and the env block is applied during startup before it; if a quirk shows the lookup runs first, fall back to a user env var (`[Environment]::SetEnvironmentVariable('CLAUDE_CODE_GIT_BASH_PATH', path, 'User')`) and restart. Per-session test without touching any config: `$env:CLAUDE_CODE_GIT_BASH_PATH='C:\...\bash.exe'; claude --debug`. Restart Claude Code after any change. Do not use project `.claude/settings.json` (env values there wait for workspace trust).
Cache caveat: stored `gitBashPath` in global config is per-process (`hX()` object), not persisted evidence; confirm in `--debug` log.

## 5. Process evidence that Sill ran

1. Prefer a negative control: set the variable to a bad path, observe warning `not found, or not a fixed absolute path; falling back to auto-detection` in `claude --debug` (this proves the validation path; absence of the warning with the Sill path proves acceptance).
2. In the Bash tool run `echo "$BASH ${BASH_VERSION:-none} $0"; ps`-less checks that need Sill to expose identity: ask Sill to set `BASH` to its own exe path and a distinct `BASH_VERSION`/`SILL_VERSION`. Real Git bash prints `/usr/bin/bash` and `5.2.x`.
3. Process tree: from the Bash tool run `powershell.exe -NoProfile -Command "Get-CimInstance Win32_Process -Filter \"ProcessId=$PPID\" | Select ProcessId,Name,ExecutablePath,CommandLine"` (or `wmic process where processid=$PPID get executablepath,commandline`). Note `$PPID` is Sill's pid when the shell is Sill; `ExecutablePath` must be the Sill path and `CommandLine` should show `-c -l` for the snapshot and the eval wrapper per command. From outside: `Get-CimInstance Win32_Process | ? ParentProcessId -eq (claude pid)` while a command runs.
4. Sill trace: set `SILL_TRACE=<file>.jsonl` (need Sill's exact variable and schema; no `SILL_TRACE` string exists in this repo or in claude.exe) via settings `env`; Claude's shell inherits the process env, so the JSONL should show argv (`-c -l`, snapshot script, eval wrapper). This is the strongest evidence; required Sill feature.
5. Snapshot file: `~/.claude/shell-snapshots/snapshot-bash-*.sh` existing proves the `-c -l` run succeeded and validated; its content shows the PATH Sill emitted.

## 6. Required Sill behaviors (derived)

- File name `bash.exe`, fixed absolute path, runnable without Git for Windows on PATH.
- `-c` and `-l` accepted together; login mode must not require /etc/profile or fail without MSYS.
- Snapshot script support: `unalias -a`, `shopt`, `declare -f`/`alias`, `export PATH=` in POSIX form containing `/usr/bin` or `/bin` with only `/c/`, `/mingw64/`, `/usr/`, `/opt/` style entries ahead of it; no `# Shadow find/grep`.
- `eval`, `source`, `&&`, `pwd -P`, `>|` onto posix-path temp file (`/c/Users/...`, `/tmp` mapping), stdin from `/dev/null`, `$PPID`, `$BASH`.
- Posix <-> Windows path mapping for `/c/...` in redirects and cwd; exit code and stderr propagation; Ctrl-C/timeouts.
- Stable identity variables and optional JSONL trace.
