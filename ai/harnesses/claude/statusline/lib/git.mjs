/**
 * Git adapter for the status line: collects branch, origin URL and working-tree diff totals.
 *
 * Every query runs `git -C <cwd> ...` in parallel with a short timeout, optional locks off and
 * prompts disabled, so a slow or broken repository costs at most `timeoutMs`. Any failure yields
 * a missing fact, never an exception. Outside a repository the result is `{}`.
 */
import { execFile } from "node:child_process";
import { sumNumstat } from "./format.mjs";

const ENV = { ...process.env, GIT_OPTIONAL_LOCKS: "0", GIT_TERMINAL_PROMPT: "0" };

/** Run one git query; resolves to trimmed stdout, or undefined on any error or timeout. */
export function git(cwd, args, timeoutMs) {
  return new Promise((resolve) => {
    try {
      execFile(
        "git",
        ["-C", cwd, ...args],
        { encoding: "utf8", timeout: timeoutMs, windowsHide: true, maxBuffer: 4 * 1024 * 1024, env: ENV },
        (error, stdout) => resolve(error ? undefined : String(stdout).trim()),
      );
    } catch {
      resolve(undefined);
    }
  });
}

/**
 * { branch?, remoteUrl?, diff?: { added, removed } } for `cwd`.
 * Pass `remote: false` when the input already names the repository (workspace.repo).
 */
export async function readGitFacts(cwd, { timeoutMs = 1000, remote = true } = {}) {
  if (typeof cwd !== "string" || !cwd) return {};
  const [branch, sha, remoteUrl, numstat] = await Promise.all([
    git(cwd, ["branch", "--show-current"], timeoutMs),
    git(cwd, ["rev-parse", "--short", "HEAD"], timeoutMs),
    remote ? git(cwd, ["remote", "get-url", "origin"], timeoutMs) : undefined,
    git(cwd, ["diff", "--numstat", "HEAD"], timeoutMs),
  ]);
  if (branch === undefined && sha === undefined) return {};
  return {
    branch: branch || (sha ? `@${sha}` : undefined),
    remoteUrl: remoteUrl || undefined,
    diff: numstat === undefined ? undefined : sumNumstat(numstat),
  };
}
