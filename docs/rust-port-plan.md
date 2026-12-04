# Rust port plan

Written November 2026 against 2.0.7, commit `9643ecf`. Every line count below was
measured from this tree. Anything labelled estimate is a judgement call.

Status: executable. No open questions inside the ported scope. Four channels are deferred
by instruction to Phase 6 and are neither deleted nor decided there. This file is the
source of truth for the port and the task list at the end is the work queue. Change a
decision only by adding an entry to the Change log at the bottom, never by editing a
decision in place.

## Decisions

1. **Target: iced 0.14**, MIT, retained widget tree. Chosen over Slint (licence plus a
   second language), egui (immediate mode caps the visual ceiling) and gpui (unstable
   API). Revisit only if S1 fails the visual comparison.
2. **The four other channels stay.** Phone and tablet over LAN, the Decky plugin, macOS
   and Linux are not dropped. They keep shipping from the current Electron tree, unchanged,
   until a dedicated phase ports them. That phase is Phase 6 and is deferred by
   instruction, so this file does not decide its outcome. Consequence: `src/renderer`,
   `src/main/lan.ts`, `src/main/decky-server.ts`, the vite config and the packaging scripts
   remain in the tree. The endpoint is not "no web tech anywhere", it is "no web tech in the
   Windows desktop app".
3. **Platforms.** Windows x64 is the only target of this port. macOS keeps
   `dist:mac` and `scripts/build-mac.sh`, Linux keeps `dist:linux`, Decky keeps
   `dist:decky`, and none of them may break at any phase. Breaking one is a failed task,
   not a deferral.
4. **Feature freeze on the fork only.** From the start of Phase 1 until Phase 5, the fork
   adds no features of its own; the port is the whole queue. Upstream features are still
   merged as they arrive and then ported, per decision 15.
5. **No Node in the Windows runtime.** The Rust Windows build reads no Node, no npm, no
   `package.json`. Node stays as the build tool for the web bundle the LAN and Decky
   channels serve, and for the legacy desktop builds on macOS and Linux. Scripts that only
   serve the port become `cargo xtask` subcommands as they are replaced; nothing is deleted
   before its replacement exists.
6. **Data and locales are embedded.** `data/*.json` and the 9 locale files go in with
   `include_str!`. Images go in with `include_bytes!` through a generated manifest. If the
   embedded total passes 20 MB, switch images to an asset directory beside the binary and
   keep the same manifest API. Threshold decided now so the loop does not have to ask.
7. **Workspace layout.** Five crates plus `xtask`: `model`, `gamedata`, `core`, `ui`,
   `app`. Dependency direction is one way, `model` at the bottom, `app` at the top.
   `ui` depends on `model` only, so a widget can never reach into I/O.
8. **Language.** Identifiers, log lines, error strings and commits in English. All
   player-facing text comes from the locale JSON. No string literals in widgets.
9. **Fonts.** Windows keeps the current stack, Bahnschrift then Segoe UI. Linux uses the
   distro's fonts with an explicit candidate list. No bundled fonts in v1, which means
   ja-JP, ko-KR, zh-CN and zh-TW render tofu on a Linux box without Noto installed. That
   is accepted and documented in the README.
10. **Accessibility.** Full keyboard operation, focus order and focus restoration are
    required, because the current app has them. Screen readers are skipped: no work, no
    tests, no release-note commitment, one README line saying so.
11. **Updater.** `self_replace` plus a `latest.json` manifest published to GitHub
    Releases, containing version, url and sha256. Unsigned, same trust model as today.
    No `electron-updater` compatibility layer.
12. **Overlay.** Transparent, always on top, click-through, lock and unlock by hotkey.
    Click-through is applied with `SetWindowLongPtrW` and `WS_EX_LAYERED |
    WS_EX_TRANSPARENT` on the window handle found by title. If S2 shows that this does
    not hold under the target Windows versions, the fallback is a locked overlay that
    swallows clicks and the player unlocks it to interact. The overlay stays in scope
    either way.
13. **Parity is the correctness bar.** `crates/core` must emit byte-identical `AppState`
    JSON for every fixture the TypeScript implementation can read. No rounding
    tolerances, no "close enough".
14. **Progress is a living document in the repo.** `docs/rust-port-progress.md` holds the
    goal, the queue as one `- [ ]` line per task ID from the table below in queue order, a
    Done log with one evidence line per ticked box, a Playtest section naming what the owner
    can launch right now and how, and the human steps still owed. A task is ticked `- [x]`
    in the same commit as its work, with its Done log line, its Playtest row if something
    became runnable, and its Owner verification bullet if a human step is owed. The queue is
    open-ended: a gap the goal needs that no box covers becomes a new `- [ ]` line in the
    commit that finds it, so the list is complete only when a sweep of the goal finds
    nothing. That, plus a green `npm run test`, is the loop's stop condition. Every commit
    is pushed to `origin/rust-port` in the same turn, so the owner can fetch and playtest
    while the loop runs. The loop never claims a human step happened.
15. **Upstream sync is a gate, not a habit.** The fork tracks `jv-prado/hyrule-tracker`
    through an `upstream` remote and stays one-to-one with it. `docs/upstream-sync.md`
    records one row per upstream commit with its disposition. `cargo xtask upstream`
    fetches, compares and exits non-zero while any upstream commit lacks a row.
    `.github/workflows/upstream.yml` runs that command daily and on every pull request.
    Every loop iteration starts with `cargo xtask upstream`.
16. **Sync is semantic, not textual.** Once the desktop app is Rust, a file-for-file match
    with upstream is impossible. The guarantee is narrower and checkable: no upstream
    change is silently lost. Each upstream commit gets exactly one disposition:
    `ported` with the Rust commit that carries it, `shared` for a file both channels use
    (merged as-is: `src/renderer`, `data/`, locales, images), `legacy-only` for a channel
    still on the Electron tree, or `pending`. No port task starts while a commit is
    `pending`. The TypeScript tree merges cleanly because the fork stops editing it.
17. **The Rust binary serves the web bundle; Node does not.** `htbridge --serve` listens
    on a port, serves the prebuilt `dist/` bundle and answers the JSON and SSE API that
    `src/renderer/webApi.ts` already speaks. Decky's Python starts that binary instead of
    `node decky-server.js`. The bundle itself is built by `cargo xtask web`, which shells
    out to vite. That keeps one backend for all channels and satisfies decision 2.

## Goal

Replace Electron, TypeScript and the browser renderer with a Rust desktop application on
Windows. Behaviour, data and visual language stay. The implementation does not. The other
four release channels keep running on the current stack until Phase 6.

## Non-goals

- Redesigning the interface. Palette, type scale, spacing, layout structure and motion
  carry over as tokens. Pixel parity is not attempted.
- Changing what the app tracks. `data/*.json`, the save formats and the memory offsets
  stay.
- Any web build of the desktop UI.
- Deleting the legacy tree. It stays until every channel is either ported or retired, and
  that decision is Phase 6, not this plan.
- Deciding the fate of macOS, Linux, phone LAN or Decky. They keep working as they are.

## What the code actually is

| Area | Files | Lines | Notes |
| --- | --- | --- | --- |
| `src/core` | 18 | 2,815 | Pure logic, no I/O. |
| `src/gamedata` | 21 | 2,682 | Save parsing, mapping, murmur3, name tables. |
| `src/main` | 20 | 3,279 | Controller, live memory, LAN, updater, settings. |
| `src/shared` | 1 | 279 | The `AppState` contract. |
| `src/cli` | 1 | 180 | `sav` research tool. |
| `src/preload` | 1 | 71 | 46 IPC channels, all deleted. |
| `src/renderer` TS/TSX | 42 | 6,571 | 31 components, 11 modules. |
| `src/renderer` CSS | 9 | 2,008 | 81 grid and flex rules, 37 media queries. |
| `src/renderer` JSON | 33 | 97,895 | Locale data, carried over. |
| `test` | 33 | 3,434 | 295 passing, 11 skipped without fixtures. |
| `scripts` | 24 | 1,829 | Build and fetch tooling, becomes `xtask`. |

Backend 9,306 lines, interface 8,579 lines plus locale data. Roughly half mechanical
port, half new interface implementation.

