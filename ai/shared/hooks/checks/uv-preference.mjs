/**
 * Deny `pip install|uninstall` in a project managed by uv.
 *
 * Event: PreToolUse, tool Bash. Reads tool_input.command and cwd.
 * A `# uv-skip` marker in the command bypasses the check.
 */
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "uv preference: no pip call to redirect";

const PIP = /(^|[;&|\s(])(pip3?|python3?\s+-m\s+pip)\s+(install|uninstall)(\s|$)/;
const UV_PIP = /(^|[;&|\s(])uv\s+pip\s/;

export const MESSAGE =
  "This project is managed by uv (uv.lock found), and pip would change the environment without " +
  "updating the lockfile. Use `uv add <package>` / `uv remove <package>` for dependencies, " +
  "`uv sync` to install, and `uv run <command>` to execute. If uv cannot cover the case, append " +
  "`# uv-skip` to the command and run it again.";

function findUp(start, file) {
  for (let dir = start; ; dir = dirname(dir)) {
    if (existsSync(join(dir, file))) return dir;
    if (dirname(dir) === dir) return null;
  }
}

export function check(event) {
  const command = event?.tool_input?.command;
  if (event?.tool_name !== "Bash" || typeof command !== "string") return null;
  if (command.includes("uv-skip") || !PIP.test(command) || UV_PIP.test(command)) return null;
  const cwd = typeof event.cwd === "string" && existsSync(event.cwd) ? event.cwd : process.cwd();
  if (!findUp(cwd, "uv.lock")) return null;
  return { deny: MESSAGE, message: "uv preference: use uv instead of pip in this project" };
}
