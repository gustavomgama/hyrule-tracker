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
that has no row, exits 1 if that list is non-empty. `--no-fetch` uses the refs already on
disk. The last two lines are the verdict: `missing <n>` and `upstream=level` or
`upstream=drift`. It also exits 1 when there is no row with area `baseline`, when a
disposition is outside the four above, and when the baseline is not an ancestor of both
`upstream/master` and `HEAD`. `.github/workflows/upstream.yml` runs it daily at 06:00 UTC, on
every pull request and on demand. Issues are disabled on this fork, so the alarm is a failing
job plus its step summary, which emails the owner.

On this machine the default toolchain is MSVC without build tools, so the local form is
`cargo +stable-x86_64-pc-windows-gnu xtask upstream`.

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
| `8c6e5e9` | 2026-12-01 | Add a journal-wide no-spoilers setting and match the Decky version to the release | `src/renderer`, locales, `scripts/release.mjs` | `shared` | Merged in `2c0b4c1`. Strings only append, so the U2 label table still holds. The setting hides the secrets page from the nav and the checklist totals; the Rust shell has no settings page yet, so the filter lands with it. |
| `69c169f` | 2026-12-01 | Release 2.0.8 | `package.json`, `decky/package.json` | `legacy-only` | Version bump for the Electron and Decky channels, merged in `2c0b4c1`. The Rust app is not released from these files. |
