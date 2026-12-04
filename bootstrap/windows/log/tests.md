# Bootstrap tests (Phase 01, spec section 6 "bootstrap")

> Note (2026-12-04): the bash scripts under `scripts/verification/` were removed by user decision and the `scripts/` folder deleted. The script checks logged below (the `bash -n` loop, `run-all.sh`) are historical evidence and are not re-runnable. `oxide-shell verify` runs the same checks in Rust. History is not rewritten.

Date: 2026-12-04. Host: Windows 11 Pro 10.0.26300, PowerShell 7, long paths enabled.
Placeholders: `<tmp>` = per-job temporary folder (outside the repository), `<sill>` = local
Sill fork checkout (`oxide/main`), `<bash>` = `<sill>/target/release/bash.exe`
(`sill 0.6.4 (brush 0.4.0, git:1a55a15-modified)`). Output is trimmed verbatim.
Each run snapshotted the user values of `SILL_TRACE` and `CLAUDE_CODE_GIT_BASH_PATH`
before and after; none ran against the real `~/.claude`, `~/.codex` or `%LOCALAPPDATA%`.

| # | check | result |
|---|---|---|
| 1 | `Install-Oxide.ps1 -WhatIf` (temp `-Root`/`-LogDir`) | pass |
| 2 | `Install-Oxide.ps1 -Uninstall -WhatIf` | pass |
| 3 | `Set-OxideAgentConfiguration.ps1 -WhatIf` and `-Uninstall -WhatIf` | pass (oxide-shell not built: planned calls only) |
| 4 | PSScriptAnalyzer 1.25.0, all rules, both scripts | pass (0 findings after fix) |
| 5 | PowerShell parser, both scripts | pass (0 parse errors) |
| 6 | `bash -n` under Sill, 15 `.sh` files, each <~100 lines | pass (max 33 lines) |
| 7 | SHA-256 mismatch: stale zip present | pass (deleted, re-download attempted) |
| 8 | SHA-256 mismatch: corrupted download | pass (throws, `.part` deleted, `failed` record) |
| 9 | `dependency.toml` parse (installer parser and Python `tomllib`) | pass |
| 10 | End-to-end install into temp root with the real upstream zip, rerun, uninstall | pass |
| 11 | `run-all.sh <bash>` functional contract | 11/12 pass; `snapshot-shape` fail (reported, Sill-owned) |
| 12 | Review fix F1: fork `bash.exe` required (no silent upstream install) | pass |
| 13 | Review fix F2: `oxide-shell configure claude --dry-run` gates the environment | pass with a stub; not run against a real `oxide-shell.exe` (not built) |
| 14 | Review fix F3: `Set-OxideAgentConfiguration.ps1 -Uninstall` changes no env and no file | pass |
| 15 | Rerun after review fixes: WhatIf (1-3), analyzer and parser (4-5), end-to-end real zip (10) | pass |

Sections 1-11 were recorded before the review fixes. Section 15 holds the reruns of the
affected checks after the fixes. Checks 6-9 and 11 are not affected (no change to the shell
scripts, the dependency files or the download/hash code) and were not rerun.

## 1-2. Installer WhatIf

```
PS> Install-Oxide.ps1 -WhatIf -Root <tmp>/bootstrap -LogDir <tmp>/bootstrap/logs -ForkBash <bash> -SkipBuild
What if: Performing the operation "Download sill-windows-x64.zip" on target "https://github.com/lemonadesaltbagel/sill/releases/download/v0.6.4/sill-windows-x64.zip".
What if: Performing the operation "Extract" on target "<tmp>\bootstrap\local\Oxide\sill\0.6.4\sill-windows-x64.zip".
What if: Performing the operation "Overlay fork bash.exe from <bash>" on target "...\sill\bash.exe".
What if: Performing the operation "Overlay fork bash.exe from <bash>" on target "...\sill\sh.exe".
What if: Performing the operation "Create log layout" on target "<tmp>/bootstrap/logs".
What if: Performing the operation "Write backup manifest" on target "<tmp>\bootstrap\local\Oxide\backups\20261204T085909211Z".
What if: Performing the operation "Set" on target "user environment variable SILL_TRACE".
What if: Performing the operation "Set" on target "user environment variable CLAUDE_CODE_GIT_BASH_PATH".
Status  Version ShellPath                                         Steps
planned 0.6.4   <tmp>\bootstrap\local\Oxide\sill\0.6.4\sill\bash.exe {long-paths-checked, log-layout}

PS> Install-Oxide.ps1 -Uninstall -WhatIf -Root <tmp>/bootstrap -LogDir <tmp>/bootstrap/logs
Status  Version ShellPath Steps
planned 0.6.4             {uninstall}

env unchanged: True
files under temp root: 0
```