## What changes per channel

| Channel | After the port | Phase |
| --- | --- | --- |
| Windows desktop | Rust and iced, no Node at runtime | 1 to 5 |
| Phone and tablet over LAN | unchanged page, served by `htbridge --serve` | 6 verifies on Rust |
| Decky plugin | unchanged panel, launcher spawns the Rust binary | 6 verifies on Rust |
| macOS | unchanged, legacy Electron build keeps shipping | 6, undecided |
| Linux AppImage | unchanged, legacy Electron build keeps shipping | 6, undecided |
| Screen readers | skipped by instruction | none |
| CSS and browser text layout | rebuilt as Rust tokens and layout, for the desktop only | 3 |

## Resulting tree

```
Cargo.toml                 workspace
Cargo.lock
crates/model               serde types shared by everything
crates/gamedata            save parsing, mapping, murmur3, names
crates/core                tracker, companion, logic, percent math
crates/ui                  iced widgets, theme, tokens, pages
crates/app                 library plus binary: state, live, watcher, overlay
xtask                      asset fetch, data builds, packaging, release
data/                      catalogues, unchanged, embedded
assets/                    fetched images, gitignored, embedded
fixtures/golden/           parity corpus, committed
docs/                      this plan, formats, progress checklist, upstream ledger
dist/                      prebuilt web bundle for LAN and Decky, gitignored
```

Kept, not deleted, for the channels in Phase 6: `src/`, `test/`, `scripts/`,
`package.json`, `package-lock.json`, `vite.config.ts`, `tsconfig.json` and the npm steps in
CI. Nothing in that list disappears while `dist:mac`, `dist:linux`, `dist:decky` or the
LAN server still reference it.

## Port map

| Today | Rust | Crates | Difficulty |
| --- | --- | --- | --- |
| `src/shared/types.ts` | `crates/model` | serde, serde_json | Low, mechanical. |
| `src/gamedata` | `crates/gamedata` | serde_json | Low, bytes and structs. |
| `src/core` | `crates/core` | serde_json | Low, pure and parity-tested. |
| `src/cli/sav.ts` | `crates/gamedata/src/bin/sav.rs` | clap | Low. |
| `procmem-win/linux/mac.ts` | `crates/app/src/live/` | `windows`, `libc` | Medium. `koffi` becomes real bindings. |
| `live.ts` | `crates/app/src/live/` | `windows` | Medium, offsets unchanged. |
| `controller.ts` | `crates/app/src/controller.rs` | tokio, notify | Medium, 46 channels become one state machine. |
| `src/main/watcher.ts` | `crates/app/src/watcher.rs` | `gamedata`, std threads | Low, polling only, see the Change log. |
| `settings.ts`, `validate.ts`, `errorlog.ts`, `changelog.ts` | `crates/app` | serde, serde_json, `model`, `core` | Low. |
| `updater.ts` | `crates/app/src/update.rs` | `self_replace`, reqwest | Medium. |
| `main.ts` shell | `crates/app/src/main.rs` | iced, `global-hotkey`, `tray-icon`, `rfd`, `open` | Medium. |
| Overlay | `crates/app/src/overlay.rs` | iced, `windows` | High. |
| `src/renderer` | `crates/ui` | iced, image, svg | High, the bulk of the work. The TSX stays as the web bundle for Phase 6. |
| `src/main/lan.ts`, `decky-server.ts` | `crates/app/src/serve.rs` | axum, tokio | Medium. Same bundle, same JSON and SSE API. |
| `src/renderer/webApi.ts` | unchanged, it is the `--serve` contract | none | Low. |
| `src/preload` | gone from the Windows path, kept for the legacy tree | none | None. |
| `scripts/*.mjs` | `xtask` | curl, image, md5 | Low. |
| `test/` | crate tests plus goldens | nextest, insta | Low, and it is the safety net. |

Estimates after the port: backend 7,000 to 9,000 Rust lines, interface 12,000 to 15,000.
The legacy tree stays at its present 19,000 lines until Phase 6 retires each channel.

## Parity harness

The TypeScript implementation is a working oracle. Keep it alive until the Rust one
agrees with it.

1. `xtask golden` runs the frozen TypeScript tracker over every fixture and writes
   `fixtures/golden/<case>.json`.
2. `crates/core` has a test per golden that compares byte for byte and prints the first
   mismatching JSON path.
3. The same for slot listing, save discovery and identification answers.
4. Golden files are committed. The corpus grows only when a bug is found, and the golden
   for that bug is added before the fix.

Fixtures are gitignored and none were present when this plan was written, so the corpus
cannot be harvested from the owner's saves in an unattended run. Policy instead: the corpus
is generated. `xtask golden` builds save files with the TypeScript writer and the helpers
the existing tests already use (`test/controller-slots.test.ts` writes `progress.sav` on
demand), then runs the frozen TS reader over them. That gives real byte-for-byte parity on
a reproducible corpus, committed with the goldens. Real saves are an addition the owner can
drop into `fixtures/` later; they extend the corpus and never replace the generated one.

## Execution model

The port runs as a loop of small, independently verifiable tasks.

- One task ID, one commit on the `rust-port` branch, pushed every turn, one green gate. One
  pull request for the whole port, opened by the turn that ticks the last box.
- A task starts with `cargo xtask upstream`. Any upstream commit not yet in the ledger is
  triaged and recorded before port work begins, so drift never accumulates.
- A task never changes a public type in `model` without a separate task for that change.
- A task ends by ticking its box in `docs/rust-port-progress.md`, appending its Done log
  line, updating Playtest now where the owner gained something to run, and pushing, all in
  the same commit.
- If the gate cannot be made green in three attempts, stop, write the obstacle into the
  progress file under "blocked", and move to the next independent task.
- A decision in this file outranks anything the loop infers from the code.
- The TypeScript tree is off-limits for the loop's own edits. Upstream merges into it are
  expected and are the one exception; they are recorded in the ledger like anything else.
- Nothing in the legacy tree is deleted before Phase 6 decides that channel.

Gate, run in full before every commit:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace
cargo deny check
```

`cargo deny check` covers licence compatibility and bans duplicate crates. `cargo audit`
runs weekly in CI, not per commit.

CI matrix: `windows-latest` runs the full gate, `ubuntu-latest` runs `cargo check` and
the test suite, and a third job runs `npm test` and `npm run typecheck` so the legacy
channels cannot rot. All three are required.

## Upstream sync

The fork is currently level with `jv-prado/hyrule-tracker` at `9643ecf Release 2.0.7`
(0 ahead, 0 behind). Keeping it that way is a per-commit obligation, not a periodic
chore.

1. `git remote add upstream https://github.com/jv-prado/hyrule-tracker.git` once. It
   exists in this clone already.
2. `cargo xtask upstream` fetches `upstream/master`, reads `docs/upstream-sync.md`, and
   lists every upstream commit that has no row. Exit code 1 while that list is non-empty.
3. `docs/upstream-sync.md` is append-only, one row per commit: sha, date, subject, area,
   disposition (`ported`, `shared`, `legacy-only`, `pending`), and the Rust commit or
   reason.
4. `.github/workflows/upstream.yml` runs the command daily at 06:00 UTC and on every pull
   request. Issues are disabled on this fork, so drift is reported by the failing job and
   its step summary, which emails the owner. That is the alarm.
5. Triage rules: a renderer, locale, `data/` or image commit is `shared` and needs no
   port. A commit touching only `scripts/`, packaging or CI is `legacy-only` until Phase 6.
   Anything under `src/core`, `src/gamedata`, `src/main` or `src/shared` is `ported`:
   the Rust side gets the change and a golden if behaviour moved. If it cannot be ported
   in the same cycle it is `pending`, and `pending` blocks new port tasks.

## Tasks

Phase 0 exists to remove the unknowns that would sink the port. Each spike ends with one
paragraph appended to `docs/rust-port-progress.md` under Spike results.

| ID | Task | Exit check |
| --- | --- | --- |
| S1 | iced shell: sidebar, checklist page, tokens, Bahnschrift and Segoe UI | Screenshot beside the current app, passed by the owner |
| S2 | Overlay window: transparent, on top, click-through, lock hotkey | Manual pass on Windows 11 and 10 |
| S3 | `gamedata` save read for one OoT slot | Same bytes as the TS parser on the same file |
| S4 | Live memory for one emulator | Same player position as the TS reader |
| S5 | `self_replace` against a scratch GitHub release | Update applies and the app relaunches |

