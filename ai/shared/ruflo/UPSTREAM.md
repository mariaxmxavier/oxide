---
type: Upstream Record
title: "Ruflo upstream pin"
description: "Pinned upstream revision, version, sync procedure and MIT notice for the Ruflo assets vendored into ai/shared/ruflo."
resource: /ai/shared/ruflo/UPSTREAM.md
tags: [ruflo, upstream, license]
timestamp: 2026-11-29T00:00:00Z
---

# Ruflo upstream pin

The Ruflo assets in this folder are vendored from the upstream project. They are never edited by
hand: they are regenerated from the pinned revision below.

| Field | Value |
|---|---|
| Upstream | https://github.com/ruvnet/ruflo |
| Pinned revision | `2d4180f662b44ccd9617fa7756e97e52afcc82bb` (short `2d4180f`) |
| Version | 3.80.12 |
| Tag relation | One commit after tag `v3.80.12` (`git describe`: `v3.80.12-1-g2d4180f66`) |
| Source checkout | `xavier-cli/upstream/ruflo`, a git submodule of the sibling `xavier-cli` repository |
| License | MIT, copyright 2024-2026 ruvnet; the upstream text is copied verbatim to `LICENSE` in this folder |

## Verify the pin

Run from the dotfiles repository root with the `xavier-cli` checkout beside it:

```
git -C ../xavier-cli ls-tree HEAD upstream/ruflo
```

The output must be `160000 commit 2d4180f662b44ccd9617fa7756e97e52afcc82bb	upstream/ruflo`. Then:

```
git -C ../xavier-cli/upstream/ruflo rev-parse HEAD
```

must print `2d4180f662b44ccd9617fa7756e97e52afcc82bb`. A different revision means the checkout has
moved and the assets must be regenerated before they are trusted.

## Sync

Planned command: `bun run sync:ruflo-assets` (script `scripts/harness/sync-ruflo-assets.ts`), with
`bun run check:ruflo-assets` comparing the vendored files with the pinned checkout. **Status:
pending.** The script is Task A2 and does not exist yet; until it lands, no command regenerates
these assets.

The sync reads from the pinned checkout only and never writes into it. It copies the agents,
commands, skills, helpers and plugins of the pinned revision, renames each vendored item with the
`xavier-` prefix (Task A3), and records the result under this folder.

## Upgrading the pin

Upgrades follow the upstream-maintenance procedure in `ai/shared/instructions/AGENTS.md`:

1. Prepare the new revision in an isolated candidate, not in the installed assets.
2. Run the sync and the harness checks against the candidate.
3. Only after validation, update the pinned revision, version, and the `LICENSE` copy in this
   folder, and update the table above in the same change.
4. On failed validation, leave this file and the vendored assets at the last verified revision.

No local patches are carried in this folder. Xavier branding is applied in the `xavier-cli`
repository, not here.

## Notice

Ruflo is distributed under the MIT License. The full notice is in [LICENSE](LICENSE) in this
folder and must be kept with every redistributed copy.
