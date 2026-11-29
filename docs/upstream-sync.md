# Upstream sync ledger

This fork tracks `jv-prado/hyrule-tracker`. The rule, from decision 15 and 16 in
`docs/rust-port-plan.md`: no upstream commit is silently lost. This file is the proof.

## Baseline

Every commit reachable from `9643ecf` (`Release 2.0.7`) is inherited and needs no row. The
fork was level with upstream at that commit on 2026-11-29 (0 ahead, 0 behind). Only commits
after it are tracked below.

## Dispositions

| Value | Meaning |
| --- | --- |
| `ported` | The change lives in the Rust tree. Row names the Rust commit. |
| `shared` | A file both channels use (`src/renderer`, `data/`, locales, images). Merged as-is, no port needed. |
| `legacy-only` | Affects only a channel still on the Electron tree. No Rust work yet, revisit in Phase 6. |
| `pending` | Not yet resolved. Blocks all new port tasks until it becomes one of the three above. |

## The gate

```
cargo xtask upstream
```

Fetches `upstream/master`, reads this file, prints every upstream commit after the baseline
that has no row, exits 1 if that list is non-empty. `.github/workflows/upstream.yml` runs it
daily at 06:00 UTC and on every pull request. Issues are disabled on this fork, so the alarm
is a failing scheduled job plus its step summary, which emails the owner.

Every loop iteration starts with that command. Triage order when it reports commits:

1. Triage before porting. A `pending` row stops new port work.
2. `src/renderer`, `data/`, locales, images: `shared`, merge, done.
3. `scripts/`, packaging, CI, `src/main/lan.ts` and `decky-server.ts` before T20: `legacy-only`.
4. `src/core`, `src/gamedata`, `src/shared`, `src/main` logic: `ported`. If behaviour moved,
   the golden comes with the port, before the code.

## Ledger

Append one row per upstream commit, oldest first. Never edit a row; add a new one.

| Upstream | Date | Subject | Area | Disposition | Rust commit or reason |
| --- | --- | --- | --- | --- | --- |
| `9643ecf` | 2026-11-28 | Release 2.0.7 | baseline | `shared` | Baseline sync point, inherited by this fork. |