Final rerun after all edits, with `-SillSource <sill>` instead of `-ForkBash`:

```
What if: Performing the operation "cargo build --release --locked" on target "<sill>".
WARNING: Fork commit not pinned (TBD); a real install would fail here.
WARNING: No Sill bash.exe available: pass -ForkBash or -SillSource.
Status planned ... Steps {long-paths-checked, log-layout}
env unchanged: True; files created: 0
```

The second warning is expected under -WhatIf: the build is not run, so no fork binary exists to overlay.

## 3. Set-OxideAgentConfiguration WhatIf

```
PS> Set-OxideAgentConfiguration.ps1 -WhatIf -HomeDir <tmp>/bootstrap/home -CodexHome <tmp>/bootstrap/codex -InstallRoot <tmp>/bootstrap/local -LogDir <tmp>/bootstrap/logs
WARNING: oxide-shell not found at ...\integrations\shell\target\release\oxide-shell.exe. Build integrations/shell first. (WhatIf: would run: oxide-shell configure claude --shell ...\sill\bash.exe)
WARNING: oxide-shell not found ... (WhatIf: would run: oxide-shell configure codex --shell ...\sill\bash.exe --codex-home <tmp>/bootstrap/codex)
WARNING: WhatIf: would run oxide-shell verify --shell ...\sill\bash.exe
Agent ShellPath ... Results {} Status planned
PS> ... -Uninstall -WhatIf ...  ->  Status planned
env unchanged: True; files under temp root: 0
```

Not run: the configure/verify calls against a built `oxide-shell.exe`, because the binary is not
built (crate-infra owns it). Recheck once `integrations/shell` is built.

## 4-5. PSScriptAnalyzer and parser

PSScriptAnalyzer was not installed. It was saved to `<tmp>/psmodules` with
`Save-Module -Name PSScriptAnalyzer -Path <tmp>/psmodules -Repository PSGallery` and imported from
there, so the user module path was not changed.

Before the fix (9 warnings):

```
PSUseShouldProcessForStateChangingFunctions Set-OxideAgentConfiguration.ps1 277 'Remove-OwnedEnvironment' ...
PSShouldProcess  Set-OxideAgentConfiguration.ps1 217 'Invoke-OxideShell' calls ShouldProcess ... does not have the ShouldProcess attribute.
PSShouldProcess  Set-OxideAgentConfiguration.ps1 270 'Restore-CodexConfigBackup' ...
PSShouldProcess  Set-OxideAgentConfiguration.ps1 315 'Remove-OwnedEnvironment' ...
PSUseShouldProcessForStateChangingFunctions Install-Oxide.ps1 271 'Set-UserEnvironmentRecorded' ...
PSUseShouldProcessForStateChangingFunctions Install-Oxide.ps1 306 'New-LogLayout' ...
PSShouldProcess  Install-Oxide.ps1 300 'Set-UserEnvironmentRecorded' ...
PSShouldProcess  Install-Oxide.ps1 332 'New-LogLayout' ...
PSShouldProcess  Install-Oxide.ps1 382 'Invoke-SillUninstall' ...
```

After the fix (`[CmdletBinding(SupportsShouldProcess = $true)]` on those six functions):

```
PS> Invoke-ScriptAnalyzer -Path bootstrap/windows -Recurse
analyzer 1.25.0 findings (all severities): 0
Set-OxideAgentConfiguration.ps1: parse errors=0
Install-Oxide.ps1: parse errors=0
```

## 6. bash -n under Sill