Phase 1, data and logic. No UI.

| ID | Task | Exit check |
| --- | --- | --- |
| T0 | `upstream` remote, `docs/upstream-sync.md` ledger, `cargo xtask upstream`, daily workflow | Fork level with upstream at `9643ecf`, ledger row for every upstream commit, gate fails on a planted drift |
| T1 | Workspace, five crates, `xtask`, gate, CI | Gate green on both runners |
| T2 | `crates/model`: all types, serde round-trip | Round-trip of every golden |
| T3 | `gamedata`: murmur3, parser, diff | Golden parity |
| T4 | `gamedata`: mapping, save discovery, slot listing | Golden parity |
| T5 | `crates/core`: tracker evaluation and percent math | All 295 cases golden-equal |
| T6 | `crates/core`: companion categories, minigames, chests, gossip stones | Golden parity |
| T7 | `crates/core`: descriptions, logic, easter eggs | Golden parity |
| T8 | `sav` binary: dump, diff, info, names | Output matches for the same inputs |
| T9 | `xtask golden`: dump corpus from the TS tree | Files committed, reproducible |
| T10 | `xtask assets`: fetch atlas, item and reference images | `assets/` populated from a clean clone |

Phase 2, runtime. The Electron UI keeps shipping through a temporary stdio bridge, and the
web bundle's server moves from Node to Rust.

| ID | Task | Exit check | 
| --- | --- | --- |
| T11 | Settings, validation, error log, changelog | Unit tests |
| T12 | Save watcher and refresh loop | State updates on file change |
| T13 | Live memory on Windows | S4 parity holds in the app |
| T15 | Controller state machine: folders, slots, pins, manual ticks | Parity against the bridge |
| T16 | Identifications: ask, answer, skip, forget, export | Parity |
| T17 | ToTK and BotW trackers | Parity |
| T18a | Rust `AppState` assembly for the frozen UI | The checklist, prefs, summary and status equal the TypeScript bridge for a fixture save |
| T18 | stdio bridge so the frozen Electron UI runs against the Rust controller | The 2.0.7 UI works end to end |
| T19 | End-to-end parity run over every fixture | Empty diff |
| T20 | `--serve`: axum, static `dist/` bundle, JSON and SSE parity with `lan.ts` | A phone loads the tracker from the Rust binary, responses equal to the Node server |
| T21 | Decky launcher spawns the Rust binary instead of `decky-server.js` | Plugin panel loads on a Decky dev setup |
| T22 | `xtask web`: build the bundle with vite through Node | `dist/` reproduced from a clean clone |
| T23 | NX2Saria tracker API: progress and place over `127.0.0.1:6545` | Status and place equal the TypeScript reader against a running NX2Saria |
| T24 | Rekarina live tables at their fixed layout | Tables located in a running Rekarina build |
| T25 | Follow the running game's saves: point the watcher at the folder it reports | A save the game reports loads without a manual refresh |

### Beta track

A downloadable Windows beta comes before the rest of Phase 3, so testers can run the shell while
the pages land. A beta is a portable exe on a pre-release tag: no installer, no updater, no
`latest.json`, and nothing that touches the stable release, which stays with C3.

| ID | Task | Exit check |
| --- | --- | --- |
| B1 | Release workflow: MSVC `cargo build --release -p app`, upload the exe and its sha256 on a beta tag | A `v3.0.0-beta.N` tag produces a pre-release with an exe that runs |
| B2 | First beta cut: notes that say what the shell does and does not do yet, tag `v3.0.0-beta.1` | The asset downloads and opens on a clean Windows profile |

Every later page task that changes what the window shows ends with a beta cut, using B2's recipe
with the next number. That keeps the release current without a second queue.

Phase 3, interface. One page per task, tokens first.

| ID | Task | Exit check |
| --- | --- | --- |
| U1 | Tokens, theme, type scale, spacing, colours, motion constants | Rendered swatch page |
| U2 | Shell: sidebar, rail, bottom nav, routing, focus order | Screenshot plus keyboard walkthrough |
| U3 | Overview page | Screenshot snapshot |
| U4 | Checklist page: rows, filters, masonry, group icons | Snapshot plus scroll performance note |
| U5 | Companion pages | Snapshot |
| U6 | Journal and overview pages | Snapshot |
| U7 | Map: zoom, pan, markers, island chart | Snapshot plus interaction note |
| U8 | Walkthrough | Snapshot |
| U9 | Settings and update dialog | Snapshot |
| U10 | Skeletons, page fade with 8 px rise, reduced motion | Snapshot pair with and without motion |
| U11 | Locale switching and per-locale screenshot test | 9 locales render, tofu list documented |
| U12 | Overlay surface reusing U1 to U4 widgets | Snapshot |

Phase 4, desktop integration.

| ID | Task | Exit check |
| --- | --- | --- |
| P1 | Tray, hotkeys, folder dialogs, open log and snapshot folders | Manual pass |
| P2 | Updater: manifest, download, verify, replace, relaunch | S5 flow against a real release |
| P3 | Packaging: Windows portable plus installer, Linux AppImage | Installs and runs from a clean user profile |
| P4 | Overlay styles, lock and unlock, opacity and mode | Manual pass |
| P5 | Release workflow publishing `latest.json` and checksums | Dry run on a pre-release tag |

Phase 5, Windows retirement. The legacy tree stays; only the Windows desktop path retires.

| ID | Task | Exit check |
| --- | --- | --- |
| C1 | Remove the Windows Electron entry points the Rust app replaced, and nothing else | `dist:mac`, `dist:linux` and `dist:decky` still resolve every file they reference |
| C2 | Rewrite README and DESIGN.md for two channels, one per platform family | Docs match shipped behaviour, README carries the one-line screen reader note |
| C3 | Full gate, manual pass on Windows, tag 3.0.0 | Windows release published, legacy 2.x still buildable |

Phase 6, deferred. Not executed here, not deleted, not decided. Each channel names the
question that a later planning round has to answer, so nothing is silently lost.

| Channel | State it is left in | Question for that later round |
| --- | --- | --- |
| macOS | legacy Electron build, untouched | Port `procmem-mac.ts` to mach bindings and sign it, or keep Electron there? |
| Linux | legacy Electron AppImage, untouched | Same choice, plus `x11.ts`, Wayland, the font list in decision 9, and live memory, which was task T14 and is deferred with the rest of this channel |
| Phone and tablet over LAN | page served by the Rust `--serve` binary | Keep the browser page as the phone UI, or write a native one? |
| Decky | panel served by the Rust `--serve` binary | Decky requires an HTML page, so is porting the backend enough? Packaging is the other half: the zip still ships `bin/node`, and swapping it for a Linux `bin/htbridge` needs a Linux build plus the frozen `scripts/dist-decky.mjs` rewritten |
| Screen readers | skipped | Out of scope until it is asked for |

Estimates for one developer working full time: Phase 1 three weeks, Phase 2 four weeks,
Phase 3 six to ten weeks, Phase 4 two weeks, Phase 5 one week. Phase 6 is not estimated,
because it is deferred by instruction rather than scoped.

## Risks that remain

1. **Interface feel.** The likely failure is screens that are structurally right and
   wrong in feel. Mitigation: S1 before Phase 1, then one page per pull request with a
   snapshot in the description.
2. **Overlay styles.** Click-through depends on undocumented window handling. Mitigation:
   S2 early, fallback already decided in decision 12.
3. **Text shaping across 9 locales.** Missing glyphs appear only on language switch.
   Mitigation: U11 renders every locale and writes the tofu list into the README.
4. **Two implementations.** The bridge in T18 keeps the old UI usable, but every bug
   fixed in one tree must be checked against the other. Mitigation: the freeze in
   decision 4, and the ledger in decision 16.
5. **Loop drift.** An unattended loop will invent scope. Mitigation: the task table is
   the queue, the gate is the arbiter, and the progress file is the record.
