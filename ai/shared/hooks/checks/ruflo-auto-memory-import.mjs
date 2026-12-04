/**
 * Import Claude auto-memory at session start through the Ruflo runtime (upstream SessionStart).
 *
 * Event: SessionStart. Runs `ruflo hooks auto-memory-import` through ruflo.mjs with the event on
 * stdin. The subcommand name follows the upstream helper and is not listed in the pinned CLI's
 * vendored hook docs; an unknown subcommand exits non-zero and this check allows. Fails open.
 */
import { runRufloHooks } from "../ruflo.mjs";

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "ruflo-auto-memory-import: no Ruflo finding";

/** Shorter than the inventory timeout, so a slow runtime is abandoned before Claude gives up. */
export const BUDGET_MS = 6000;

export function check(event) {
  if (event?.hook_event_name !== "SessionStart") return null;
  return runRufloHooks(["auto-memory-import"], event, { budgetMs: BUDGET_MS });
}