```
$ <bash> -n scripts/verification/<dir>/<file>.sh   (loop over all 15)
bash -n OK  29 lines  scripts/verification/agents/claude-snapshot.sh
bash -n OK  29 lines  scripts/verification/agents/codex-argv.sh
bash -n OK  33 lines  scripts/verification/agents/trace-roundtrip.sh
bash -n OK  23 lines  scripts/verification/shell/c-echo.sh
bash -n OK  24 lines  scripts/verification/shell/crlf.sh
bash -n OK  32 lines  scripts/verification/shell/cwd.sh
bash -n OK  23 lines  scripts/verification/shell/env-passthrough.sh
bash -n OK  23 lines  scripts/verification/shell/exit-status.sh
bash -n OK  23 lines  scripts/verification/shell/login-echo.sh
bash -n OK  23 lines  scripts/verification/shell/pipes.sh
bash -n OK  29 lines  scripts/verification/shell/redirection.sh
bash -n OK  30 lines  scripts/verification/shell/run-all.sh
bash -n OK  29 lines  scripts/verification/shell/snapshot-shape.sh
bash -n OK  31 lines  scripts/verification/shell/trace.sh
bash -n OK  24 lines  scripts/verification/shell/utf8.sh
fail=0
```

Negative control (Sill `-n` does reject bad syntax):

```
$ printf 'if then\nfi (\n' > <tmp>/bad.sh; <bash> -n <tmp>/bad.sh
<tmp>/bad.sh: line 1: syntax error at line 1 col 8
bad.sh exit=2
```

The <~100 line limit applies to the shell scripts (spec section 4). The PowerShell scripts are
longer (Install-Oxide.ps1 about 560 lines, Set-OxideAgentConfiguration.ps1 about 380), mostly
comment-based help; the spec sets no line limit for them.

## 7-8. SHA-256 mismatch with a corrupted zip

Setup: a 32-byte file starting with `PK\x03\x04` written to `<tmp>/bootstrap-sha/src/sill-windows-x64.zip`
and also copied into `<tmp>/bootstrap-sha/local/Oxide/sill/0.6.4/` as a stale zip.

The first attempt used a `file://` URL. The stale-zip branch ran, then the download failed because
PowerShell 7 `Invoke-WebRequest` does not support `file`:

```
PS> Install-Oxide.ps1 -Root <tmp>/bootstrap-sha -LogDir <tmp>/bootstrap-sha/logs -ReleaseUrl file:///.../sill-windows-x64.zip -SkipEnvironment -SkipBuild -Confirm:$false
WARNING: Existing zip does not match the pin; re-downloading.
RESULT: threw: The 'file' scheme is not supported.
zip present: False
part present: False
```

The second attempt served the same file from `python -I -m http.server 18765 --bind 127.0.0.1`:

```
PS> Install-Oxide.ps1 -Root <tmp>/bootstrap-sha -LogDir <tmp>/bootstrap-sha/logs -ReleaseUrl http://127.0.0.1:18765/sill-windows-x64.zip -SkipEnvironment -SkipBuild -Confirm:$false
RESULT: threw: SHA-256 mismatch for sill-windows-x64.zip: expected 450bae8dd6ce4eb12cc9beea0a4cdd830d6457775b047cd0281a497e3448be19, got a3b065bf4036f3fcc3b441c7dcf610e162acc66ab4e5ab214113f2bae0c7ce48. Partial file deleted.
zip present: False
part present: False
bash present: False
{"ts":"2026-12-04T08:59:29.507Z","component":"installation","command":"download","outcome":"failed","detail":"sha256 mismatch"}
```

## 9. dependency.toml parse

```
PS> Read-DependencyFile (extracted from the Install-Oxide.ps1 AST) on both manifests
sill sections: ,build,fork,license,mirror,release,upstream
sill fork: https://github.com/mariaxmxavier/sill remote=origin commit=TBD-pinned-by-orchestrator
codex sections: ,codex,fork,license,upstream
codex fork: https://github.com/mariaxmxavier/codex remote=origin commit=TBD-pinned-by-orchestrator
sill mirror refspec: +refs/heads/*:refs/forks/<owner>/*

$ python -I -c "import tomllib; ..."
sill ['build', 'fork', 'license', 'mirror', 'name', 'release', 'upstream'] TBD-pinned-by-orchestrator refs/forks
codex ['codex', 'fork', 'license', 'name', 'upstream'] TBD-pinned-by-orchestrator None
```

