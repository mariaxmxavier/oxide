/**
 * Run Ruflo's manual-compaction hook, then session-end, before a manual compact (upstream PreCompact).
 *
 * Event: PreCompact, trigger manual (the matcher). Runs `ruflo hooks compact-manual` and then
 * `ruflo hooks session-end` through ruflo.mjs, sharing one budget. PreCompact output is not shown
 * to the model, so only a deny has an effect. The compact-manual subcommand name follows the
 * upstream helper and is not in the pinned CLI's vendored hook docs; an unknown subcommand exits
 * non-zero and is skipped. Fails open.
 */
import { runRufloHooks } from "../ruflo.mjs";

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "ruflo-compact-manual: no Ruflo finding";

/** Shorter than the inventory timeout, so a slow runtime is abandoned before Claude gives up. */
export const BUDGET_MS = 8000;

export function check(event) {
  if (event?.hook_event_name !== "PreCompact") return null;
  return runRufloHooks(["compact-manual", "session-end"], event, { budgetMs: BUDGET_MS });
}
