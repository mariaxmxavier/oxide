# checks

One check module per hook id; each exports check(event) and a PASS message.

* [compact-restore.mjs](compact-restore.mjs.md) - Restore the matching session's bounded pre-compaction Git snapshot.
* [compact-snapshot.mjs](compact-snapshot.mjs.md) - Capture bounded Git state before compaction.
* [desktop-notify.mjs](desktop-notify.mjs.md) - Send a desktop notification for Claude Notification events.
* [desktop-notify-stop.mjs](desktop-notify-stop.mjs.md) - Notify when Claude produces a response.
* [harness-session-start.mjs](harness-session-start.mjs.md) - Add a short reminder when a Codex session starts.
* [mermaid-prompt.mjs](mermaid-prompt.mjs.md) - Add context to load mermaid-graph for diagram requests.
* [mermaid-validate.mjs](mermaid-validate.mjs.md) - Validate Mermaid diagrams written by a file edit and block on syntax errors.
* [no-poll-loops.mjs](no-poll-loops.mjs.md) - Deny Bash commands that poll with a sleep loop or `watch -n`.
* [npm-script-preference.mjs](npm-script-preference.mjs.md) - Deny package-runner calls (npx, bunx, pnpm dlx, ...) when package.json has a script for that binary.
* [okf-docs.mjs](okf-docs.mjs.md) - Require OKF frontmatter on created Markdown concepts and indexes for folders containing written files.
* [python-docstrings.mjs](python-docstrings.mjs.md) - Inspect edited Python files with Python's standard-library AST.
* [python-format.mjs](python-format.mjs.md) - Format edited Python files using the installed Black executable.
* [ruflo-auto-memory-import.mjs](ruflo-auto-memory-import.mjs.md) - Import Claude auto-memory at session start through the Ruflo runtime.
* [ruflo-auto-memory-sync.mjs](ruflo-auto-memory-sync.mjs.md) - Sync Claude auto-memory through the Ruflo runtime when a response finishes.
* [ruflo-compact-auto.mjs](ruflo-compact-auto.mjs.md) - Run Ruflo's auto-compaction hook, then session-end, before an automatic compact.
* [ruflo-compact-manual.mjs](ruflo-compact-manual.mjs.md) - Run Ruflo's manual-compaction hook, then session-end, before a manual compact.
* [ruflo-post-edit.mjs](ruflo-post-edit.mjs.md) - Run Ruflo's post-edit hook on files a file-edit tool just wrote.
* [ruflo-pre-bash.mjs](ruflo-pre-bash.mjs.md) - Run Ruflo's pre-bash gate on Bash commands; exit 2 denies the call.
* [ruflo-route.mjs](ruflo-route.mjs.md) - Run Ruflo's route hook on each prompt and add its routing context.
* [ruflo-session-restore.mjs](ruflo-session-restore.mjs.md) - Run Ruflo's session-restore hook and add the restored session context.
* [uv-preference.mjs](uv-preference.mjs.md) - Deny `pip install|uninstall` in a project managed by uv.