## 10. End-to-end install into a temporary root (real upstream zip)

```
PS> Install-Oxide.ps1 -Root <tmp>/bootstrap-real -LogDir <tmp>/bootstrap-real/logs -ForkBash <bash> -SkipBuild -SkipEnvironment -Confirm:$false
run1: installed steps=long-paths-checked,download,extract,overlay:bash.exe,overlay:sh.exe,version-verified,log-layout
run2: installed steps=long-paths-checked,download-skipped,extract-skipped,overlay-skipped:bash.exe,overlay-skipped:sh.exe,version-verified,log-layout
bash==fork: True  sh==fork: True
orig kept: True,True
sill 0.6.4 (brush 0.4.0, git:1a55a15-modified)
log files: agents\claude\errors.jsonl agents\claude\tool-calls.jsonl agents\codex\errors.jsonl agents\codex\tool-calls.jsonl oxide\configuration.jsonl oxide\installation.jsonl oxide\runtime.jsonl shell\sill\errors.jsonl shell\sill\execution.jsonl shell\sill\invocations.jsonl shell\sill\processes.jsonl
{"ts":"2026-12-04T09:01:39.220Z","component":"installation","command":"download","outcome":"ok","detail":"sha256 verified"}
{"ts":"2026-12-04T09:01:40.075Z","component":"installation","command":"extract","outcome":"ok","detail":"<tmp>\\bootstrap-real\\local\\Oxide\\sill\\0.6.4"}
{"ts":"2026-12-04T09:01:40.866Z","component":"installation","command":"overlay","outcome":"ok","detail":"bash.exe"}
{"ts":"2026-12-04T09:01:41.090Z","component":"installation","command":"overlay","outcome":"ok","detail":"sh.exe"}
{"ts":"...","command":"env:SILL_TRACE","outcome":"skipped","detail":"-SkipEnvironment"}
{"ts":"...","command":"env:CLAUDE_CODE_GIT_BASH_PATH","outcome":"skipped","detail":"-SkipEnvironment"}
{"ts":"2026-12-04T09:01:42.490Z","component":"installation","command":"download","outcome":"skipped","detail":"zip present and verified"}
PS> Install-Oxide.ps1 -Uninstall -Root <tmp>/bootstrap-real -LogDir <tmp>/bootstrap-real/logs -Confirm:$false
uninstall: uninstalled; versionDir exists: False; logs kept: True
env unchanged: True
```

Not run: setting the user environment variables for real (step 7), and building the fork from
`-SillSource` for real (step 4). The fork commit is still `TBD`, and the orchestrator handles activation.

## 11. Functional contract run (beyond the acceptance check)

```
$ <bash> scripts/verification/shell/run-all.sh <bash>
c-echo: pass
crlf: pass
cwd: pass
env-passthrough: pass
exit-status: pass
login-echo: pass
pipes: pass
redirection: pass
snapshot-shape: PATH lacks /usr/bin and /bin: <sill-checkout>/target/release:/c/Users/<user>/bin:<git-root>/mingw64/bin:<git-root>/usr/bin:... (trimmed)
FAIL: snapshot-shape.sh
trace: pass
utf8: pass
1 check(s) failed
run-all exit=1
```

The run was launched from a Git Bash parent, so the inherited PATH contains Git entries. The
`snapshot-shape` failure is the trigger for the contingent Sill `posix_path.rs` task (spec 1.5).
The Sill component owns it, and it is reported to the orchestrator. `trace: pass` confirms the fork
writes both start and exit records.


## 12-14. Review fixes (F1 fork required, F2 oxide-shell validation, F3 configuration uninstall)