6. **Upstream drift.** Upstream ships TypeScript features that then have to be ported by
   hand, so the same work is done twice. A rewrite cannot be one-to-one at file level.
   Mitigation: T0 before any port work, the daily workflow as the alarm, `pending` blocking
   new port tasks, and the triage rules in the Upstream sync section.
7. **Legacy rot.** Keeping four channels on an unchanged Electron tree while the Windows
   path moves on means the old tree can break unnoticed. Mitigation: the third CI job runs
   `npm test` and `npm run typecheck` from day one.
8. **Behaviour the port refuses to copy.** Seven TypeScript edges stay behind on purpose, each
   one a place where a shipped save could read differently: the `stable` string compare becomes
   `PartialEq`, Node's per byte UTF-8 replacement differs from `from_utf8_lossy`, an out of
   range numeric read raises `GameDataError` where Node raises `RangeError`, an invalid `b64`
   string answers `No` instead of throwing, a rule with neither `name` nor `key` answers
   `Unknown` instead of throwing, `rule_keys` dedupes `b64` by parsed value rather than by
   source string, and a repeated hash keeps the first position. Mitigation: T9's corpus is read
   by both trees and T19 runs the parity pass over every fixture, so a divergence surfaces as a
   failing compare instead of a wrong number on screen.
9. **Rust ordering and rounding where TypeScript is forgiving.** Three edges surfaced in T5 and
   none of them is reachable from the shipped data, so none is worth code. A key touched by two
   counters would order its changes by `HashMap` iteration, where TypeScript follows the file's
   key order; `data/save-mapping.json` carries exactly one counter. A negative value rendered
   through `toFixed(3)` can round the other way, because `Math.round` rounds ties up and
   `f64::round` rounds ties away from zero; no display value is negative. A JSON `countOf` of
   `null` collapses to "absent" in the counter struct, where TypeScript keeps the key present.
   Mitigation: the T5 corpus is generated from the TypeScript tracker and replayed line by line,
   so an edge that ever becomes reachable fails the golden instead of drifting quietly.

## Change log

- 2026-12-04: U4a boots the real controller in the Windows app and adds the save folder entry to
  the Overview empty state, because a portable build cannot load anything without a folder to read.
  `Dataset::embedded` carries `data/` inside the exe with `include_str!`; `Dataset::load` still wins
  when `data/` sits next to the app, so development and local overrides behave as before. The folder
  dialog is `SHBrowseForFolderW` from the existing `windows-sys` dependency rather than a new crate,
  and it runs on the UI thread because that is where native modal dialogs belong. The Overview fills
  the progress card and two counters only: chests, rupees and play time need save entries the
  tracker does not carry yet, and the place box needs the caption pipeline, so those wait.
- 2026-12-04: U4 keeps the Checklist filters, collapse state and search text on the page struct in
  `ui`, so the page toggles itself and the shell only forwards `Message::Checklist`. The masonry
  fills its columns in order rather than by the measured height of each card, because iced does not
  report a widget's height back to the caller; with cards of similar length the result matches the
  shipped page, and the difference only shows when one card is much taller than its neighbours. The
  tiles carry a letter glyph where the shipped app shows the item artwork, for the same missing
  image loader as U3, and a hand ticked tile cannot draw the dashed border because iced borders have
  one style per side. The side panel with the legend, the details card and the identify card stays
  for U5, together with the categories menu and the slot select, which need the controller.
- 2026-12-03: U3 keeps the Overview as a plain view struct (`Progress`, `Place`, `Metric`,
  `Chapter`, `Activity`) that `shell::Shell` holds and renders for `Page::Overview`, and `app` hands
  it `Overview::empty()` until the controller is wired to the window. `ui` may not depend on `core`,
  so the page draws only what the caller computed. The five metric glyphs are inline SVG strokes in
  the U2 idiom, not the item webp art, whose decoding through iced is unverified; the artwork
  replaces them when the image loader lands. The progress card keeps the panel's green base instead
  of the per save photo, which no asset can carry.
- 2026-12-03: U3 formats numbers in the English locale (`1,234`, `62.4`) to match the English labels
  U2 reads from `strings.txt`; U11 owns the locale switch and the loader. The place box is a fixed
  240 px where the CSS asks for `max-width: 39%`, because iced has no percentage length.
- 2026-12-04: The beta ships through `gh release create` in the workflow rather than a release
  action, because `gh` is already on the runner and `secrets.GITHUB_TOKEN` never leaves the job. The
  asset is a single portable exe plus a sha256 text file: no zip, no manifest, no installer, so a cut
  is one tag and about seven minutes. The self-hosted `latest.json` and the checksum manifest stay
  with P5, which is also where an installer would make the extra assets worth having.
- 2026-12-03: The beta track moves ahead of Phase 3. A Windows beta is a pre-release tag carrying
  the portable exe built by `cargo build --release -p app` on MSVC, with no installer, updater or
  `latest.json`, so it costs one workflow and one cut instead of the whole of Phase 4. U2 is the
  first point where the exe draws something a tester can look at, which is why the track starts
  here rather than after U12.
- 2026-12-03: U2 turns on iced's `svg` feature in `crates/ui` and gives the shell its own `Message`
  that `app` maps. Icons are the 24x24 stroke paths from `iconPaths` in `CompanionPages.tsx` held as
  consts and handed to `svg::Handle::from_memory`, so no icon file ships beside the binary.
- 2026-12-03: U2 adds `crates/app/src/main.rs` as bin `app` with `ui` and `iced`. The window width
  arrives through `resize_events` and the keyboard through `keyboard::listen`, both forwarded to
  `Shell` as its own messages, which keeps the shell testable without a running event loop.
- 2026-12-03: `deny.toml` skips `bitflags@1.3.2`, `kurbo@0.10.4` and `png@0.17.16` and ignores
  `RUSTSEC-2026-0206`. All four arrive only through iced's tiny-skia and usvg path, which iced 0.14
  links beside the wgpu backend it actually renders with, and no upgrade removes them.

- 2026-11-29: U2 reads its labels from the English column of `src/renderer/strings.txt` through
  `Page::label()` instead of parsing a locale file. English is not in `locales/*.json`; `strings.txt`
  holds the en column for the three base languages and the JSON files only carry the other nine.
  U11 owns locale switching and the loader, so until then one table is the single source and no
  widget holds a literal. This is the one place a player-facing string is not read from JSON.
- 2026-11-29: U2 keeps the window width, and with it the wide or narrow layout, in app state from
  `iced::window::resize_events()` rather than inside `iced::widget::responsive`. Focus order depends
  on which layout is on screen, and a closure cannot report that back, so `Layout::of(width)` makes
  the breakpoint a value the tests can drive.
- 2026-11-29: U2 draws the focused control with a 2 px accent border in place of the `:focus-visible`
  outline in `companion.css`. iced borders sit inside the widget bounds, so an outline offset of 3 px
  would need a wrapper that resizes the button on focus; the ring marks the same control without
  shifting the row.

- 2026-11-29: U1 adds `iced = { version = "0.14", features = ["advanced"] }` to `crates/ui` only.
  `ui` may not depend on `app`, `gamedata` or `core`, so the theme has to come from the toolkit the
  pages draw with, and `advanced` is what exposes `Theme::custom` and the widget style closures the
  pages need next.
- 2026-11-29: U1 takes every token value from the `--hyrule-*` properties in
  `src/renderer/companion.css`, which is what the shipped app paints with. The `LEGACY_*` and
  `REMAKE` groups that only appear in `styles.css`, and the unused `TRACK` entry, stay out: no iced
  page reads them, and a token nothing consumes claims a match that was never made.
- 2026-11-29: U1 filters `deny.toml` to `targets = ["x86_64-pc-windows-msvc"]` and allows
  `BSL-1.0` and `CC0-1.0`. iced resolves a cross-platform tree; the desktop app ships x64 Windows
  only, so that target is the honest graph and drops the Linux, macOS and Android halves the other
  channels keep on the Electron side until Phase 6.
- 2026-11-29: U1 ignores `RUSTSEC-2026-0192` and skips twelve duplicate crates in `deny.toml`. All
  of them sit inside the iced, wgpu and cosmic-text stack that iced pins itself; `ttf-parser` has
  no safe upgrade and only parses the bundled and system fonts.
