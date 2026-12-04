/**
 * Claude Code status line entrypoint (composition root).
 *
 * Usage (from settings.json):
 *   statusLine:         node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/statusline/statusline.mjs"
 *   subagentStatusLine: node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/statusline/statusline.mjs" --subagent
 *
 * Reads the JSON Claude Code writes to stdin, gathers git facts for the main line, and prints the
 * rendered text. Rendering lives in lib/main-line.mjs and lib/subagent-rows.mjs (pure); stdin and
 * git live in lib/stdin.mjs and lib/git.mjs (adapters). This file only wires them together.
 *
 * Fails soft: unreadable input prints nothing, a rendering error prints a minimal line, and a
 * watchdog prints that line and exits if anything runs past WATCHDOG_MS. The exit code is always 0.
 *
 * Environment: COLUMNS (set by Claude Code) limits the width; NO_COLOR disables colors;
 * CLAUDE_STATUSLINE_NOW (epoch ms) pins the clock for tests.
 */
import { readGitFacts } from "./lib/git.mjs";
import { fallbackLine, renderMainLine } from "./lib/main-line.mjs";
import { readInput } from "./lib/stdin.mjs";
import { renderSubagentRows } from "./lib/subagent-rows.mjs";

const GIT_TIMEOUT_MS = 1000;
const WATCHDOG_MS = 2500;

function write(text) {
  if (text) process.stdout.write(`${text}\n`);
}

function options(env) {
  const now = Number(env.CLAUDE_STATUSLINE_NOW);
  const columns = Number(env.COLUMNS);
  return {
    now: Number.isFinite(now) && now > 0 ? now : Date.now(),
    columns: Number.isFinite(columns) && columns > 0 ? columns : undefined,
    color: !env.NO_COLOR,
  };
}

async function main(argv, env) {
  const input = readInput();
  if (!input) return;
  const opts = options(env);

  if (argv.includes("--subagent")) {
    try {
      write(renderSubagentRows(input, opts));
    } catch (error) {
      process.stderr.write(`statusline --subagent: ${error?.message ?? error}\n`);
    }
    return;
  }

  const watchdog = setTimeout(() => {
    write(fallbackLine(input));
    process.exit(0);
  }, WATCHDOG_MS);
  watchdog.unref();

  try {
    const cwd = input.workspace?.current_dir ?? input.cwd;
    const git = await readGitFacts(cwd, { timeoutMs: GIT_TIMEOUT_MS, remote: !input.workspace?.repo });
    write(renderMainLine(input, git, opts));
  } catch (error) {
    process.stderr.write(`statusline: ${error?.message ?? error}\n`);
    write(fallbackLine(input));
  } finally {
    clearTimeout(watchdog);
  }
}

try {
  await main(process.argv.slice(2), process.env);
} catch {
  // Never fail the status line.
}
process.exitCode = 0;
