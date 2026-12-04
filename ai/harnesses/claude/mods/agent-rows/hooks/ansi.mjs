/**
 * Pure terminal-text helpers for the status line: ANSI colors, visible width and truncation.
 *
 * Text is built as a list of parts ({ text, color }) and only turned into an escaped string at the
 * end, so width checks and truncation work on plain text and colors never get cut in half.
 * No I/O; safe to import from tests.
 */

const CODES = {
  red: "31",
  green: "32",
  yellow: "33",
  blue: "34",
  magenta: "35",
  cyan: "36",
  gray: "90",
  bold: "1",
};

const ANSI = /\x1b\[[0-9;]*m/g;

/** Wrap text in the escape code for `color`. Unknown colors and `enabled: false` return plain text. */
export function paint(text, color, enabled = true) {
  const code = color && CODES[color];
  if (!enabled || !code || !text) return text;
  return `\x1b[${code}m${text}\x1b[0m`;
}

export function stripAnsi(text) {
  return String(text).replace(ANSI, "");
}

/** Visible columns, counting code points (the status line glyphs used here are all one column). */
export function visibleWidth(text) {
  return Array.from(stripAnsi(text)).length;
}

export function partsWidth(parts) {
  return parts.reduce((sum, part) => sum + Array.from(part.text).length, 0);
}

/** Render parts to a string, colored when `enabled`. */
export function renderParts(parts, enabled = true) {
  return parts.map((part) => paint(part.text, part.color, enabled)).join("");
}

/** Cut parts to at most `max` visible columns, ending with "…" when anything was dropped. */
export function truncateParts(parts, max) {
  if (!(max > 0) || partsWidth(parts) <= max) return parts;
  const out = [];
  let left = max - 1;
  for (const part of parts) {
    if (left <= 0) break;
    const chars = Array.from(part.text);
    out.push({ ...part, text: chars.slice(0, left).join("") });
    left -= Math.min(left, chars.length);
  }
  out.push({ text: "…", color: "gray" });
  return out;
}