Harness: `<t>/run-tests.ps1` (outside the repository; `<t>` = `<tmp>/review-fix`), run as
`pwsh -NoProfile -NonInteractive -File <t>/run-tests.ps1 -Repo <repo> -ForkBash <bash>`.
Each case uses its own temp `-Root`/`-LogDir`. The synthetic upstream zip contains `sill/bash.exe`
and `sill/sh.exe` = the fork binary plus 16 trailing bytes. It reports the same `sill 0.6.4`
version line with a different hash, like the real upstream binary. A copy of `dependency.toml`
pins its SHA-256 (`-DependencyFile`), and the zip is pre-placed, so the run uses `download-skipped`.
The `oxide-shell` double is `<t>/stub/oxide-shell.cmd` (STUB_MODE `ok`, `wrong` or `fail`). It logs
its argv and prints `{"env":{"CLAUDE_CODE_GIT_BASH_PATH":...}}`. User env values were
compared before and after the whole run.

F1. Before the fix, the reviewer reproduced `Status=installed` with steps
`long-paths-checked,download-skipped,extract,version-verified` and no overlay. After the fix:

```
synthetic zip sha256=84a85271782d661cb960f278ed6bccd9abf11c104b686ea012397d06df8b16c9 upstream-standin: sill 0.6.4 (brush 0.4.0, git:d356768)
--- F1a: no -ForkBash/-SillSource (reviewer repro) ---
install -> THREW: The Oxide fork bash.exe is required: pass -ForkBash <bash.exe>, or -SillSource <checkout> without -SkipBuild. No verified overlay exists in <t>\f1a\local\Oxide\sill\0.6.4.
bash.exe extracted: False
{"ts":"2026-12-04T09:11:28.093Z","component":"installation","command":"overlay","outcome":"failed","detail":"fork bash.exe not given and not overlaid"}
--- F1b: -SillSource with -SkipBuild, nothing overlaid ---
install -> THREW: The Oxide fork bash.exe is required: pass -ForkBash <bash.exe>, or -SillSource <checkout> without -SkipBuild. No verified overlay exists in <t>\f1b\local\Oxide\sill\0.6.4.
--- F1c: -ForkBash, then rerun without it, then tamper ---
run1 -ForkBash -> Status=installed Steps=long-paths-checked,download-skipped,extract,overlay:bash.exe,overlay:sh.exe,version-verified,log-layout,claude-validation:not-run
marker: 2b0e0252795b043b963c0fd9bd5299b6f5b0d1897ac495d5c20929c41dc90ce6
fork sha: 2b0e0252795b043b963c0fd9bd5299b6f5b0d1897ac495d5c20929c41dc90ce6  orig kept: True,True
run2 no fork -> Status=installed Steps=long-paths-checked,download-skipped,extract-skipped,overlay-verified,version-verified,log-layout,claude-validation:not-run
run3 bash.exe reverted to upstream -> THREW: The Oxide fork bash.exe is required: pass -ForkBash <bash.exe>, or -SillSource <checkout> without -SkipBuild. No verified overlay exists in <t>\f1c\local\Oxide\sill\0.6.4.
run4 -ForkBash repairs -> Status=installed Steps=long-paths-checked,download-skipped,extract-skipped,overlay:bash.exe,overlay-skipped:sh.exe,version-verified,log-layout,claude-validation:not-run
```

F2. The environment is set only after a validated `oxide-shell configure claude --dry-run`.
Every case below runs without `-SkipEnvironment`, so a missing validation would have reached the
real user env. No case wrote the backup manifest, and the env was unchanged:

