/** Capture bounded Git state before compaction. Errors leave the session unblocked. */
import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, renameSync, statSync, unlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { snapshotDirectory, snapshotName } from "../compact-state.mjs";

export const PASS = "compact-snapshot: snapshot step done";
export function check(event, options = {}) {
  if (event?.hook_event_name !== "PreCompact" || typeof event.cwd !== "string") return null;
  const name = snapshotName(event.session_id);
  if (!name) return null;
  try {
    const directory = snapshotDirectory(options.harness);
    mkdirSync(directory, { recursive: true });
    const git = (...args) => {
      try { return execFileSync("git", args, { cwd: event.cwd, encoding: "utf8", timeout: 2000, maxBuffer: 1048576, stdio: ["ignore", "pipe", "ignore"] }).trim(); }
      catch { return ""; }
    };
    const snapshot = {
      session_id: event.session_id, trigger: event.trigger,
      custom_instructions: event.custom_instructions ?? null, cwd: event.cwd,
      branch: git("branch", "--show-current"),
      dirty_files: git("status", "--short").split("\n").filter(Boolean).slice(0, 100),
      recent_commits: git("log", "-5", "--oneline").split("\n").filter(Boolean),
      timestamp: new Date().toISOString(), transcript_path: event.transcript_path ?? null,
    };
    const target = join(directory, name);
    const temp = `${target}.${process.pid}.tmp`;
    writeFileSync(temp, JSON.stringify(snapshot), { mode: 0o600 });
    renameSync(temp, target);
    for (const file of readdirSync(directory)) {
      if (!file.endsWith(".json")) continue;
      const path = join(directory, file);
      try { if (Date.now() - statSync(path).mtimeMs > 7 * 86400000) unlinkSync(path); } catch {}
    }
  } catch {}
  return null;
}
