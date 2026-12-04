/** Add a short reminder when a Codex session starts. */
/** systemMessage shown to the user when this check allows the call. */
export const PASS = "workstation guidance: dotfiles manage this agent configuration";

export function check(event) {
  if (event?.hook_event_name !== "SessionStart") return null;
  return {
    context:
      "Workstation agent configuration is managed by dotfiles. Check local AGENTS.md guidance before editing.",
  };
}