```
--- F2: oxide-shell validation gates the environment ---
missing oxide-shell, env not skipped -> THREW: oxide-shell not found at <t>\no-such\oxide-shell.exe. Build the workspace (cargo build --release --locked) first. The environment is not set without this validation.
manifest written: False
stub: not sill
stub exit 1, env not skipped -> THREW: oxide-shell configure claude rejected <t>\f2\local\Oxide\sill\0.6.4\sill\bash.exe (exit 1). The environment was not changed.
stub wrong value, env not skipped -> THREW: oxide-shell configure claude returned 'C:\Git\bin\bash.exe', expected '<t>\f2\local\Oxide\sill\0.6.4\sill\bash.exe'. The environment was not changed.
manifest written: False
stub ok, -SkipEnvironment -> Status=installed Steps=long-paths-checked,download-skipped,extract-skipped,overlay-skipped:bash.exe,overlay-skipped:sh.exe,version-verified,log-layout,claude-validation:validated
stub calls:
  configure claude --shell <t>\f2\local\Oxide\sill\0.6.4\sill\bash.exe --dry-run --log-dir <t>\f2\logs
  configure claude --shell <t>\f2\local\Oxide\sill\0.6.4\sill\bash.exe --dry-run --log-dir <t>\f2\logs
  configure claude --shell <t>\f2\local\Oxide\sill\0.6.4\sill\bash.exe --dry-run --log-dir <t>\f2\logs
{"ts":"2026-12-04T09:12:09.638Z","component":"installation","command":"validate-claude","outcome":"failed","detail":"oxide-shell not built"}
{"ts":"2026-12-04T09:12:13.068Z","component":"installation","command":"validate-claude","outcome":"failed","detail":"oxide-shell exit 1"}
{"ts":"2026-12-04T09:12:17.368Z","component":"installation","command":"validate-claude","outcome":"failed","detail":"env value mismatch"}
{"ts":"2026-12-04T09:12:20.822Z","component":"installation","command":"validate-claude","outcome":"ok","detail":"<t>\\f2\\local\\Oxide\\sill\\0.6.4\\sill\\bash.exe"}
```

F3. `Set-OxideAgentConfiguration.ps1 -Uninstall` with a temporary `-CodexHome`. Its `config.toml`
references the Oxide shell and has an `oxide-bak` backup:

```
--- F3: Set-OxideAgentConfiguration -Uninstall changes nothing ---
WARNING: Codex config still uses the Oxide shell. manual: review and copy config.toml.oxide-bak-20261204T000000000Z over config.toml, or delete [windows] shell_path
Status=manual-step-required Referenced=True Backup=config.toml.oxide-bak-20261204T000000000Z
codex files unchanged: True (2 files)
{"ts":"2026-12-04T09:12:21.363Z","component":"configuration","command":"restore-codex","outcome":"skipped","detail":"manual step required: no oxide-shell removal command"}
cfg -WhatIf Status=planned; logs2 exists: False
cfg -Uninstall -WhatIf Status=manual-step-required; logs2 exists: False
no SetEnvironmentVariable in config script: True
env unchanged: True
```

Not run: F2 against a real `oxide-shell.exe`. The crate-infra entrypoint
(`integrations/shell/src/entrypoints/cli.rs`) does not exist yet, and `target/release/oxide-shell.exe`
is not built. The stub only proves the installer's gating logic. It does not prove that the CLI
accepts `--dry-run --log-dir` on `configure claude`.

## 15. Reruns after the review fixes

WhatIf (checks 1-3), the same harness:

