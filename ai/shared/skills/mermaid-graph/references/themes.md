---
type: Reference
title: "Mermaid render themes"
description: "How to choose one of the 16 built-in themes for render.mjs, when to override the base colors with --bg and --fg, and why PNG output needs hex colors."
resource: /ai/shared/skills/mermaid-graph/references/themes.md
---

# Mermaid render themes

`render.mjs` defaults to `vercel-dark`. Pick a theme with `--theme <name>`; list them with
`node scripts/themes.mjs` (add `--json` for machine-readable rows). The package ships 16:

| Theme | Background | Use when |
|---|---|---|
| `vercel-dark` | `#0A0A0A` | the default for dark pages |
| `vercel-light` | `#FFFFFF` | the default for light pages |
| `zinc-dark` | `#18181B` | a neutral dark diagram |
| `github-light`, `github-dark` | `#ffffff`, `#0d1117` | matching GitHub Markdown |
| `tokyo-night`, `tokyo-night-storm`, `tokyo-night-light` | `#1a1b26`, `#24283b`, `#d5d6db` | editor-style palettes |
| `catppuccin-mocha`, `catppuccin-latte` | `#1e1e2e`, `#eff1f5` | Catppuccin dark or light |
| `nord`, `nord-light` | `#2e3440`, `#eceff4` | Nord dark or light |
| `dracula` | `#282a36` | a high-contrast dark palette |
| `solarized-dark`, `solarized-light` | `#002b36`, `#fdf6e3` | Solarized dark or light |
| `one-dark` | `#282c34` | Atom One Dark |

Pick the light variant when the diagram sits on a light page, and the dark variant otherwise. The
theme names and background values above are the ones `node scripts/themes.mjs` prints.

## Override the base colors

`--bg` and `--fg` replace the theme's background and text color; the other roles (`--line`,
`--accent`, `--muted`, `--surface`, `--border`) replace their own. Use an override only when the
diagram must match a page color, for example `--bg '#f5f5f4' --fg '#1c1917'`. Overrides apply on
top of `--theme`, and a role left unset falls back to a value derived from the base colors.

## PNG needs hex

`--format png` rasterises the SVG, and the bundled converter resolves CSS variables and
`color-mix()` before drawing. It accepts concrete hex colors and theme colors, which are hex. Pass
`--bg`, `--fg` and other colors as `#rrggbb` only; a CSS name or a `var()` reference may not
render as intended.