- 2026-11-29: T25 puts `follow_game` on `Controller` with `(exe, save_dir)` and drops the `appData`
  argument `followGame` takes. `appData` only overrides the roaming folder on macOS, which the live
  port already left to the Phase 6 channels, and `user_folder_for_exe` falls back to
  `Roots::from_env().roaming` when it is missing. The `source` log line and the toast `followGame`
  writes stay out: the log needs the app data directory the controller does not hold, as T16 found,
  and toasts are interface work for U1 to U4. `follow_game` returns the folder outcome instead, and
  `None` when it deliberately leaves the open folder alone.
- 2026-11-29: T25 emits `LiveEvent::Game` from the two attach points only, an opened NX2Saria session
  and an opened game process, exactly where `live.ts` calls `onGame`, not from every tick.
- 2026-11-29: T24 exports `rekarina::MANAGER_POINTER` so the fixture test can plant the manager
  pointer at the address a real build uses, instead of repeating the offset `0x4e842a8` in the test
  where a stale copy would still pass.
- 2026-11-29: T24 recomputes the reference save's hashes on every call where `rekarina.ts` caches
  them in a `WeakMap`. The tables are re-read every 500 ms and the save holds a few thousand entries,
  so this is four sorts of a few thousand numbers per tick, which the sweep that runs alongside it
  dwarfs; Rust would need a side table keyed by `GameDataFile` to match the cache and it would be
  invalidated by nothing it can observe.
- 2026-11-29: T24 returns `previous.clone()` where `rekarina.ts` returns the same object. Rust cannot
  hand back a borrowed `RekarinaTables` from the `Option<&RekarinaTables>` argument, and the live
  reader keeps its own copy anyway; the clone only happens on a tick where nothing moved.

- 2026-11-29: T23 keeps three more detail strings as English constants in `live/source.rs`, next to
  the five T13 added: the API switched off line, the API port line and the API version line. They
  already exist verbatim in `src/main/live.ts` and the locale files do not carry them, so inventing
  keys would be new player-facing text rather than a port.
- 2026-11-29: T23 boxes the `LiveRead` payload inside `ApiRead::Live`. The variant carries the whole
  reference data file, so it is over 300 bytes against two empty variants, and clippy's
  `large_enum_variant` is right to refuse it. The value is consumed once per read, so the extra
  indirection costs nothing.
- 2026-11-29: T23 talks to the tracker API with blocking `std::net::TcpStream` calls on the live
  thread, exactly as `nx2saria.ts` uses a plain socket. The live thread already blocks on process
  memory reads, and `stop` waits for the current read: a tick that lands mid-request can delay the
  shutdown by up to one timeout, three seconds at worst. Making the client async would need a
  runtime inside a thread that is deliberately synchronous, so the delay is accepted and noted here
  rather than paid for with a tokio dependency in the live path.

- 2026-11-29: T22 makes `cargo xtask web` copy `assets/images/{items,reference}` into `dist/images`
  after the vite build instead of running `scripts/fetch-item-images.mjs` and
  `scripts/fetch-reference-images.mjs`, which is what a legacy operator does before `npm run build`.
  Those scripts are frozen with the legacy tree and would download the same images twice, while T10
  already fetched them for the Rust side. The copy is skipped when a folder is absent, because
  `assets/` is ignored and a clone that never ran `cargo xtask assets` must still get a bundle. The
  build itself stays Node's job, as decision 17 says, and the Electron main/preload half of
  `npm run build` is left out because only the renderer is served by the bridge.
- 2026-11-29: T21a moves from Phase 2 to Phase 6 rather than being done with the binary absent. The
  zip needs a Linux x86_64 build of `htbridge`, and this loop has neither a Linux target installed
  nor a running docker daemon, so it could produce the file but never run it. The packager also
  accepts only `decky/` and the root data files, because `scripts/dist-decky.mjs` is frozen with the
  legacy tree; writing its replacement is part of the Phase 6 packaging question. `decky/main.py`
  already prefers `bin/htbridge` over `bin/node`, so staging is the whole change once that phase
  builds the binary.
- 2026-11-29: T21 adds `getrandom` 0.4 to `crates/app` for the Decky token. Node builds the base
  path from `randomBytes(24)` and the panel is useless without an unguessable one, so the crate that
  already sits in `Cargo.lock` as a build dependency of `cc` is cheaper than a hand-rolled entropy
  read per platform. `serve::decky_token` hex-encodes 24 bytes, the same 48 lowercase digits.
- 2026-11-29: T21 adds one bridge channel, `folder:pick`, because `decky-server.ts` exposes
  `pickSaveFolder` and no existing channel opens a folder without scanning first. `serve.rs` keeps
  the name map in `channel(decky, method)`, so `tracker_rpc` still carries the eleven `trackerRpc`
  names and phone LAN parity with `lan.ts` cannot drift, while `decky_rpc` adds the five Decky names.
- 2026-11-29: T21 runs the Decky panel on the same `--serve` backend rather than a second server, so
  `htbridge --serve --decky` differs only in root, port, host, base path and RPC table. Two known
  divergences from `decky-server.ts`, both invisible to the panel: Node passes `noLive: true`, so the
  Rust bridge keeps refreshing on its own poll delay, and Node writes snapshots under
  `<userData>/snapshots` where the Rust side writes none yet, because snapshots are still a pending
  task in the plan.
- 2026-11-29: T20 adds `axum` 0.8.9, `tokio` and `tokio-stream` to `crates/app` rather than a
  hand-rolled HTTP server, because the Node oracle relies on chunked framing, keep-alive, SSE and
  header parsing that a thread and a `TcpStream` would only reimplement worse. `tower-http` is
  skipped: every response is built by hand already. `crates/app/src/serve.rs` stays transport only.
  It takes a `Rpc` closure instead of reaching into the controller, so `tracker_rpc` owns the map
  from the eleven `trackerRpc` names to bridge channels and the tests own a synthetic table.
- 2026-11-29: T20 records four known divergences from `lan.ts`, all of them invisible to the page.
  Node answers fixed bodies with `Transfer-Encoding: chunked` and lowercase chunk sizes where
  hyper answers `Content-Length` and uppercase sizes, so the parity harness de-chunks before
  comparing and the Rust answer keeps `Content-Length`. `new URL()` in Node clamps `..` and
  `%2e%2e` segments, so `/../secret` becomes `/secret` and answers 404, while the Rust resolver
  pops a segment and answers 403; both refuse the file, so those rows stay out of the parity table
  and `tests/serve.rs` asserts the 403. The ToTK and BotW island methods still answer 404
  `Unknown method` because `AppState.totk` and `AppState.botw` are `None` until their pages land,
  and `lanUrls` plus `findPublicNetworks` wait for U9, so `--serve` binds the default port without
  printing an address. An oversized RPC body answers 400 where Node destroys the socket, and the
  event stream carries `Referrer-Policy: no-referrer` that Node omits.

- 2026-11-29: T19 makes `cargo xtask golden` regenerate every committed corpus. The runner covered
  the nine `fixtures/` areas and skipped `test-fixtures/state`, which T18a added, so a drift there
  would have passed the parity run unseen. The corpus table now carries area and output path,
  `state` runs `scripts/state-fixtures.ts`, and the diff gate reads `fixtures`, `test-fixtures` and
  `data/totk-island.json`. No new harness crate: the TypeScript side writes the goldens and nextest
  compares them, which is the split the parity section already describes.
- 2026-11-29: T19 decides the shutdown noise T18 reported. `serve` maps
  `io::ErrorKind::BrokenPipe` to `Ok(())` through `pipe_closed`, so a reader that exits first ends
  the bridge instead of printing `htbridge: O pipe esta sendo fechado. (os error 232)`. Every other
  `io::Error` still propagates and still exits 1. `a_closed_output_pipe_ends_the_bridge_cleanly`
  covers both directions.

- 2026-11-29: T18 found that no Rust `AppState` assembly exists for the frozen renderer. The
  TypeScript side builds that object in `src/main/state.ts` from the controller, the checklist,
  the prefs and the save, and the bridge can only forward what it is handed, so the exit check
  "The 2.0.7 UI works end to end" cannot pass from a bridge alone. Rule 8 adds T18a for the
  assembly in the same commit that found the gap.
