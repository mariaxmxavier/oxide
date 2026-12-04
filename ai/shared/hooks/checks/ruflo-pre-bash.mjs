/**
 * Run Ruflo's pre-bash gate before a Bash call (upstream PreToolUse, matcher Bash).
 *
 * Event: PreToolUse, tool Bash. Runs `ruflo hooks pre-bash` through ruflo.mjs with the event on
 * stdin. Exit 2 from the runtime denies the call with its stderr as the reason. Fails open.
 */
import { runRufloHooks } from "../ruflo.mjs";

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "ruflo-pre-bash: no Ruflo finding";

/** Shorter than the inventory timeout, so a slow runtime is abandoned before Claude gives up. */
export const BUDGET_MS = 8000;

export function check(event) {
  if (event?.hook_event_name !== "PreToolUse" || event?.tool_name !== "Bash") return null;
  return runRufloHooks(["pre-bash"], event, { budgetMs: BUDGET_MS });
}
