/**
 * Run Ruflo's post-edit hook on files a file-edit tool just wrote (upstream PostToolUse).
 *
 * Event: PostToolUse. The matcher limits it to the file-edit tools. Runs `ruflo hooks post-edit`
 * through ruflo.mjs with the event on stdin; additionalContext from the runtime is returned as
 * model context. Fails open.
 */
import { runRufloHooks } from "../ruflo.mjs";

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "ruflo-post-edit: no Ruflo finding";

/** Shorter than the inventory timeout, so a slow runtime is abandoned before Claude gives up. */
export const BUDGET_MS = 8000;

export function check(event) {
  if (event?.hook_event_name !== "PostToolUse") return null;
  return runRufloHooks(["post-edit"], event, { budgetMs: BUDGET_MS });
}