```
PS> Install-Oxide.ps1 -WhatIf -Root <t>/whatif -LogDir <t>/whatif/logs -ForkBash <bash> -SkipBuild -OxideShell <missing>
PS> Install-Oxide.ps1 -WhatIf -Root <t>/whatif -LogDir <t>/whatif/logs -OxideShell <missing>
PS> Install-Oxide.ps1 -Uninstall -WhatIf -Root <t>/whatif -LogDir <t>/whatif/logs
--- WhatIf: install and uninstall ---
What if: Performing the operation "Download sill-windows-x64.zip" on target "https://github.com/lemonadesaltbagel/sill/releases/download/v0.6.4/sill-windows-x64.zip".
What if: Performing the operation "Extract" on target "<t>\whatif\local\Oxide\sill\0.6.4\sill-windows-x64.zip".
What if: Performing the operation "Overlay fork bash.exe from <bash>" on target "<t>\whatif\local\Oxide\sill\0.6.4\sill\bash.exe".
What if: Performing the operation "Overlay fork bash.exe from <bash>" on target "<t>\whatif\local\Oxide\sill\0.6.4\sill\sh.exe".
What if: Performing the operation "Record overlay SHA-256" on target "<t>\whatif\local\Oxide\sill\0.6.4\oxide-overlay.json".
What if: Performing the operation "Create log layout" on target "<t>\whatif\logs".
WARNING: oxide-shell not found at <t>\no-such\oxide-shell.exe. Build the workspace (cargo build --release --locked) first. Claude shell validation not run.
What if: Performing the operation "Write backup manifest" on target "<t>\whatif\local\Oxide\backups\20261204T091221065Z".
What if: Performing the operation "Set" on target "user environment variable SILL_TRACE".
What if: Performing the operation "Set" on target "user environment variable CLAUDE_CODE_GIT_BASH_PATH".
install -WhatIf -> Status=planned Steps=long-paths-checked,log-layout,claude-validation:not-run
WARNING: The Oxide fork bash.exe is required: pass -ForkBash <bash.exe>, or -SillSource <checkout> without -SkipBuild. No verified overlay exists in <t>\whatif\local\Oxide\sill\0.6.4.
What if: Performing the operation "Download sill-windows-x64.zip" on target "https://github.com/lemonadesaltbagel/sill/releases/download/v0.6.4/sill-windows-x64.zip".
What if: Performing the operation "Extract" on target "<t>\whatif\local\Oxide\sill\0.6.4\sill-windows-x64.zip".
What if: Performing the operation "Create log layout" on target "<t>\whatif\logs".
WARNING: oxide-shell not found at <t>\no-such\oxide-shell.exe. Build the workspace (cargo build --release --locked) first. Claude shell validation not run.
What if: Performing the operation "Write backup manifest" on target "<t>\whatif\local\Oxide\backups\20261204T091221095Z".
What if: Performing the operation "Set" on target "user environment variable SILL_TRACE".
What if: Performing the operation "Set" on target "user environment variable CLAUDE_CODE_GIT_BASH_PATH".
install -WhatIf no fork -> Status=planned Steps=long-paths-checked,log-layout,claude-validation:not-run
uninstall -WhatIf -> Status=planned Steps=uninstall
files under whatif root: 0
```

The `Set-OxideAgentConfiguration.ps1 -WhatIf` and `-Uninstall -WhatIf` results are in the F3 block
above (`logs2 exists: False`).

Analyzer and parser (checks 4-5). PSScriptAnalyzer was imported from `<tmp>/psmodules`:

```
analyzer 1.25.0
findings (all severities): 0
Install-Oxide.ps1: parse errors=0 lines=715
Set-OxideAgentConfiguration.ps1: parse errors=0 lines=343
```

End-to-end with the real upstream zip (check 10), from `<t>/e2e.ps1`. Run 1 uses `-ForkBash`.
Run 2 has no fork source and passes only through the recorded overlay hash:

```
PS> Install-Oxide.ps1 -Root <t>/real -LogDir <t>/real/logs -ForkBash <bash> -SkipBuild -SkipEnvironment -OxideShell <missing> -Confirm:$false
PS> Install-Oxide.ps1 -Root <t>/real -LogDir <t>/real/logs -SkipEnvironment -OxideShell <missing> -Confirm:$false
PS> Install-Oxide.ps1 -Uninstall -Root <t>/real -LogDir <t>/real/logs -SkipEnvironment -Confirm:$false
run1: installed steps=long-paths-checked,download,extract,overlay:bash.exe,overlay:sh.exe,version-verified,log-layout,claude-validation:not-run
run2 (no -ForkBash): installed steps=long-paths-checked,download-skipped,extract-skipped,overlay-verified,version-verified,log-layout,claude-validation:not-run
zip sha256: 450bae8dd6ce4eb12cc9beea0a4cdd830d6457775b047cd0281a497e3448be19
upstream .orig differs from overlay: True
overlaid bash: sill 0.6.4 (brush 0.4.0, git:d356768)
uninstall: uninstalled; versionDir exists: False; logs kept: True
env unchanged: True
```

`claude-validation:not-run` is expected here: `-SkipEnvironment` allows a missing `oxide-shell`, and
the installer records the gap as a step and as a `validate-claude skipped` log record. It does not
pass silently. The fork binary now reports `git:d356768` (the Sill worker rebuilt it after sections
1-11).
