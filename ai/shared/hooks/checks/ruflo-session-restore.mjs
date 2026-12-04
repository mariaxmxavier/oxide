/**
 * Run Ruflo's session-restore hook and add the restored session context (upstream SessionStart).
 *
 * Event: SessionStart. Runs `ruflo hooks session-restore` through ruflo.mjs with the event on
 * stdin; additionalContext from the runtime is returned as model context. Fails open.
 */
import { runRufloHooks } from "../ruflo.mjs";

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "ruflo-session-restore: no Ruflo finding";

/** Shorter than the inventory timeout, so a slow runtime is abandoned before Claude gives up. */
export const BUDGET_MS = 13000;

export function check(event) {
  if (event?.hook_event_name !== "SessionStart") return null;
  return runRufloHooks(["session-restore"], event, { budgetMs: BUDGET_MS });
}
