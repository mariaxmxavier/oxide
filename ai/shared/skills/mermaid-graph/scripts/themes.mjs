#!/usr/bin/env node
/**
 * List the built-in @vercel/beautiful-mermaid themes with their base colors.
 *
 * Usage: node scripts/themes.mjs [--json]
 */
import { isMain, loadRenderer } from "./mermaid.mjs";

/** Theme rows: name, bg and fg. */
export function themeRows(THEMES) {
  return Object.entries(THEMES).map(([name, colors]) => ({ name, bg: colors.bg, fg: colors.fg }));
}

export async function main(argv = process.argv.slice(2)) {
  const renderer = await loadRenderer();
  if (!renderer) throw new Error("@vercel/beautiful-mermaid is not installed; run `bun install` in the dotfiles checkout");
  const rows = themeRows(renderer.THEMES);
  if (argv.includes("--json")) return void console.log(JSON.stringify(rows, null, 2));
  for (const row of rows) console.log(`${row.name.padEnd(20)} bg ${row.bg}  fg ${row.fg}`);
  console.log(`\n${rows.length} themes. Use: node scripts/render.mjs --input x.mmd --theme <name>`);
}

if (isMain(import.meta.url)) {
  main().catch((error) => {
    console.error(`themes: ${error.message}`);
    process.exit(1);
  });
}
