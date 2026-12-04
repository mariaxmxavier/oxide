# codex

Codex home-directory image: config, hooks, agents and prompts.

* [agents/](agents/index.md) - Codex custom-agent TOML rendered from ai/shared/agents.
* [hooks/](hooks/index.md) - Codex adapter that runs the shared hook checks.
* [prompts/](prompts/index.md) - Codex prompt sources for the Ruflo swarm, hive-mind and SPARC workflows; not yet installed by harness.toml.
* [ruflo-workflow-map.md](ruflo-workflow-map.md) - Maps Ruflo swarm, hive-mind and SPARC commands to Claude workflows and Codex prompts, and lists the commands that cannot run on Codex and why.
* [schemas/](schemas/index.md) - Vendored Codex hook input and output JSON schemas.
* [config.schema.json](config.schema.json.md) - Vendored Codex config.toml JSON schema used to validate ai/harnesses/codex/config.toml.
* [config.schema.source.json](config.schema.source.json.md) - Records the openai/codex release the vendored config schema came from.
* [config.toml](config.toml.md) - Codex user configuration, installed as a regenerated copy at $CODEX_HOME/config.toml.
* [harness.toml](harness.toml.md) - Image of the Codex home directory that `dotfiles codex apply` and `clean` enforce.
* [hooks.json](hooks.json.md) - Codex hook registrations rendered from ai/shared/hooks/inventory.yaml; do not edit.
* [README.md](README.md) - The Codex user home is `$CODEX_HOME`, or `~/.codex` when that variable is unset.
