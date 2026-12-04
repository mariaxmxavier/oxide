/**
 * Run Ruflo's route hook on each prompt and add its routing context (upstream UserPromptSubmit).
 *
 * Event: UserPromptSubmit. Runs `ruflo hooks route` through ruflo.mjs with the event on stdin;
 * additionalContext from the runtime is returned as model context. Fails open.
 */
import { runRufloHooks } from "../ruflo.mjs";

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "ruflo-route: no Ruflo finding";

/** Shorter than the inventory timeout, so a slow runtime is abandoned before Claude gives up. */
export const BUDGET_MS = 8000;

export function check(event) {
  if (event?.hook_event_name !== "UserPromptSubmit") return null;
  return runRufloHooks(["route"], event, { budgetMs: BUDGET_MS });
}
