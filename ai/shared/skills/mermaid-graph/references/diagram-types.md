---
type: Reference
title: "Mermaid diagram types"
description: "Syntax cheat sheet for the Mermaid types the renderer draws, the header words the lint accepts, and the errors check.mjs reports."
resource: /ai/shared/skills/mermaid-graph/references/diagram-types.md
---

# Mermaid diagram types

The first word of the source selects the type. The renderer draws these headers: `flowchart`,
`graph`, `sequenceDiagram`, `stateDiagram` or `stateDiagram-v2`, `classDiagram` or
`classDiagram-v2`, and `erDiagram`. `xychart-beta` is not in the scripts' renderable set, so
`check.mjs` reports it as a warning and `render.mjs` does not draw it; keep it as a fenced block.

The lint accepts any Mermaid header in its list (for example `gantt`, `pie`, `mindmap`, `journey`,
`timeline`), but those types render as a warning only. Any other first word is an error
(`unknown diagram type`).

## flowchart

```mermaid
flowchart TD
    A[Start] --> B{Valid?}
    B -->|yes| C[(Store)]
    B -->|no| D([Retry])
```

Shapes: `[rect]`, `(rounded)`, `([stadium])`, `((circle))`, `{diamond}`, `[[subroutine]]`,
`[(cylinder)]`, `{{hexagon}}`, `[/parallelogram/]`. Edges: `-->`, `---`, `-.->`, `==>`, labels as
`-->|text|`. `subgraph id [Title]` blocks close with `end`.

## sequenceDiagram

```mermaid
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: GET /orders
    S-->>C: 200 OK
```

Arrows: `->>` (solid), `-->>` (dashed reply), `-x` (lost), `-)` (async). Every message needs
`: text`. Blocks `loop`, `alt`, `opt`, `par`, `critical`, `break`, `rect`, `box` close with `end`.

## stateDiagram-v2

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Busy: start
    Busy --> Idle: done
    Busy --> [*]
```

Transitions take `: label`. Nested states use `state Name { ... }`, which needs a closing `}`.

## classDiagram

```mermaid
classDiagram
    class Order {
        +String id
        +total() Money
    }
    Order "1" --> "*" Line : contains
```

Members go inside `class Name { }`, which needs its closing `}`. Relations: `<|--` (inheritance),
`*--` (composition), `o--` (aggregation), `-->` (association), `..>` (dependency). Add `: label`
for a named relation.

## erDiagram

```mermaid
erDiagram
    USER ||--o{ ORDER : places
    USER {
        string id PK
        string email
    }
```

Cardinality: `||` exactly one, `|o` zero or one, `}o` zero or more, `}|` one or more. Every
relationship line needs `: label`. Entity attribute blocks `NAME { }` need their closing `}`.

## Common errors

| Error from `check.mjs` | Cause | Fix |
|---|---|---|
| `unknown diagram type` | first word is not a Mermaid header | start with one of the headers above |
| `subgraph` without a closing `end` | a `subgraph` has no `end` | add `end` on its own line |
| `end` without a matching `subgraph` | an extra `end`, or a `subgraph` line was misspelled | remove it or open the block |
| `unbalanced brackets` | a label contains `[`, `(` or `{` unquoted | quote the label: `A["text (x)"]` |
| `` `{` never closed `` in class, state or ER | a `class`, `state` or entity block lacks its `}` | close the block |
| `relationship without a label` (ER) | a relation has no `: label` | write `A ||--o{ B : label` |
| `message without text` (sequence) | an arrow has no `: text` | write `A->>B: text` |
| `end` without a loop/alt/opt block (sequence) | an `end` closes nothing | match each `end` to one block |
| `block without a closing end` (sequence) | a `loop`, `alt` or similar lacks `end` | add `end` |
