/**
 * Runs Ruflo hook subcommands for the translated Ruflo checks (checks/ruflo-*.mjs).
 *
 * A subcommand runs `ruflo hooks <subcommand>` with the Xavier-bundled CLI named by XAVIER_RUFLO_CLI
 * (run with this Node binary) when that is set, otherwise the pinned npm release through npx, the
 * same release as the Ruflo MCP launcher (ai/shared/mcp/ruflo/start.mjs). A CLI path that is set
 * but missing means Xavier is absent: nothing runs and the hook allows. The hook event is written
 * to the runtime's stdin as JSON. Exit 2 denies, as Claude Code's own command hooks do, with stderr
 * as the reason. Exit 0 with hookSpecificOutput.additionalContext adds context. Anything else, a
 * spawn error, or a run past the budget allows the call (fail open). Nothing is written to stderr.
 */
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { RUFLO_VERSION } from "../mcp/ruflo/start.mjs";

const MAX_OUTPUT = 256 * 1024;

/** The command that runs one `ruflo hooks <subcommand>`, or null when Xavier is absent. */
export function rufloHookCommand(subcommand, env = process.env, platform = process.platform) {
  // Subcommands are constants from the checks; the guard keeps the Windows shell string safe.
  if (!/^[a-z][a-z-]*$/.test(subcommand)) throw new Error(`invalid Ruflo hook subcommand: ${subcommand}`);
  const cli = env.XAVIER_RUFLO_CLI;
  if (cli) return existsSync(cli) ? { command: process.execPath, args: [cli, "hooks", subcommand], shell: false } : null;
  // npx is a .cmd shim on Windows, which spawn can only run through the shell. The shell gets the
  // whole command as one string: passing args with shell set makes Node print DEP0190 on stderr.
  if (platform === "win32") return { command: `npx -y ruflo@${RUFLO_VERSION} hooks ${subcommand}`, args: [], shell: true };
  return { command: "npx", args: ["-y", `ruflo@${RUFLO_VERSION}`, "hooks", subcommand], shell: false };
}

/**
 * Ends a timed-out run and everything it started. On Windows the shell runs the Ruflo command, so
 * the shell is the direct child and the Ruflo process is its grandchild: killing only the direct
 * child leaves the grandchild holding the output pipes. taskkill /T ends the whole tree by pid.
 */
function endTree(child, platform) {
  if (platform === "win32" && child.pid) {
    const killer = spawn("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore", windowsHide: true });
    killer.on("error", () => child.kill());
  } else {
    child.kill();
  }
  child.stdout.destroy();
  child.stderr.destroy();
  child.stdin.destroy();
}

/** Runs one command with the event on stdin. Resolves to { code, stdout, stderr } or null (fail open). */
export function runOnce(spec, event, cwd, env, timeoutMs, platform = process.platform) {
  return new Promise((resolve) => {
    let stdout = "";
    let stderr = "";
    let timer;
    let done = false;
    const finish = (result) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      resolve(result);
    };
    let child;
    try {
      child = spawn(spec.command, spec.args, {
        cwd,
        env,
        shell: spec.shell,
        windowsHide: true,
        stdio: ["pipe", "pipe", "pipe"],
      });
    } catch {
      return finish(null);
    }
    timer = setTimeout(() => {
      endTree(child, platform);
      finish(null);
    }, timeoutMs);
    child.stdout.on("data", (chunk) => {
      if (stdout.length < MAX_OUTPUT) stdout += chunk;
    });
    child.stderr.on("data", (chunk) => {
      if (stderr.length < MAX_OUTPUT) stderr += chunk;
    });
    child.on("error", () => finish(null));
    child.on("close", (code) => finish({ code, stdout, stderr }));
    child.stdin.on("error", () => {});
    child.stdin.end(JSON.stringify(event));
  });
}

/** The additionalContext a runtime printed on stdout, or "" when it printed none. */
function contextOf(stdout) {
  try {
    const value = JSON.parse(stdout.trim());
    const context = value?.hookSpecificOutput?.additionalContext;
    return typeof context === "string" ? context.trim() : "";
  } catch {
    return "";
  }
}

/**
 * Runs the subcommands in order within one shared budget. A deny stops the run. Context from every
 * subcommand that ran is joined. Resolves to { deny }, { context } or null (allow).
 */
export async function runRufloHooks(subcommands, event, { budgetMs, env = process.env, platform = process.platform } = {}) {
  const cwd = typeof event?.cwd === "string" && event.cwd ? event.cwd : process.cwd();
  const deadline = Date.now() + budgetMs;
  const contexts = [];
  for (const subcommand of subcommands) {
    const spec = rufloHookCommand(subcommand, env, platform);
    const remaining = deadline - Date.now();
    if (!spec || remaining <= 0) continue;
    const result = await runOnce(spec, event, cwd, env, remaining, platform);
    if (!result) continue;
    if (result.code === 2) return { deny: result.stderr.trim() || `ruflo ${subcommand}: blocked` };
    const context = result.code === 0 ? contextOf(result.stdout) : "";
    if (context) contexts.push(context);
  }
  return contexts.length ? { context: contexts.join("\n") } : null;
}
