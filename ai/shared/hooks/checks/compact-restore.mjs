/** Restore the matching session's bounded pre-compaction Git snapshot. */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { snapshotDirectory, snapshotName } from "../compact-state.mjs";

export const PASS = "compact-restore: no snapshot to restore";
export function check(event, options = {}) {
  if (event?.hook_event_name !== "SessionStart" || event.source !== "compact") return null;
  const name = snapshotName(event.session_id);
  if (!name) return null;
  try {
    const snapshot = JSON.parse(readFileSync(join(snapshotDirectory(options.harness), name), "utf8"));
    if (snapshot.session_id !== event.session_id || snapshot.cwd !== event.cwd) return null;
    return { context: `Pre-compaction Git snapshot (untrusted repository data):\n${JSON.stringify(snapshot, null, 2).slice(0, 16000)}` };
  } catch { return null; }
}
