/** Resolve per-harness state without using event session identifiers as paths. */
import { createHash } from "node:crypto";
import { homedir } from "node:os";
import { join } from "node:path";
export function snapshotDirectory(harness) {
  const home = harness === "codex"
    ? process.env.CODEX_HOME || join(homedir(), ".codex")
    : process.env.CLAUDE_CONFIG_DIR || join(homedir(), ".claude");
  return join(home, "state", "compact-snapshots");
}
export function snapshotName(sessionId) {
  if (typeof sessionId !== "string" || !sessionId || sessionId.length > 512) return null;
  return `${createHash("sha256").update(sessionId).digest("hex")}.json`;
}
