/**
 * Codex adapter for the shared hook checks.
 *
 * Usage (from hooks.json): node "$CODEX_HOME/hook-adapters/dotfiles/run.mjs" <hook-id>
 *
 * Reads the hook event JSON on stdin, runs ai/shared/hooks/checks/<hook-id>.mjs and writes the
 * Codex response. Every run, allow included, prints a systemMessage for the user
 * (ai/shared/hooks/message.mjs). Any error allows the call (fail open) and is reported on stderr.
 *
 * Codex's parser is stricter than Claude's: it rejects blank additionalContext, permissionDecision
 * "ask", and "allow" without updatedInput. This adapter only emits deny, block and non-empty context.
 *
 * Node resolves this file's real path, so the import below reaches the dotfiles checkout even when
 * $CODEX_HOME/hook-adapters/dotfiles is a symlink.
 */
import { readFileSync, realpathSync } from "node:fs";
import { pathToFileURL, fileURLToPath } from "node:url";
import { systemMessage } from "../../../shared/hooks/message.mjs";

const ID = /^[a-z0-9][a-z0-9-]*$/;
const BLOCKS = new Set(["PostToolUse", "UserPromptSubmit", "Stop", "SubagentStop"]);
const CONTEXT = new Set(["SessionStart", "UserPromptSubmit", "PostToolUse", "SubagentStart"]);

export function respond(event, result, { id, pass } = {}) {
  const name = event?.hook_event_name;
  const message = { systemMessage: systemMessage(id ?? "hook", result, pass) };
  if (result?.deny) {
    if (name === "PreToolUse") {
      return {
        ...message,
        hookSpecificOutput: {
          hookEventName: "PreToolUse",
          permissionDecision: "deny",
          permissionDecisionReason: result.deny,
        },
      };
    }
    // Events that cannot block only show the message rather than emit a field Codex would reject.
    return BLOCKS.has(name) ? { ...message, decision: "block", reason: result.deny } : message;
  }
  if (typeof result?.context === "string" && result.context.trim() && CONTEXT.has(name)) {
    return { ...message, hookSpecificOutput: { hookEventName: name, additionalContext: result.context } };
  }
  return message;
}

export async function run(id, stdin) {
  if (!ID.test(id ?? "")) throw new Error(`invalid hook id: ${id}`);
  const event = JSON.parse(stdin);
  const checkUrl = new URL(`../../../shared/hooks/checks/${id}.mjs`, import.meta.url);
  const { check, PASS } = await import(checkUrl.href);
  return respond(event, await check(event, { harness: "codex" }), { id, pass: PASS });
}

async function main() {
  try {
    const output = await run(process.argv[2], readFileSync(0, "utf8"));
    if (output) process.stdout.write(`${JSON.stringify(output)}\n`);
  } catch (error) {
    process.stderr.write(`dotfiles Codex hook ${process.argv[2]}: ${error?.message ?? error}\n`);
  }
}

const invoked = process.argv[1] && realpathSync(process.argv[1]);
if (invoked && pathToFileURL(invoked).href === pathToFileURL(realpathSync(fileURLToPath(import.meta.url))).href) {
  await main();
}
