# hooks

Harness-neutral hook checks, their inventory and shared helpers.

* [checks/](checks/index.md) - One check module per hook id; each exports check(event) and a PASS message.
* [compact-state.mjs](compact-state.mjs.md) - Resolve per-harness state without using event session identifiers as paths.
* [edited-files.mjs](edited-files.mjs.md) - Resolve the files a file-edit tool wrote inside the working directory.
* [inventory.yaml](inventory.yaml.md) - Hook intent, one entry per hook: the single source for Claude and Codex hook registration.
* [message.mjs](message.mjs.md) - Builds the systemMessage line every dotfiles hook shows the user, for both Claude Code and Codex.
* [notification.mjs](notification.mjs.md) - Cross-platform desktop notification construction and detached delivery.
* [python-docstrings.py](python-docstrings.py.md) - Report common missing Google-style Python docstring sections.
* [python-files.mjs](python-files.mjs.md) - Resolve edited Python files without permitting paths outside the working directory.
* [ruflo.mjs](ruflo.mjs.md) - Runs Ruflo hook subcommands for the translated Ruflo checks: resolves the runtime, sends the event on stdin and fails open.