- 2026-11-29: T18 adds `scripts/bridge-main.cjs`, a plain CommonJS Electron harness that runs the
  shipped preload and renderer against `htbridge` instead of the Node controller. It registers
  the 38 invoke channels and the three no-op update channels, forwards the bridge's state events
  with `webContents.send`, fakes the roots for a fixture case, and clears the renderer's
  localStorage so every run starts on the game picker. `--smoke` proves the round trip:
  `npx electron scripts/bridge-main.cjs --smoke --expect-status ok --fixture
  local/saves-fixture/discover` prints `bridge smoke ok` and exits 0 with status `ok`, two
  slots, 22 categories, prefs round-tripped, a manual toggle and a state event, then clicks into
  Ocarina of Time and into the checklist and finds 3285 characters of rendered tracker.
- 2026-11-29: `scripts/saves-fixtures.ts` gains a `discover` case and a `strictSave` helper. The
  existing `port-save` case keeps the versioned Port layout, which neither tree detects because
  `subdirsToScan` drops `stable` before `v3.2.0`; the golden answers confirm it, so the fixture
  is a picked-folder case, not a scan case. `discover` is a `home/Games/Triforce` install with
  two strict saves, which both trees find by name, and it is what the harness boots against.
  Goldens are appends only: `fixtures/saves/answers.txt` plus eight lines and
  `fixtures/saves/manifest.txt` plus fifteen.
- 2026-11-29: T18a adds `crates/app/src/dataset.rs`. `Dataset::load` reads `data/checklist.local.json`
  when it exists and `data/checklist.json` otherwise, then `save-mapping.json`, `logic.json`, the
  required `companion.json` and the optional `descriptions.json`, and applies `apply_descriptions`
  followed by `extend_checklist`. The extension was already ported and golden-tested in
  `crates/core/tests/companion_golden.rs`; the app simply never called it, which is why the bridge
  reported 22 categories where the TypeScript controller reports 37 (22 public plus 15 companion
  categories, `masks` 5 to 8 and `side_quests` 6 to 7). `crates/core/src/areas.rs` maps the save area
  to the checklist regions, `crates/app/src/caption.rs` reads the area out of `caption.sav`, and
  `crates/app/src/state.rs` assembles the full `AppState`.
- 2026-11-29: the synthetic saves for the AppState golden live in `test-fixtures/state`, not under
  `fixtures/`, because `test/parser.test.ts` treats every `.sav` under `fixtures/` as a real full save
  and asserts 11,925 entries in each `progress.sav`. `test/` is not ours to change, so the two 72 byte
  saves and `answers.txt` moved out and `.gitignore` allows `!test-fixtures/**`.
- 2026-11-29: T18a names three risks. The TypeScript `norm` in `src/core/areas.ts` runs NFKD before
  stripping non `a-z`, while the Rust `norm` drops accented characters, so an accented region name
  matches differently. The TypeScript `available` list orders with `localeCompare` while the golden
  emits `avail` by id and the Rust test asserts the here-first grouping instead, so a collation
  difference would not be caught. An alias region such as `hyrulecastle` names regions the checklist
  may not contain, and both trees return the alias without filtering, which is parity but looks like a
  bug.
- 2026-11-29: the AppState golden is read with `\r\n` normalized to `\n` before the comparison. The
  Windows CI checkout turns the line endings of `test-fixtures/state/answers.txt` into CRLF while the
  TypeScript script writes LF, which failed the first CI run on identical content.
- 2026-11-29: T18 leaves five surfaces empty in the state it builds: `SlotSummary.area`,
  `can_be_adult`, `available`, `area_regions`, the companion and atlas payloads, the placements
  and world markers, the play log, `lan`, the overlay visibility, the snapshots, toasts and
  activity feed. `folder:find` also skips the NX2navi auto-detect side effect, and the harness
  polls `progress:refresh` on a fixed eight seconds instead of the 8, 30 and 60 second backoff.
  Each is a named gap for T18a and T19, not a silent simplification.

- 2026-11-29: T16 puts identification in the controller, replacing the `collectIdentifications`,
  `answerIdentify`, `skipIdentify`, `forgetIdentification` and `exportLearned` half of
  `src/main/controller.ts`. `Controller` now owns a `htcore::Tracker`, `refresh` keeps the last shown
  save and the last shown save per slot so only a watcher tick compares two playthroughs, and a save
  that lost more than three flags counts as another playthrough. Five tests in
  `crates/app/tests/controller.rs` cover the ask, the skip, the dedupe, the auto learn, the gate and
  the export. The plan exit check, parity, cannot run before T18 exists, so this turn proves the
  rules against synthetic saves and T19 owns the parity run.
- 2026-11-29: T16 leaves two halves of the TypeScript path for later. The identify log entries need a
  `ChangeLog`, which needs the app data directory the controller does not hold yet, so they land with
  the wiring task. Toasts are the interface half and land with U1 to U4. `answerIdentify`,
  `skipIdentify` and `forgetIdentification` do not refresh themselves: the TypeScript caller awaits a
  refresh and the Rust caller does the same.

- 2026-11-29: T15 puts the folder, slot, pin and manual tick state machine in
  `crates/app/src/controller.rs`, replacing the selection half of `src/main/controller.ts`:
  `start`, `scanFolders`, `findSaveFolders`, `selectSaveFolder`, `useFolder`, `refresh`,
  `pinSlot`, `selectProfile`, `manualKey` and `toggleManual`. Eight tests in
  `crates/app/tests/controller.rs` follow the TypeScript fixtures. The plan exit check, parity
  against the bridge, cannot run before T18 exists, so this turn proves the rules against
  synthetic saves and T19 owns the parity run.
- 2026-11-29: `Controller::refresh` reports `reread` instead of handing back a clone of the save,
  because the parsed file lives in the controller cache and callers ask `Controller::save()`.
  `status` is `Error` only when a failed read has nothing cached to fall back on, so a transient
  write cannot blank the window.
- 2026-11-29: T13 puts live memory in `crates/app/src/live/` as `mem`, `player`, `tables` and `source`,
  with the tests in `crates/app/tests/live.rs`. It replaces `src/gamedata/live.ts`,
  `src/gamedata/player.ts`, `src/main/procmem-win.ts` and the worker half of `src/main/live.ts`. The
  Node worker goes with them: `spawn` runs the tick loop on a thread and answers on an `mpsc`
  channel, so a reader that panics disconnects the receiver instead of leaving a restart wrapper to
  notice. `LiveHandle` keeps `set_reference`, `refresh` and `stop`.
- 2026-11-29: T13 takes `windows-sys` 0.61 behind `cfg(windows)`, not the `windows` crate and not
  `koffi`. Five calls are enough (`OpenProcess`, `ReadProcessMemory`, `VirtualQueryEx`,
  `GetExitCodeProcess`, `CloseHandle`) and the dependency enables only the four features they need.
  The non-Windows build keeps every signature and answers no processes and `OpenError::Unavailable`,
  because CI checks and runs the workspace tests on ubuntu.
- 2026-11-29: the live fingerprint only has to be stable inside one process, so it encodes the table
  runs as hex instead of base64, and `read_tables` keeps its index maps in `BTreeMap` and its flag
  keys in `BTreeSet`. Visiting the same keys in the same order on every tick is what makes the print
  comparable; TypeScript got that from insertion order.
- 2026-11-29: `LiveHandle::set_reference` always replaces the reference. The TypeScript side skips a
  set that names the file it already holds; a Rust `GameDataFile` has no pointer identity to compare,
  and replacing one is an assignment plus one publish.
- 2026-11-29: `GameDataFile::place` is now `set_entry`, because `place` read like the placement data it
  never was.
- 2026-11-29: the live port drops what only the Phase 6 channels use: the macOS `hostPointers` and
  `dmhost` path, `appData`, `imagePath`, the `Game` and `onGame` events, and `atMs` on the player.
  `locate` always runs with `host_pointers = false`, and only the snapshot carries `at_ms`.
- 2026-11-29: a refused `OpenProcess` reports `Couldn't open process <pid> for reading`, shown as
  `Couldn't connect to the game: <error>`, and a handle without read rights reuses
  `Reading game memory is not available on this system.` No locale key was added by the port; every
  string the reader prints already exists in the tree.
