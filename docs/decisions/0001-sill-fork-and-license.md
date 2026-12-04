# 0001: Fork Sill and record its license risk

Status: accepted (user decision), 2026-12-04

## Context
Oxide needs one native Windows Bash for Claude Code and Codex. Sill (`lemonadesaltbagel/sill`, v0.6.4) fits, but has no license for its own code: no LICENSE/NOTICE, no `license` field in Cargo manifests, no README statement, GitHub `licenseInfo` null. Vendored brush is MIT; findutils/uucore are MIT-style; the bundled GNU/busybox tools are GPL (fetched or built from their upstreams). See `docs/integrations/sill/research.md` section 2. The fork needs a trace extension (start/exit records).

## Decision
1. Fork to `mariaxmxavier/sill`, branch `oxide/main` from tag `v0.6.4` (`1a55a15d`), keep `upstream` remote. Changes are small, isolated in new module files.
2. Use the official upstream release zip `sill-windows-x64.zip` v0.6.4 (sha256 `450bae8dd6ce4eb12cc9beea0a4cdd830d6457775b047cd0281a497e3448be19`) as a pinned runtime requirement; the fork-built `bash.exe` replaces the zip's `bash.exe`/`sh.exe`.
3. Preserve every existing notice and license file, including `third_party/*`; add none that claim a license for Sill's code.
4. Oxide does not redistribute Sill sources, the zip, or binaries: the installer downloads the zip from upstream and builds the fork locally on the user's machine.

## Risk (accepted)
Without a grant, modifying and redistributing Sill is not licensed; a private fork and local build is a gray area. Mitigations: no redistribution by Oxide, fork kept private-use scope, original notices intact. Follow-up: upstream issue asking the author for MIT/Apache-2.0 is posted at https://github.com/lemonadesaltbagel/sill/issues/3; record the answer here. Fallback if refused or if redistribution is needed: rebuild from brush (MIT) without Sill's adapter code.

## Consequences
Installer must verify the sha256 and fail closed. GPL tools stay in the upstream zip and are never repackaged. `dependencies/sill/dependency.toml` records `license.status = "absent-upstream"`.

## Update 2026-12-04: separate fork, MIT goal

- The Sill fork is a public, separate repository (`mariaxmxavier/sill`), kept in sync with upstream (`lemonadesaltbagel/sill`). Nothing is pushed or PR'd to upstream; upstream remotes have push disabled.
- Oxide's own changes are MIT, granted by `LICENSE-OXIDE-CHANGES` in the fork. That file covers only the changes on `oxide/main`.
- Upstream Sill code stays unlicensed until its author grants a license. Oxide cannot relicense it.
- Next step: answer on upstream issue https://github.com/lemonadesaltbagel/sill/issues/3 (draft kept in `docs/integrations/sill/upstream-license-request.md`).
- Fallback unchanged: rebuild from brush (MIT) without Sill's adapter code.
