/**
 * Sync Claude auto-memory through the Ruflo runtime when a response finishes (upstream Stop).
 *
 * Event: Stop. Runs `ruflo hooks auto-memory-sync` through ruflo.mjs with the event on stdin. The
 * subcommand name follows the upstream helper and is not in the pinned CLI's vendored hook docs;
 * an unknown subcommand exits non-zero and this check allows. A deny blocks the stop, so a
 * continuation (stop_hook_active) is never denied, which would loop. Fails open.
 */
import { runRufloHooks } from "../ruflo.mjs";

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "ruflo-auto-memory-sync: no Ruflo finding";

/** Shorter than the inventory timeout, so a slow runtime is abandoned before Claude gives up. */
export const BUDGET_MS = 8000;

export function check(event) {
  if (event?.hook_event_name !== "Stop" || event?.stop_hook_active) return null;
  return runRufloHooks(["auto-memory-sync"], event, { budgetMs: BUDGET_MS });
}
