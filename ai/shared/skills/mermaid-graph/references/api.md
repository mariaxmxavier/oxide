---
type: Reference
title: "beautiful-mermaid renderer API"
description: "The exported API of @vercel/beautiful-mermaid 0.1.5 as the mermaid-graph scripts use it, with the RenderOptions fields they pass; types ship in dist/index.d.ts."
resource: /ai/shared/skills/mermaid-graph/references/api.md
---

# beautiful-mermaid renderer API

Package `@vercel/beautiful-mermaid` 0.1.5 (MIT), installed by `bun install` in the dotfiles root.
It ships its types in `node_modules/@vercel/beautiful-mermaid/dist/index.d.ts`; read that file for
any option not listed here. The scripts load the package through `loadRenderer()` in
`scripts/mermaid.mjs`.

## Exports

| Export | Signature | Use |
|---|---|---|
| `renderMermaid` | `(text: string, options?: RenderOptions) => Promise<string>` | SVG string; async because layout is async |
| `renderMermaidAscii` | `(text: string, options?: AsciiRenderOptions) => string` | Unicode or ASCII text; synchronous |
| `THEMES` | `Record<string, DiagramColors>` | the 16 theme names and their colors |
| `DEFAULTS` | `{ bg, fg }` | fallback base colors |
| `fromShikiTheme` | `(theme: ShikiThemeLike) => DiagramColors` | derive colors from a Shiki or VS Code theme |
| `parseMermaid` | `(text: string) => MermaidGraph` | parse to a graph; throws on unsupported input |

Types exported: `AnimationOptions`, `AsciiRenderOptions`, `DiagramColors`, `MermaidGraph`,
`PositionedGraph`, `RenderOptions`, `ThemeName`.

## RenderOptions used by the scripts

`render.mjs` passes these to `renderMermaid`:

| Option | Type | Set by |
|---|---|---|
| `bg`, `fg` | hex string | `--bg`, `--fg`, or the theme; required base colors |
| `line` | string | `--line`: connector color |
| `accent` | string | `--accent`: arrow heads and highlights |
| `muted` | string | `--muted`: secondary text and edge labels |
| `surface` | string | `--surface`: node fill |
| `border` | string | `--border`: node and group stroke |
| `font` | string | `--font`: font family (render.mjs help gives Geist as its default) |
| `padding` | number | `--padding`: canvas padding in px |
| `nodeSpacing` | number | `--node-spacing`: spacing between sibling nodes |
| `layerSpacing` | number | `--layer-spacing`: spacing between layers |
| `transparent` | boolean | `--transparent`: no background |
| `animate` | boolean | `--animate`: rank-by-rank animation (SVG only) |

## AsciiRenderOptions used by the scripts

`renderMermaidAscii` takes `useAscii` (ASCII characters instead of box drawing), `paddingX`,
`paddingY` (spacing between nodes) and `boxBorderPadding` (padding inside node boxes). The scripts
map `--use-ascii`, `--padding-x`, `--padding-y` and `--box-border-padding` to these.

## Notes

- `render.mjs` strips Mermaid front matter (`---` ... `---`) before rendering, through
  `rendererSource()`. Lint runs first on the full source.
- `--width` (PNG only) is handled by `scripts/png.mjs`, not by the renderer.
- `DEFAULTS`, `THEMES` and `RenderOptions` names come from the package's `index.d.ts`; do not add
  options to the scripts that the type file does not declare.