- 2026-11-29: two read sources stay out of T13 and become T23 and T24. `src/gamedata/nx2saria.ts`
  speaks a newline JSON protocol on 127.0.0.1:6545 and reads no memory at all;
  `src/gamedata/rekarina.ts` reads one build's fixed host addresses. Both are separate readers with
  their own shape and both need a running game to prove, so each gets its own task. `GAMES` loses
  Rekarina until T24, so that install reads as no game instead of reading the wrong tables. Following
  the running game's saves, the `onGame` half of `src/main/live.ts`, becomes T25.
- 2026-11-29: `watcher.ts` lands as `crates/app/src/watcher.rs` with polling only. The standard
  library has no recursive file watch, and the TypeScript file already keeps a 3 second poll
  because Windows file events can be missed, so the port keeps the half that is reliable there and
  takes no new dependency. Native events wait for the controller task, whose port map row already
  names `notify`. Two consequences: `app` now depends on `gamedata` for `list_slots`, and the
  signature is read at the poll cadence, so a write that lands during the quiet period does not
  extend it. The fire re-reads the signature and the caller re-reads the save, so the state the
  player sees is the current one either way.
- 2026-11-29: `spawn` returns only after the loop has read its first signature, which the
  TypeScript `start()` gets for free by running on the caller's thread. Without it a save written
  between the spawn and the first read is part of the baseline and never reported.

- 2026-11-29: the four settings side modules land in `crates/app` as `settings`, `validate`,
  `errorlog` and `changelog`, plus a new `clock` module. No date crate is in the workspace, so
  ISO 8601 and the year and month a log file is named after are computed from epoch milliseconds
  through civil-from-days instead of adding a dependency for two format strings. `serde` gained
  `Serialize` on `htcore::pools::LearnedGroup` so the learned groups round-trip through
  `settings.json` the way the TypeScript type does; no other public type changed and `app`
  declares `htcore = { package = "core" }` so both crates keep their names.
- 2026-11-29: loading an unparsable `settings.json` copies it to `settings.json.corrupt` before
  defaults are used. The TypeScript side drops the bad file silently, which loses every manual
  tick in it with nothing left to recover from; the copy costs one file and keeps the old bytes
  for a hand repair.
- 2026-11-29: `migrate_ids` is written without `regex`. The rewrite only matches a prefix, three
  digits and an underscore, so the check is a prefix compare plus a three byte digit run, which
  is the whole of what the pattern did. Behaviour is otherwise identical, including leaving
  `gold_skulltulas.05` and `gold_skulltulas.x55_Token` alone.
- 2026-11-29: the settings writer keeps `easterEggs` in the order the marks were first seen and
  the map keys sorted. The TypeScript side inherits object insertion order; a JSON reader cannot
  tell the difference, and a stable order keeps a diff of two settings files readable.
- 2026-11-29: `xtask assets` writes to `assets/`, the gitignored build time directory the tree
  section above already lists, not to `src/renderer/public/images/`. The Electron app keeps
  reading its own copies until Phase 6, so the Rust side never writes into the legacy tree. Beside
  the images the command writes `assets/item-images.json` and `assets/reference-images.json`, both
  keyed by id with `file` and `source`, and `.gitignore` gains `assets/`, so
  `cargo xtask assets atlas items` is the one extra command a fresh clone runs before a first
  build.
- 2026-11-29: the atlas catalogue is not ported. `scripts/fetch-atlas.mjs` derives
  `data/atlas.json`, that file is committed and both apps read it, so the Rust side only fetches
  the 417 images the catalogue names, `maps/` first and `media/` second, skipping files already on
  disk. Moving the derivation would give a committed file a second source without changing what
  the player sees.
- 2026-11-29: `xtask` reaches the network through the platform `curl` binary instead of `reqwest`,
  so the port map row above lists a dependency the crate does not take. Downloading a file and
  reading a status code is the whole job, where `reqwest` pulled hyper, tokio, rustls and webpki
  roots, three duplicate crate versions and a licence outside the allow list. The trade is one
  external process per request, paid once per clean clone. A missing `curl` fails with its name in
  the message.
- 2026-11-29: `deny.toml` gains one `[bans] skip` entry, `miniz_oxide@0.8.9`, because `png` 0.18
  depends on 0.8 directly while the `flate2` it also uses resolves 0.9, and no manifest here can
  collapse a duplicate inside one crate's own graph. Advisories, licences and sources are
  unchanged.
- 2026-11-29: T10 diverges from the TypeScript item fetch in one place. A candidate icon that
  answers with a non-404 status is skipped with a warning instead of aborting the run, because
  `zelda.mtwildwood.net` answers 403 to this machine and `scripts/fetch-item-images.mjs` throws on
  the first one, which would leave the item set empty. Four icons are absolute
  `zelda.mtwildwood.net` URLs and are the ones the skip covers today: `young_link`, `young_zelda`,
  `wake_up_cucco` and `pocket_egg`.
- 2026-11-29: the reference manifest records the detail page as `source`, matching
  `scripts/fetch-reference-images.mjs`, not the image URL, and keys by `group-slug`, the same key
  the file name uses.
- 2026-11-29: `xtask` takes `image` and `md5` on top of the `regex` and `serde_json` T9 added. The
  first decodes PNG and WebP and fits icons to 128 px, the second builds the wiki URL, whose path
  comes from the md5 of the file name. Files already on disk are left alone, so a second run is a
  no-op.
- 2026-11-29: `xtask golden` regenerates the per-area corpora in place under `fixtures/<area>/`
  instead of writing the parallel `fixtures/golden/<case>.json` tree the Parity harness section
  above describes. T2 to T8 already committed the TypeScript oracle output per area, `cases.json`,
  `answers.txt` and `names.json`, and the Rust goldens replay exactly those files; a second copy
  of the same answers would be a duplicate that drifts from the first. The command runs the eight
  generators and takes `git status --porcelain -- fixtures` as its verdict: empty means
  `golden=reproducible`, anything else prints the dirty lines and `golden=drift` with exit 1.
- 2026-11-29: the generators run in a fixed order, `model`, `gamedata`, `mapping`, `saves`,
  `tracker`, `companion`, `logic`, `sav`, because `companion-fixtures.ts` reads
  `fixtures/tracker/real-b.bin` and `sav-fixtures.ts` replays the `fixtures/gamedata` corpus.
  Each script resolves the repository root from `import.meta.url`, so `xtask` only has to set the
  working directory and the eight run from any cwd.
- 2026-11-29: `xtask golden` spawns `npx tsx`, so it needs `node_modules` and is a corpus refresh
  command that no CI gate calls. The gate stays fmt, clippy, nextest and deny; the committed
  corpus is what tests read on a clean checkout.
- 2026-11-29: T8 dropped `clap` from `crates/gamedata/src/bin/sav.rs`, so the port map row
  above still lists a tool this binary does not use. The TypeScript CLI takes raw argv and
  validates neither order nor unknown flags, and `clap` would answer with its own help and
  its own errors where the golden expects the TypeScript text. `sav.rs` forwards
  `std::env::args().skip(1)` straight to `gamedata::cli::run(args, cwd)`, which keeps the
  monospace parity the exit check asks for.
- 2026-11-29: T8 added `zstd = "0.14"` to `crates/gamedata`. The `names` subcommand reads
  files from the game's romfs, and those are zstd frames the TypeScript side opens through
  `zlib.zstdDecompressSync`. The crate is the reference encoder for the format. `deny.toml`
  already allows MIT, denies duplicate versions, and the workspace resolves one `zstd`.
- 2026-11-29: T8's `USAGE` line omits `snap` and `probe`. Those two subcommands stay in
  `src/cli/sav.ts`, because they write save snapshots and probe memory, which no golden file
  can drive unattended, and `npm run sav` keeps them working. An unknown command is an
  accepted divergence and is not in the goldens: TypeScript prints the usage line plus
  `| probe <sav> <pattern...> [--learn]` and exits 0, while the Rust binary exits 1, because a
  command it cannot run should not report success.
