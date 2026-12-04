/**
 * Add model context that loads the mermaid-graph skill when a prompt asks for a diagram.
 *
 * Event: UserPromptSubmit. Reads event.prompt: a diagram noun in English or Portuguese, or a
 * ```mermaid fence. Returns { context } on a match, null otherwise. Pure: no I/O.
 */

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "mermaid-prompt: no diagram request";

const DIAGRAM_TERMS = new RegExp(
  String.raw`(?<!\p{L})(?:diagram(?:s|as?)?|fluxograma[s]?|flowcharts?|mermaid|state machines?|m[aá]quinas?\s+de\s+estados?)(?!\p{L})`,
  "iu",
);
const MERMAID_FENCE = /```\s*mermaid\b/i;

const CONTEXT = "A diagram was requested. Load the mermaid-graph skill to author and render this diagram.";

export function check(event) {
  if (event?.hook_event_name !== "UserPromptSubmit") return null;
  const prompt = event.prompt;
  if (typeof prompt !== "string" || prompt.trim() === "") return null;
  if (MERMAID_FENCE.test(prompt) || DIAGRAM_TERMS.test(prompt)) return { context: CONTEXT };
  return null;
}
