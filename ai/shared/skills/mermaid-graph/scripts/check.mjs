#!/usr/bin/env node
/**
 * Check Mermaid diagrams in .mmd, .mermaid and Markdown files before they are committed or rendered.
 *
 * Usage: node scripts/check.mjs [--strict] <file>...
 * Prints one line per problem. Exit 1 when a diagram does not parse; renderer limits (a valid type
 * the renderer cannot draw) are warnings, and fail only with --strict.
 */
import { readFileSync } from "node:fs";
import { isMain, lint, loadRenderer, mermaidBlocks, renderProblem } from "./mermaid.mjs";

/** Errors and warnings for the given files, each "<file>:<line>: <message>". */
export async function checkFiles(files, renderer) {
  const errors = [];
  const warnings = [];
  for (const file of files) {
    let text;
    try {
      text = readFileSync(file, "utf8");
    } catch (error) {
      errors.push(`${file}: cannot read (${error.code ?? error.message})`);
      continue;
    }
    for (const block of mermaidBlocks(file, text)) {
      const problems = lint(block.source);
      for (const p of problems) errors.push(`${file}:${block.line + p.line - 1}: ${p.message}`);
      if (problems.length) continue;
      const warning = await renderProblem(block.source, renderer);
      if (warning) warnings.push(`${file}:${block.line}: ${warning}`);
    }
  }
  return { errors, warnings };
}

export async function main(argv = process.argv.slice(2)) {
  const strict = argv.includes("--strict");
  const files = argv.filter((arg) => arg !== "--strict");
  if (files.length === 0) {
    console.error("Usage: node scripts/check.mjs [--strict] <file>...");
    return 2;
  }
  const { errors, warnings } = await checkFiles(files, await loadRenderer());
  for (const line of errors) console.log(`error ${line}`);
  for (const line of warnings) console.log(`warning ${line}`);
  if (!errors.length && !warnings.length) console.log(`ok: ${files.length} file(s) checked`);
  return errors.length || (strict && warnings.length) ? 1 : 0;
}

if (isMain(import.meta.url)) {
  process.exitCode = await main();
}