- 2026-11-29: `.gitignore` gains `!fixtures/sav/` and `!fixtures/sav/**`, at the end of the
  file so they win over the `*.sav`, `*.byml`, `*.zs` and `fixtures/*` guards above them. The
  T8 corpus is a synthetic romfs, `cli.json` with 33 cases and `names.json`, all generated by
  `scripts/sav-fixtures.ts` and all committed.
- 2026-11-29: T8 added `scripts/sav-fixtures.ts`, `crates/gamedata/tests/sav_golden.rs` and
  `crates/gamedata/src/{byml,romfs,gamedatalist,harvest,names,cli}.rs`. New files, which the
  plan allows, and every one of them carries no comments, like the T2 to T7 pairs.
- 2026-11-29: the T8 names table uses real hashes, `0x00000001`, `0x00000003`, `0x00000008`
  and `0x00000901`, plus the enum `0xB58C29C3`, so the naming path is actually exercised by
  `dump` and `diff`. `loadNames` parses every table key with `parseInt(k, 16)`, which means a
  decimal looking key silently becomes a different hash and the name never matches.
- 2026-11-29: the `names.json` written by the Rust side omits `createdAt`. The field is a
  timestamp, so no two runs produce the same bytes, and `scripts/sav-fixtures.ts` strips it
  from the golden for the same reason.
- 2026-11-29: the BYML writer in `scripts/sav-fixtures.ts` follows `src/gamedata/byml.ts`: a
  map entry is a 24 bit key index, a type byte and a 4 byte value slot, and that slot holds
  the value itself with no type prefix, so a string stores its table index, a `u32` stores all
  32 bits and a container stores its absolute offset. Map nodes are `4 + 8 * count` bytes and
  array nodes are `4 + align4(count) + 4 * count`.
- 2026-11-29: missing arguments mirror the TypeScript. `info`, `dump` and `diff` with no file
  argument reach `load` as the string `undefined` and print `File not found: undefined` before
  exiting 1, so the Rust side does the same instead of printing its own usage.
- 2026-11-29: `error-*.bin` parse errors and `names` against a romfs with no GameDataList are
  not in the T8 goldens. TypeScript crashes with a stack trace there while Rust returns one
  line and an exit code, and pinning the stack trace would pin Node's internals. The corpus
  carries no failing file, and no real romfs is read unattended.

- 2026-11-29: `crates/core/src/logic.rs` keeps the English player facing strings that
  `src/core/logic.ts` hardcodes, `still needed`, `Comes from ... whichever you do first` and
  `Master Sword (to travel to adult)`, as data the module returns. They are not locale keys
  yet. Moving them into the locale files is U11, and until then the Rust window shows the same
  English the TypeScript shows.
- 2026-11-29: `.gitignore` gains `!fixtures/logic/` for the same reason as the exemptions above. The T7 corpus is `mini.json`, 18 GameData files, `cases.json` and the TypeScript
  `answers.txt`, all committed.
- 2026-11-29: T7 added `scripts/logic-fixtures.ts`, `crates/core/tests/logic_golden.rs` and
  `crates/core/tests/easter_eggs.rs`. New files, which the plan allows, and all three carry no
  comments, like the T2 to T6 pairs.

- 2026-11-29: `.gitignore` gains `!fixtures/companion/` for the same reason as the six
  exemptions above. The T6 corpus is a synthetic companion file, a synthetic checklist and a
  synthetic mapping plus six GameData files and the TypeScript answers file, all committed.
- 2026-11-29: T6 put `CompanionData`, `Statue`, `Rematch` and `TimeKey` in `crates/core` rather
  than `crates/model`. They type one shipped JSON file the way `mapping.rs` types
  `save-mapping.json`, and nothing outside `core` reads them. The progress types the window
  draws stay in `model::companion`, and `extend_checklist` writes those.
- 2026-11-29: T6 added `scripts/companion-fixtures.ts` and
  `crates/core/tests/companion_golden.rs`. Both are new files, which the plan allows, and both
  carry no comments, like the T2 to T5 pairs.
- 2026-11-29: `crates/core` takes `gamedata` and `model` as path dependencies plus `serde` with
  `derive`, and `serde_json` as a dev-dependency for its golden test. The two path dependencies
  carry `version = "0.0.0"` because `deny.toml` denies wildcards, the same tax T4 paid.
- 2026-11-29: `.gitignore` gains `!fixtures/tracker/`. The T5 corpus is synthetic saves plus two
  synthetic checklists and the TypeScript answers file, all committed like the four exemptions
  above.
- 2026-11-29: `crates/gamedata` takes its first dependencies for T4: `serde` with `derive`,
  `serde_json` as a normal dependency because `saves.rs` reads launcher config files, and
  `model` as a path dependency. The path dependency also carries `version = "0.0.0"`, because
  `deny.toml` denies wildcards and cargo-deny counts a versionless path dependency as one:
  `cargo deny check` failed with `error[wildcard] found 1 wildcard dependency for crate
  'gamedata'` before the version was added. Nothing else in the workspace had an internal
  dependency yet, so this is the first crate to pay that tax.
- 2026-11-29: `.gitignore` gains `!fixtures/mapping/` and `!fixtures/saves/` for the same reason
  as the two exemptions above: both are goldens generated from the TypeScript side and both are
  committed. Save fixtures are `.bin` and their answers are `.txt`, so the `*.sav` guard still
  keeps every real save out of the repository.
- 2026-11-29: new `.gitattributes` with `fixtures/** -text`. The goldens are byte data, not
  source, and a Windows CI runner carries `core.autocrlf=true` in its system config, which
  turned every `.dump` and `.txt` golden into CRLF on checkout while the committed blob stayed
  LF. The Linux job passed and the Windows job failed on the same commit, which is exactly the
  invisible-difference class this rule removes.
- 2026-11-29: `.gitignore` narrowed from `fixtures/` to `fixtures/*` with `!fixtures/golden/`
  and `!fixtures/model/`. The plan commits both corpora, and the old rule would have dropped
  them from every clone and every CI run without a word. Saves, extracted game files and the
  rest of `fixtures/` stay ignored.
- 2026-11-29: T3 added `!fixtures/gamedata/` for the same reason: the parser goldens are
  committed `.bin` plus `.dump` pairs generated from the TS side. Fixture binaries are named
  `.bin`, never `.sav`, so the save guard above keeps its teeth.
- 2026-11-29: `crates/core` keeps its directory and package name but its library target is
  `htcore`. A dependency named `core` reaches every dependent as an `extern crate core` that
  shadows the sysroot crate, so `core::mem` stops resolving in any crate that depends on it.
  T1 reproduced that failure in a scratch workspace, then renamed only the library target,
  which keeps `cargo -p core` working and the tree as decision 7 wrote it.
- 2026-11-29: progress file widened after owner review. It now carries the goal, a Done log
  with one evidence line per ticked box, a Playtest section that says what the owner can run
  while the loop works, and an open queue that grows a box for every gap the goal needs.
  Commits are pushed to `origin/rust-port` every turn instead of once at the end, so the
  owner can pull and playtest mid-port. Decision 14 and the execution model follow.
- 2026-11-29: T14 removed from Phase 2 and folded into the Phase 6 Linux question. It
  contradicted decision 1 (Windows x64 only) and could never close on this machine, which
  would have left the checklist permanently short of complete.
- 2026-11-29: the unattended loop is `/loop`, not goal mode. Progress became a GFM checkbox
  list because the loop stops when the checklist is complete and the verify command passes;
  decision 14, the execution model and the tree line follow that format. Human-only exit
  checks no longer block a task; they move to the progress file's Owner verification
  section. The installed runtime refuses goal jobs, so nothing in this plan depends on
  `opencode_loop_goal_*` tools or `/loop-goal`.
- 2026-11-29: parity corpus policy fixed. No fixtures exist in this clone, so goldens come
  from a generated save corpus instead of the owner's saves.
- 2026-11-29: revision after owner review. Channels kept instead of dropped, so
  decisions 2, 3, 4, 5 and 10 reversed or narrowed; 15, 16 and 17 added for upstream sync
  and for serving the web bundle from Rust; Phase 6 added; Phase 5 reduced to the Windows
  path; tasks T0, T20, T21, T22 added; risks 4, 6 and 7 updated.
- 2026-11-29: initial plan, all decisions taken, task table published.
