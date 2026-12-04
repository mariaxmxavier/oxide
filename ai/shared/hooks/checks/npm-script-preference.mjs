/**
 * Deny package-runner calls (npx, bunx, pnpm dlx, ...) when package.json has a script for that binary.
 *
 * Event: PreToolUse, tool Bash. Reads tool_input.command and cwd.
 * A `# npm-script-skip` marker in the command bypasses the check.
 */
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "npm script preference: no package runner to redirect";

const RUNNER = /(^|[;&|\s(])(npx|pnpx|bunx|bun\s+x|(pnpm|yarn)\s+(dlx|exec)|npm\s+exec)(\s|$)/;

function stripVersion(spec) {
  if (spec.startsWith("@")) {
    const at = spec.lastIndexOf("@");
    return at > 0 ? spec.slice(0, at) : spec;
  }
  return spec.replace(/@.*$/, "");
}

const binName = (spec) => stripVersion(spec).replace(/^.*\//, "");

export function runnerTargets(command) {
  const tokens = command.replace(/[;|&()`]/g, " ").replace(/["']/g, "").split(/\s+/);
  const targets = new Set();
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    const next = tokens[i + 1];
    let start = -1;
    if (t === "npx" || t === "pnpx" || t === "bunx") start = i;
    else if (t === "bun" && next === "x") start = i + 1;
    else if ((t === "pnpm" || t === "yarn") && (next === "dlx" || next === "exec")) start = i + 1;
    else if (t === "npm" && next === "exec") start = i + 1;
    if (start < 0) continue;
    let j = start + 1;
    for (; j < tokens.length; j++) {
      const tok = tokens[j];
      if (tok === "" || tok === "--") continue;
      if (tok.startsWith("--package=")) {
        targets.add(binName(tok.slice("--package=".length)));
        break;
      }
      if (tok === "-p" || tok === "--package") {
        if (tokens[j + 1]) targets.add(binName(tokens[j + 1]));
        break;
      }
      if (tok.startsWith("-")) continue;
      targets.add(binName(tok));
      break;
    }
    i = j;
  }
  targets.delete("");
  return [...targets].sort();
}

function findPackageJson(start) {
  for (let dir = start; ; dir = dirname(dir)) {
    const file = join(dir, "package.json");
    if (existsSync(file)) return file;
    if (dirname(dir) === dir) return null;
  }
}

function packageManager(dir) {
  if (existsSync(join(dir, "bun.lock")) || existsSync(join(dir, "bun.lockb"))) return "bun run";
  if (existsSync(join(dir, "pnpm-lock.yaml"))) return "pnpm run";
  if (existsSync(join(dir, "yarn.lock"))) return "yarn run";
  return "npm run";
}

export function check(event) {
  const command = event?.tool_input?.command;
  if (event?.tool_name !== "Bash" || typeof command !== "string") return null;
  if (command.includes("npm-script-skip") || !RUNNER.test(command)) return null;
  const targets = runnerTargets(command);
  if (targets.length === 0) return null;
  const cwd = typeof event.cwd === "string" && existsSync(event.cwd) ? event.cwd : process.cwd();
  const pkgFile = findPackageJson(cwd);
  if (!pkgFile) return null;
  const scripts = JSON.parse(readFileSync(pkgFile, "utf8")).scripts ?? {};
  const pm = packageManager(dirname(pkgFile));
  const matches = Object.entries(scripts)
    .filter(([name, body]) => {
      const words = String(body).split(/[^A-Za-z0-9@/_.-]+/).filter(Boolean);
      return targets.some((t) => name === t || words.includes(t));
    })
    .map(([name, body]) => `  ${pm} ${name}  (${String(body).slice(0, 80)})`);
  if (matches.length === 0) return null;
  return {
    deny:
      `A package-runner invocation (${targets.join(" ")}) was detected, but this project's ` +
      "package.json defines an equivalent script. Prefer the script so the version and options " +
      `match the project configuration:\n${matches.join("\n")}\n` +
      `For extra arguments use \`${pm} <script> -- <args>\`. Only when no script can do it, ` +
      "append `# npm-script-skip` to the command and run it again.",
    message: "npm script preference: a package.json script covers this package runner",
  };
}
