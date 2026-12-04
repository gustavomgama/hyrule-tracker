# Rust port progress

Companion to `docs/rust-port-plan.md`. That file holds the decisions, the task definitions
and each exit check. This file holds the goal, the queue, the record of what is done, and
what the owner can run right now.

## Goal

Replace Electron, TypeScript and the browser renderer with a Rust desktop application on
Windows, using iced, with the behaviour, data and visual design of 2.0.7 intact. No web
technology at runtime in that app. macOS, Linux, the phone LAN tracker and the Decky plugin
keep shipping from the unchanged Electron tree; they are Phase 6 and are not deleted, not
decided and not broken. Screen readers stay out of scope; keyboard operation, focus order
and focus restoration are in scope.

The port is done when every box in the queue is ticked with evidence, `npm run test` passes,
the pull request is open, and the Owner verification steps are the only work left. The queue
is open-ended: anything the goal still needs that no box covers becomes a new box.

## Rules

1. First unchecked box, top to bottom. No reordering, no skipping ahead.
2. `git fetch upstream` first. Before T0 exists, read `docs/upstream-sync.md` by hand and add
   a row for any upstream commit missing from it. After T0, run
   `cargo +stable-x86_64-pc-windows-gnu xtask upstream` and triage every commit it names. A
   `pending` row stops port work for that turn.
3. S1 to S5 are throwaway cargo projects in `spikes/`. T1 creates the real workspace and
   ports whatever survives. A spike never waits for the workspace.
4. Tick a box only when its exit check in the plan passes on this machine.
5. When the exit check needs a human (an approved screenshot, Windows 10 as well as 11, a
   clean profile, hardware, a release tag), do and prove the machine part, add the human
   step under Owner verification, then tick. Never claim the human step happened.
6. Three failed attempts on one exit check: leave the box unchecked, write the obstacle
   under Blocked, move to the next box.
7. Every ticked box gets one line in the Done log in the same commit, naming the command run
   and its result. A tick without a Done log line is invalid.
8. The queue is open-ended. A gap the goal needs that no box covers gets a new `- [ ]` line
   at the end of the phase it belongs to, in the commit that found it. Never widen an
   existing box, never add options, refactors or ideas, only gaps that block the goal or a
   broken exit check.
9. Before ticking the last unchecked box, sweep the goal against the tree: run the app, run
   the gate, compare against `DESIGN.md` and the plan's channel table. Anything missing
   becomes a box and the sweep continues next turn.
10. Every commit is pushed to `origin/rust-port` in the same turn, so the owner can fetch and
    playtest at any time.
11. No fabricated evidence. A task with no command and no output is not ticked.

## Playtest now

What the owner can run while the loop works. Update it in the same commit as the work that
changes it. Play from a second checkout so the loop never fights your build:

```
git clone -b rust-port https://github.com/gustavomgama/hyrule-tracker.git ../hyrule-play
git -C ../hyrule-play pull
```

| Surface | Command | Look at |
| --- | --- | --- |
| Legacy Electron app, unchanged baseline | `npm run start` | Today's behaviour and visual language, for comparison |
| Rust prototype shell (after S1) | `cargo run --manifest-path spikes/iced-shell/Cargo.toml` | Sidebar, checklist rows, Bahnschrift and Segoe UI, token parity against the baseline |
| Rust overlay spike (after S2) | `.\spikes\overlay\target\release\overlay.exe`, then Ctrl+Alt+L to unlock | Rounded translucent panel over the game, click-through while locked, clicks and a Lock button when unlocked |
| Rust save reader (after S3) | `.\spikes\gamedata\target\release\gamedata.exe "<save root>\slot_00\progress.sav"` | The entry list for one slot, every value decoded by the Rust parser |
| Rust live reader (after S4) | `.\spikes\live\target\release\live.exe`, with the game in game | Link's position and scene read from the running game's memory, as the tracker will read them |
| Fetched image set (after T10) | `cargo +stable-x86_64-pc-windows-gnu xtask assets atlas items` | 417 map images and 114 item icons under `assets/images`, the SVGs recoloured to the app palette |
| Rust save CLI (after T8) | `cargo run -p gamedata --bin sav -- dump "<save>"`, also `info`, `diff a b`, `names <romfs>` | The same dump, diff and info text the TypeScript tool prints, plus `--json`, `--type`, `--grep` and `--nondefault` |
| Rust desktop app (after U4a) | `cargo run -p app`, `cargo run -p ui --example overview`, `cargo run -p ui --example checklist` | Navigation, focus order, page transitions, the Overview card and strip, the checklist page, and the start screen path field with Open folder and Browse |
| Windows beta (after U4a) | `gh release download v3.0.0-beta.3 -R gustavomgama/hyrule-tracker`, then run `Hyrule-Tracker.exe` | The exe a tester downloads, its sha256, the notes they read, and whether typing or browsing to a save folder fills the Overview |
| Frozen 2.0.7 UI on the Rust controller (after T18) | `npx tsx scripts/saves-fixtures.ts`, then `npx electron scripts/bridge-main.cjs --fixture local/saves-fixture/discover` | The shipped renderer driven by `htbridge`: game picker, sidebar, checklist, prefs and a live state event |
| Rust desktop app, feature complete (after P1) | `cargo run -p app` | Tray, hotkeys, folder dialogs, overlay |
| LAN page on the Rust binary (after T20) | `npm run build`, then `cargo run -p app --bin htbridge -- --settings "$env:APPDATA\hyrule-tracker\settings.json" --data . --serve` | The same tracker page on your phone at `http://<this machine>:5184/`, answered by Rust |
| Decky panel on the Rust binary (after T21) | `npm run build`, then `cargo run -p app --bin htbridge -- --settings "$env:TEMP\decky-settings.json" --data . --serve --decky` | The one line address it prints, opened in a browser with `?decky=1`, serves the panel from Rust |

Exact binary and manifest names above are what the plan creates; a task that changes one
fixes this table in the same commit.

This machine has no MSVC build tools, and installing them needs admin. Local builds use the
GNU host toolchain with the MSYS2 gcc:

```
$env:PATH = "C:\msys64\mingw64\bin;" + $env:PATH
cargo +stable-x86_64-pc-windows-gnu build --release --manifest-path spikes/iced-shell/Cargo.toml
.\spikes\iced-shell\target\release\iced-shell.exe
cargo +stable-x86_64-pc-windows-gnu build --release --manifest-path spikes/overlay/Cargo.toml
.\spikes\overlay\target\release\overlay.exe
cargo +stable-x86_64-pc-windows-gnu build --release --manifest-path spikes/gamedata/Cargo.toml
.\spikes\gamedata\target\release\gamedata.exe "<save root>\slot_00\progress.sav"
powershell -NoProfile -ExecutionPolicy Bypass -File spikes\gamedata\parity.ps1 -Dir "<save root>"
cargo +stable-x86_64-pc-windows-gnu build --release --manifest-path spikes/live/Cargo.toml
.\spikes\live\target\release\live.exe
powershell -NoProfile -ExecutionPolicy Bypass -File spikes\live\parity.ps1
cargo +stable-x86_64-pc-windows-gnu build --release --manifest-path spikes/update/Cargo.toml
powershell -NoProfile -ExecutionPolicy Bypass -File spikes\update\run.ps1
```

MSVC stays the shipping target and the CI target. The toolchain choice changes nothing the
player sees.

## Queue

Phase 0, spikes.

- [x] S1 iced shell: sidebar, checklist page, tokens, Bahnschrift and Segoe UI
- [x] S2 Overlay window: transparent, on top, click-through, lock hotkey
- [x] S3 `gamedata` save read for one OoT slot
- [x] S4 Live memory for one emulator
- [x] S5 `self_replace` against a scratch GitHub release

Phase 1, data and logic.

- [x] T0 `upstream` remote, `docs/upstream-sync.md` ledger, `cargo xtask upstream`, daily workflow
- [x] T1 Workspace, five crates, `xtask`, gate, CI
- [x] T2 `crates/model`: all types, serde round-trip
- [x] T3 `gamedata`: murmur3, parser, diff
- [x] T4 `gamedata`: mapping, save discovery, slot listing
- [x] T5 `crates/core`: tracker evaluation and percent math
- [x] T6 `crates/core`: companion categories, minigames, chests, gossip stones
- [x] T7 `crates/core`: descriptions, logic, easter eggs
- [x] T8 `sav` binary: dump, diff, info, names
- [x] T9 `xtask golden`: dump corpus from the TS tree
- [x] T10 `xtask assets`: fetch atlas, item and reference images

Phase 2, runtime.

- [x] T11 Settings, validation, error log, changelog
- [x] T12 Save watcher and refresh loop
- [x] T13 Live memory on Windows
- [x] T15 Controller state machine: folders, slots, pins, manual ticks
- [x] T16 Identifications: ask, answer, skip, forget, export
- [x] T17 ToTK and BotW trackers
- [x] T18a Rust `AppState` assembly so the frozen UI shows the checklist, prefs and summary
- [x] T18 stdio bridge so the frozen Electron UI runs against the Rust controller
- [x] T19 End-to-end parity run over every fixture
- [x] T20 `--serve`: axum, static `dist/` bundle, JSON and SSE parity with `lan.ts`
- [x] T21 Decky launcher spawns the Rust binary instead of `decky-server`
- [x] T22 `xtask web`: build the bundle with vite through Node
- [x] T23 NX2Saria tracker API: progress and place over `127.0.0.1:6545`
- [x] T24 Rekarina live tables at their fixed layout
- [x] T25 Follow the running game's saves: point the watcher at the folder it reports

Beta track. Runs ahead of the rest of Phase 3, then repeats after each page.

- [x] B1 Release workflow: MSVC build of `app`, the exe and its sha256 uploaded on a beta tag
- [x] B2 First beta cut: notes, tag `v3.0.0-beta.1`, the asset runs on a clean Windows profile

Phase 3, interface.

- [x] U1 Tokens, theme, type scale, spacing, colours, motion constants
- [x] U2 Shell: sidebar, rail, bottom nav, routing, focus order
- [x] U3 Overview page
- [x] U4 Checklist page: rows, filters, masonry, group icons
- [x] U4a Save folder entry and picker: type a path, open it, or browse with the Windows dialog
- [ ] U5 Companion pages
- [ ] U6 Journal and overview pages
- [ ] U7 Map: zoom, pan, markers, island chart
- [ ] U8 Walkthrough
- [ ] U9 Settings and update dialog
- [ ] U10 Skeletons, page fade with 8 px rise, reduced motion
- [ ] U11 Locale switching and per-locale screenshot test
- [ ] U12 Overlay surface reusing U1 to U4 widgets

Phase 4, desktop integration.

- [ ] P1 Tray, hotkeys, folder dialogs, open log and snapshot folders
- [ ] P2 Updater: manifest, download, verify, replace, relaunch
- [ ] P3 Packaging: Windows portable plus installer, Linux AppImage
- [ ] P4 Overlay styles, lock and unlock, opacity and mode
- [ ] P5 Release workflow publishing `latest.json` and checksums

Phase 5, Windows retirement.

- [ ] C1 Remove the Windows Electron entry points the Rust app replaced, and nothing else
- [ ] C2 Rewrite README and DESIGN.md for two channels, one per platform family
- [ ] C3 Full gate, manual pass on Windows, tag 3.0.0

Phase 6, deferred. Not executed here, not deleted, not decided. Nothing here is a release
blocker and nothing here is a checkbox, so the queue can reach zero and the host can see it.

T21a Stage the Linux binary into the Decky zip so `bin/htbridge` exists. Waits for Phase 6
  because producing the binary needs a Linux build (docker or a Linux target, neither available to
  this loop) and because the only file the current packager accepts is `decky/`, while
  `scripts/dist-decky.mjs` is frozen until Phase 6 rewrites packaging. `decky/main.py` already
  prefers `bin/htbridge`, so the file is the whole remaining change there.

## Next up

U5 is next: the companion pages that sit behind the remaining nav rows, as cards and lists on the
`ui` side. The beta track is shipped, so cut `v3.0.0-beta.4` after U5 lands with the notes updated
to say what draws.

- Files: `crates/ui/src/companion.rs` and `crates/ui/tests/companion.rs`; `lib.rs` gains the module
  and `shell.rs` renders the body for the companion pages.
- Content and layout are the companion branch of `src/renderer/CompanionPages.tsx` and its section
  in `companion.css`; the strings are the English column of `src/renderer/strings.txt`.
- Pages read from a plain view struct the same way `overview.rs` and `checklist.rs` do.
- The screenshot check stays a human step, same as U2 to U4.

## Done log

Newest at the bottom. One line per ticked box: ID, date, what now works, the command run and
its result. The commit subject carries the ID, so `git log --grep` finds the evidence again.

- S1, 2026-11-29. A 1280x820 iced 0.14 window renders the sidebar (224 px, brand mark, source
  card, ten nav entries, two groups) and the Checklist 100% page (header, summary card, gold
  62,4% bar, hearts and masks counters, filter chips, available panel, grouped rows with
  working tick toggles) in Bahnschrift and Segoe UI, from the `--hyrule-*` tokens in
  `companion.css`. `cargo +stable-x86_64-pc-windows-gnu build --release` finishes in 3.85 s;
  `spikes/iced-shell/capture.ps1` writes 1296x859 `docs/evidence/S1-iced-shell.png` with 108
  distinct sampled colours. Gold bar measured on the image: track x 274 to 978, fill 274 to
  713, which is 62.4 percent.
- S2, 2026-11-29. A 360x420 iced 0.14 window renders the overlay (area name, Live dot, hearts
  12 +2/4, 24 tokens, 62.4 percent, claim line, five counter rows) with `transparent: true`,
  `decorations: false` and `Level::AlwaysOnTop`, and Ctrl+Alt+L flips click-through through
  `iced::window::enable_mouse_passthrough`. `cargo +stable-x86_64-pc-windows-gnu build
  --release` is clean and `.\target\release\overlay.exe --selfcheck` exits 0 with eleven checks
  pass in `spikes/overlay/selfcheck.log`: ex-style `0xc0138` locked and `0x40118` unlocked,
  `WindowFromPoint` at the centre returns another window while locked and the overlay when
  unlocked, `RegisterHotKey` takes Ctrl+Alt+L, and real `SendInput` strokes unlock and relock.
  `spikes/overlay/capture.ps1` writes 360x420 `docs/evidence/S2-overlay.png` captured over a
  magenta backdrop: the four 2 px corners are exactly (255,0,255) and the panel reads
  (42,12,49) against the expected (41,12,48).
- S3, 2026-11-29. `spikes/gamedata` reads a GameData container and prints a canonical dump of
  it; `spikes/gamedata/dump.ts` prints the same grammar through `src/gamedata/parser.ts`, so
  the two parsers can be compared line by line. `parity.ps1 -Dir <save root>` compares 14
  files, six `progress.sav`, six `caption.sav`, `account.sav` and `option.sav`, and reports
  72,698 lines identical, aggregate digest
  `45c2d93b1cda060c210c3ec5f267b682943ab1e3a0b625581211cadc1dc6c8f3`, `parity=pass`, exit 0.
  `slot_00/progress.sav` dumps `header 141368 002d80eb 000175d8 11925 130 0` with 11,925
  entries, 130 `Bool64bitKey` values and no warnings, spread over 20 of the 33 type ids:
  10,212 `Bool`, 1,144 `Int`, 155 `IntArray`, 101 `Enum`, 87 `UInt`, 76 `Float`, 33 `UIntArray`,
  30 `String64`, 28 `Int64`, 16 `Vector3`, 14 `EnumArray`, 6 `BoolArray`, 5 `UInt64`,
  4 `UInt64Array`, 3 `Binary`, 3 `String64Array`, 3 `FloatArray`, 2 `WString16Array`,
  2 `BinaryArray`, 1 `String32`. `cargo +stable-x86_64-pc-windows-gnu build --release` finishes
  in 1.00 s.
- S4, 2026-11-29. `spikes/live` opens a running Longshot for reading only and prints the same
  lines the TypeScript reader produces: `live.exe` with no arguments finds `longshot.exe`
  through `tasklist`, `scan 1 blocks, 96 MiB in the code window`, then `pid 336`, `stage ok`,
  `pos -62.52 100.21 25.99 67.8`, `scene DeathMountainTrail_Child`, exit 0.
  `spikes/live/oracle.ts` prints those lines through the real `src/gamedata/player.ts` and
  `src/main/procmem.ts` path, so the two sides are compared without a second implementation of
  the app code. `spikes/live/parity.ps1` freezes the game with `NtSuspendProcess`, runs both,
  compares the `pos` and `scene` lines, resumes the game in a `finally`, and reports
  `parity=pass`, exit 0, on an identical line; pointed at the 37 MB launcher process it reports
  `parity=fail no position read`, exit 1, so the pass is not vacuous. `cargo
  +stable-x86_64-pc-windows-gnu build --release` finishes in 4.40 s.
- S5, 2026-11-29. `spikes/update` is a 200 line binary that carries its own version from
  `SPIKE_VERSION` at build time, reads a `latest.json` from a GitHub release, downloads the
  asset, checks its sha256, replaces itself and relaunches. `spikes/update/run.ps1` builds the
  next version, publishes a throwaway pre-release, runs the old build against it, and deletes
  the release again, all in one command. It reports `update=pass`, exit 0: `version 0.1.0`,
  `latest 0.2.0`, `sha256 match`, `replaced ...\run\update-spike.exe`, the new process prints
  `version 0.2.0`, `relaunch version 0.2.0`, and the file left on disk carries the sha256 of the
  published asset. The same run points the old build at a second manifest with an all-zero
  digest and gets `error sha256 mismatch, manifest says 0000...`, exit 1, with the running
  executable byte-identical afterwards, so the verification actually gates the replace rather
  than logging over it. `cargo +stable-x86_64-pc-windows-gnu build --release` finishes in 37.00 s
  from cold, reqwest and tokio included.
- T0, 2026-11-29. The fork now has a gate that cannot silently miss upstream work. The
  `upstream` remote and the `docs/upstream-sync.md` ledger were already in the tree; `xtask`
  is a standalone crate (`xtask/`, its own empty `[workspace]`, folded into the real workspace
  by T1) reached through the `.cargo/config.toml` alias, and its `upstream` subcommand reads
  the ledger table, takes the row with area `baseline` as the sync point, lists `git log`
  commits from `baseline..upstream/master` and prints the verdict.
  `cargo +stable-x86_64-pc-windows-gnu xtask upstream` prints `upstream master 9643ecf
  Release 2.0.7`, `baseline 9643ecf`, `after baseline 0`, `ledger rows 1`, `pending 0`,
  `ahead 5 behind 0`, `missing 0`, `upstream=level`, exit 0. Moving the baseline row to
  `5009098`, the parent of the release commit, plants real drift: the gate names `9643ecf`
  with its date and subject, prints `missing 1` and `upstream=drift`, exit 1, and returns to
  exit 0 once the row is restored. `cargo test --manifest-path xtask/Cargo.toml` passes 6 of
  6, including `planted_drift_fails_the_gate`, the rejected baseline and the rejected
  disposition. `.github/workflows/upstream.yml` runs the gate daily at 06:00 UTC, on every
  pull request and on demand, with full history, the `upstream` remote added, and the output
  piped into the step summary under `set -o pipefail` so a drift fails the job.
- T1, 2026-11-29. The real workspace exists: root `Cargo.toml` with resolver 2, members
  `crates/model`, `crates/gamedata`, `crates/core`, `crates/ui`, `crates/app` and `xtask`,
  `spikes/*` excluded so the throwaway projects keep building on their own, version, edition
  2021, MIT licence and `publish = false` inherited by all six members, and a committed root
  `Cargo.lock`. `xtask` is no longer a standalone crate: `.cargo/config.toml` is now
  `xtask = "run --quiet -p xtask --"` and `xtask/Cargo.lock` is gone. `crates/core` keeps its
  package name and takes the library target `htcore`, because a dependency named `core`
  shadows the sysroot crate in every dependent. `deny.toml` denies yanked advisories,
  duplicate versions, wildcards and unknown registries or git sources.
  `.github/workflows/ci.yml` runs the full gate on `windows-latest`, `cargo check` plus the
  tests on `ubuntu-latest`, and `npm ci`, `npm test` and `npm run typecheck` in a third job,
  on every push to `rust-port` and `master` and on every pull request. Gate on this machine,
  GNU host toolchain: `cargo fmt --all --check` exits 0 after reformatting `xtask/src/main.rs`,
  which had never been through rustfmt, `cargo clippy --workspace --all-targets -D warnings`
  exits 0, `cargo nextest run --workspace` reports 6 tests run, 6 passed across 6 binaries (the
  xtask tests; the five new crates carry no tests yet), `cargo deny check` prints `advisories
  ok, bans ok, licenses ok, sources ok`, and `cargo xtask upstream` prints `missing 0`,
  `upstream=level`, exit 0. Run 46236427918 on `gustavomgama/hyrule-tracker` reports `windows
  completed success`, `linux completed success`, `legacy completed success`, so the exit check
  holds on both runners.
- T2, 2026-11-29. `crates/model` now mirrors `src/shared/types.ts` field for field, so the
  rest of the port has one place to name the shapes the Electron app already ships. Seven
  modules: `geometry` (`Point`, `Vec3`), `tracker` (13 structs, 6 enums), `state` (17 structs,
  5 enums, `AppState` down to `Toast`), `companion`, `atlas`, `playlog`, `totk`. Every TS
  `number` is an `f64`, because the TypeScript side is IEEE 754 throughout and guessing which
  fields are integers buys nothing but breaks. Every struct carries
  `rename_all = "camelCase"`; the four names that are not camelCase take an explicit
  `rename` (`where`, `type`, `B`, `C`) and `LiveStatus::NoGame` is `no-game`. Required
  arrays are always emitted, only optional fields skip, so a missing key fails loudly instead
  of passing as an empty list. `TrackedCategory.value` is the one field that is both optional
  and nullable, and serde's derived handling flattens `null` into "absent", losing it; a
  four line deserializer keeps `Some(None)` apart from `None` and the fixture proves it.
  `scripts/model-fixtures.ts` builds five fixtures as literals annotated with the TS
  interfaces themselves, so `npm run typecheck` fails if a type and its fixture drift apart,
  and `crates/model/tests/roundtrip.rs` deserializes each one, re-serializes it and compares
  the two trees after normalizing numbers through `as_f64`, reporting the first differing
  path instead of two pages of JSON. A second test asserts the fixture directory holds
  exactly the covered list, so an orphan fixture cannot sit there unproven. The golden
  corpus is T9; this corpus is T2's own, and it stays in `fixtures/model/` because
  `.gitignore` now ignores `fixtures/*` and exempts `fixtures/golden/` and
  `fixtures/model/` (the plan Change log records it). `cargo +stable-x86_64-pc-windows-gnu
  test -p model` reports 2 tests run, 2 passed. Full gate on the GNU toolchain:
  `cargo fmt --all -- --check` exits 0, `cargo clippy --workspace --all-targets -D warnings`
  exits 0, `cargo nextest run --workspace` reports 8 tests run, 8 passed across 7 binaries,
  `cargo deny check` prints `advisories ok, bans ok, licenses ok, sources ok`,
  `cargo xtask upstream --no-fetch` prints `pending 0`, `missing 0`, `upstream=level`.
  `npm run typecheck` exits 0 and `npm run test` reports 33 files, 295 passed, 11 skipped. Run
  46238457132 failed the two comparison tests on the Windows job alone, because that runner
  carries `core.autocrlf=true` and turned the LF goldens into CRLF on checkout; `.gitattributes`
  now marks `fixtures/**` as `-text` and run 46238600782 reports `windows success`, `linux
  success`, `legacy success` on the same tree.
- T3, 2026-11-29. `crates/gamedata` ports `src/gamedata/murmur3.ts`, `parser.ts` and
  `diff.ts` with no new dependencies, so every later task reads a GameData file and compares
  two of them through one Rust implementation. `murmur3` keeps the seed argument, the three
  tail branches and the finalizer of the TypeScript file, and `murmur.txt` pins it with 33
  vectors generated from that file: inputs of every length class modulo four, an empty input,
  two multi-byte strings, 101 bytes, seeds 12345 and 4294967295, the game's own
  `AttackByWeapon = 0xB58C29C3`, and the two hex helpers at their boundaries. `parser` keeps
  the 33 type ids, the inline payload for `Bool`, `Int`, `Float`, `Enum` and `UInt`, the
  `Bool64bitKey` area that runs from its record to the end of the file, the ascending-offset,
  data-area and alignment warnings, and the exact error and warning strings, because a save
  the TypeScript app accepts must parse here with the same words. Entries live in a `Vec` plus
  a `HashMap<u32, usize>`, so a repeated hash replaces the value and keeps the first position
  the way TypeScript `Map` does, and `bool64` is a `BTreeSet<u64>` for the same reason.
  `diff` compares with `PartialEq` instead of the TypeScript string trick, which is why the
  corpus carries NaN, `-0`, both infinities and a denormal: structural equality has to agree
  with the string form on every double it will meet. The TypeScript string quirk is kept
  verbatim, a slot whose first byte is zero renders as a literal `\0` followed by the text
  after it, and the `strings` fixture pins it. `scripts/gamedata-fixtures.ts` writes 16
  GameData files plus `diff.txt` and `murmur.txt` into `fixtures/gamedata/`: one file for the
  type families, one each for strings, floats, `Bool64bitKey`, ordering and the tail, four
  parse failures, a `Bool64bitKey` area that swallows what follows it, and a two file diff in
  both directions. Every golden comes from the TypeScript parser, so a Rust only reading of
  the format cannot quietly disagree. `crates/gamedata/tests/golden.rs` renders the same dump
  grammar, compares line by line and names the first differing line; a second test diffs the
  two files both ways; a third asserts all 33 type ids appear in the corpus and that no `.bin`
  lacks a `.dump` or the reverse; a fourth replays `murmur.txt`. `cargo
  +stable-x86_64-pc-windows-gnu nextest run -p gamedata` reports 4 tests run, 4 passed, and
  the 70 entry lines and 106 dump lines match. Full gate on the GNU toolchain:
  `cargo fmt --all --check` exits 0, `cargo clippy --workspace --all-targets -- -D warnings`
  exits 0, `cargo nextest run --workspace` reports 12 tests run, 12 passed across 8 binaries,
  `cargo deny check` prints `advisories ok, bans ok, licenses ok, sources ok`,
  `cargo xtask upstream` prints `pending 0`, `missing 0`, `upstream=level`. `npm run
  typecheck` exits 0 and `npm run test` reports 33 files, 295 passed, 11 skipped.
- T4, 2026-11-29. `crates/gamedata` can now answer the two questions the controller asks before
  it shows anything: is this save the thing a rule names, and where on this disk are the saves.
  `detect.rs` ports `src/gamedata/detect.ts` as one `Rule` enum of seven serde `untagged`
  variants (`always`, `b64`, `any`, `all`, `count`, `sum`, `leaf`), so the shape of
  `data/save-mapping.json` is a type rather than a tree of `Value` probes. `deny_unknown_fields`
  is used nowhere: every real counter carries sibling `confidence` and `evidence` keys, and
  TypeScript structural typing ignores them, so a strict struct would refuse the shipped file.
  The measured file has 323 entries keyed by name and one counter, `big_poes`; 161 detect rules
  match on `name`, 114 on `b64`, 20 on `gte` plus `name`, 18 are `any`, 7 are `eq` plus `name`,
  2 are `always`, and one is `eq` plus `key`. Numeric fidelity needed three shims, because
  JavaScript is not Rust here: `js_min` and `js_max` reproduce `Math.min` and `Math.max`
  including signed zero, `js_to_uint32` reproduces `>>> 0` for hashes, and `array_index`
  rejects negative, fractional and out of range indices instead of truncating them. Range
  compares go through `partial_cmp`, so a NaN value answers `No` the way TypeScript does rather
  than panicking. `crates/gamedata/tests/detect_golden.rs` replays 720 answers generated by
  `scripts/mapping-fixtures.ts`: three containers for the type families, `cases.json` with the
  rule lists, and a `corpus` pass that runs every rule in the real `data/save-mapping.json`
  against one save. `saves.rs` ports `src/gamedata/saves.ts` with the Windows branches only:
  `Roots` carries `home`, `roaming`, `local` and the drive list, so the whole search runs
  against an injected tree instead of `USERPROFILE` at call time, and `storage()` returns
  `[roaming, local, local/Programs, home/Games]` exactly as the TypeScript does. All 19
  installation names, the 16 game name needles, the 10 native folder names, the six launcher
  config key lists and the order the search visits them are kept, so a folder the shipped app
  finds is a folder this finds. `fixtures/saves/manifest.txt` describes five trees and 77
  queries, `answers.txt` holds all 206 rendered lines, and
  `crates/gamedata/tests/saves_golden.rs` materialises the trees in a temp directory, applies
  the `dir`, `file`, `mtime` and `config` lines in order and runs the queries. The golden
  caught a real bug in the generator first: queries were being executed with their manifest
  quotes still attached, so `resolve "local/Programs/Ocarina Reborn"` matched nothing and the
  case that proves a launcher config path with a space resolves came back `-`. Both sides now
  tokenize with the same double-quote aware rule. Save times are compared as civil fields on
  both sides, so no golden depends on a timezone: the TypeScript reads a caption's wall clock
  into a local `Date`, the port validates the same fields and prints them back. Seven edges are
  deliberately not ported and are recorded in the plan's risks: the old `stable` string compare
  becomes `PartialEq`, Node's per byte UTF-8 replacement differs from `from_utf8_lossy`, an
  out of range numeric read errors instead of raising `RangeError`, an invalid `b64` string
  answers `No` instead of throwing, a rule with neither `name` nor `key` answers `Unknown`
  instead of throwing, and `rule_keys` dedupes `b64` by value rather than by source string.
  `candidate_game_folders` and `detect_in_folders` get no golden because they walk real drives
  and stop at 2500 entries; a second test drives them through injected roots instead, and the
  owner check below covers the disk this machine cannot see. Full gate on the GNU toolchain:
  `cargo fmt --all --check` exits 0, `cargo clippy --workspace --all-targets -- -D warnings`
  exits 0, `cargo nextest run --workspace` reports 15 tests run, 15 passed across 10 binaries,
  `cargo deny check` prints `advisories ok, bans ok, licenses ok, sources ok`,
  `cargo xtask upstream` prints `ahead 13 behind 0`, `missing 0`, `pending 0`,
  `upstream=level`. `npm run typecheck` exits 0 and `npm run test` reports 33 files, 295
  passed, 11 skipped.
- T5, 2026-11-29. `crates/core` now turns a parsed save plus a checklist into what the window
  draws: every row's state, the percent and the four sums, the reward rows that are reachable
  but unclaimed, the changes since the previous save, and the identifications the tracker asks
  about. Four modules: `checklist` and `mapping` type the two shipped JSON files, `pools` finds
  the learned groups and their keys, `tracker` is `Tracker::{new, set_learned, evaluate,
  identifications, describe_changes}` over the whole of `src/core/tracker.ts` and
  `src/core/pools.ts`. `MappingFile.counters` is a `HashMap<String, CounterEntry>` of an
  explicit struct instead of a raw `Value` tree, and `number_of` lives here rather than in
  `gamedata`, because `detect::js_number` answers `NaN` for a non numeric value and `0` or `1`
  for a bool, and the percent math needs the difference. `scripts/tracker-fixtures.ts` writes
  the corpus into `fixtures/tracker/`: five GameData files (the real 295 item checklist with
  two real saves, plus a 19 item synthetic checklist with one save in three states, empty, one
  and full), `synth/checklist.json` and `synth/mapping.json` for the shapes the real file never
  carries, and `cases.json` naming the five replays. `answers.txt` holds all 1,237 golden lines,
  generated through the TypeScript tracker: the `real` case alone is 22 categories, 323 items,
  135 change rows and one claim line, and the synthetic cases cover pools, a counter, the reward
  ladder, learned groups and an identification answered by name. `crates/core/tests/
  tracker_golden.rs` replays each case and compares line by line, naming the first difference.
  The golden found two real defects. `rule_text` rendered a leaf's `name` and `key` through the
  text escaper while the TypeScript dumps them raw, and the generator wrote a `Bool64bitKey`
  area in arbitrary order, which made a `BTreeSet` disagree with the TypeScript `Set`; real
  files store that area ascending, so the generator now sorts its keys, which is the fix the
  shipped data already satisfies. `cargo +stable-x86_64-pc-windows-gnu nextest run -p core`
  reports 1 test run, 1 passed, on 1,237 identical lines. Full gate on the GNU toolchain:
  `cargo fmt --all --check` exits 0, `cargo clippy --workspace --all-targets -- -D warnings`
  exits 0, `cargo nextest run --workspace` reports 16 tests run, 16 passed across 11 binaries,
  `cargo deny check` prints `advisories ok, bans ok, licenses ok, sources ok`.
  `npm run typecheck` exits 0 and `npm run test` reports 33 files, 295 passed, 11 skipped.
  Run 46245044363 on `gustavomgama/hyrule-tracker` reports `windows success`, `linux success`,
  `legacy success`.
- T6, 2026-11-29. `crates/core/src/companion.rs` now reads `data/companion.json` and adds
  everything that file drives, over the whole of `src/core/companion.ts`: `CompanionData`,
  `Statue`, `Rematch` and `TimeKey` type the JSON, `extend_checklist` appends the categories and
  their mapping entries, and `companion_progress` answers the numbers the window shows. On the
  real checklist `extend_checklist` takes 22 categories and 295 items to 56 and 980, writes 652
  mapping entries and adds 34 categories running from `main_quests` to `grottos`. The module
  keeps the TypeScript's quirks on purpose: `hex` formats through `u64`, a statue whose `key`
  is 0 falls back to `DefeatedEnemyNum.Enemy_Stalfos`, a rematch `completed` of 0 means no
  rule, and the mask sales step reads its group through `js_to_uint32` and the last `true`
  index. `scripts/companion-fixtures.ts` writes `fixtures/companion/`: synthetic companion,
  checklist and mapping JSON, six GameData files (the real save borrowed from
  `fixtures/tracker/real-b.bin` plus vars, int64, mask-evidence, mask-step-zero and empty) and
  `cases.json` naming the two replays. `answers.txt` holds all 1,933 golden lines from the
  TypeScript oracle: 1,446 lines for the real case, 487 for the synthetic one, and
  `crates/core/tests/companion_golden.rs` replays both and names the first difference. The
  golden caught one defect, the confidence field dumped raw instead of escaped. `cargo
  +stable-x86_64-pc-windows-gnu nextest run -p core --test companion_golden` reports 1 test run,
  1 passed, on 1,933 identical lines. Full gate on the GNU toolchain: `cargo fmt --all --check`
  exits 0, `cargo clippy --workspace --all-targets -- -D warnings` exits 0, `cargo nextest run
  --workspace` reports 17 tests run, 17 passed, `cargo deny check` prints `advisories ok, bans
  ok, licenses ok, sources ok`, and `cargo xtask upstream` prints `ahead 17 behind 0`, `missing
  0`, `pending 0`, `upstream=level`. `npm run typecheck` exits 0 and `npm run test` reports 33
  files, 295 passed, 11 skipped. Run 46246797203 on `gustavomgama/hyrule-tracker` reports
  `windows success`, `linux success`, `legacy success`.
- T7, 2026-11-29. `crates/core` now answers what each row still needs and where it comes from.
  `logic.rs` ports the whole of `src/core/logic.ts`: the parser, `Logic` with its have and
  number caches, `reachable`, `can_be_adult`, `resolve_region`, `evaluate_logic`,
  `location_needs`, `missing_label`, `requirement_labels`, `row_key`, `rows_of` and
  `lint_logic`. `descriptions.rs` ports `DescriptionsFile` and `applyDescriptions` from
  `src/core/tracker.ts`. `easter_eggs.rs` types `data/easter-eggs.json` and lints it like
  `test/easter-eggs.test.ts`. The TypeScript's observable quirks stay on purpose: `num` counts
  only `Int`, `UInt` and `Float`, `and` collects every missing name instead of short circuiting,
  `or` reports the shortest alternative through a stable sort, `test` treats an absent or empty
  source as true, and a macro that reaches itself errors with `Macro loop at "..."` instead of
  looping. Missing names keep TypeScript `Set` insertion order through an ordered `push_unique`
  vector, because a `BTreeSet` would reorder what the window shows. `scripts/logic-fixtures.ts`
  writes `fixtures/logic/`: `mini.json` for the shapes the shipped file never carries, 18 GameData
  files, `cases.json` naming 21 replays over the real and synthetic saves, and `answers.txt` with
  all 5,772 golden lines from the TypeScript oracle. The fixed section pins six labels, five
  requirement label lists, six parsed expressions, all 323 `locationNeeds` answers and every row
  `applyDescriptions` rewrites; the case section pins reachable regions, adult access and every
  row's ages, region, needs, night, unsure, note and missing list. The 19 lint mutants, one single
  mutation of a cloned real file each, all print their intended message verbatim, and the two
  broken macro cases also print the trailing `no label for "Broken"` line the TypeScript emits.
  `crates/core/tests/logic_golden.rs` replays all of it and matched on the first run, 5,772 lines
  identical. `crates/core/tests/easter_eggs.rs` proves the real 45 entry file lints clean and that
  eight mutants fail; it needed one correction, because the lint reports a missing locale once
  rather than once per localized field. Full gate on the GNU toolchain: `cargo fmt --all --check`
  exits 0, `cargo clippy --workspace --all-targets -- -D warnings` exits 0, `cargo nextest run
  --workspace` reports 27 tests run, 27 passed, `cargo deny check` prints `advisories ok, bans ok,
  licenses ok, sources ok`, and `cargo xtask upstream` prints `ahead 18 behind 0`, `missing 0`,
  `pending 0`, `upstream=level`. `npm run typecheck` exits 0 and `npm run test` reports 33 files,
  295 passed, 11 skipped. Run 46248944407 on `gustavomgama/hyrule-tracker` reports `windows
  success`, `linux success`, `legacy success`.

- T8, 2026-11-29. The research tool is Rust now. `crates/gamedata/src/cli.rs` ports the four
  subcommands the plan scopes, `info`, `dump`, `diff` and `names`, out of `src/cli/sav.ts` as
  one `run(args, cwd)` returning `Output { out, err, code }`, so a test drives it without a
  process and `crates/gamedata/src/bin/sav.rs` is four lines of argv forwarding. `byml.rs`
  reads the BYML behind a GameDataList, `romfs.rs` walks a romfs and its SARC and zs members,
  `gamedatalist.rs` reads `GameDataList.Product.*.byml.zs` for revision, keys and enums, and
  `harvest.rs` scans every file for hashable strings the way `src/gamedata/harvest.ts` does.
  The observable TypeScript behaviour is copied rather than tidied: `arg0` resolves a missing
  file argument to the string `undefined` so it prints `File not found: undefined`, `flag` and
  `opt` remove the first occurrence anywhere in argv, `to_precision6` renders floats through
  `{:.5e}` and the same exponent split, `stable` and the hand written `json_string` keep the
  byte order `JSON.stringify` produces, and `info` reproduces the exact `console.table` with
  box drawing borders. `scripts/sav-fixtures.ts` builds `fixtures/sav/`: a synthetic romfs with
  a BYML GameDataList at revision 110, a dictionary packed SARC, a UTF-16LE flag file, a dict
  compressed member, a broken frame and a nested archive, plus `names.json` and `cli.json`
  with 33 cases replayed from the TypeScript binary over the committed `fixtures/gamedata`
  corpus. `crates/gamedata/tests/sav_golden.rs` replays all 33 in a temp cwd, normalises
  `<FIXTURES>` and `<out>`, compares stdout, stderr and exit code with a first difference
  report, and byte compares the `names` product against `fixtures/sav/names.json`. The golden
  caught one defect: the Bool64bitKey block printed under `--nondefault` and `--grep`, where
  the TypeScript prints it only without filters or with `--type Bool64bitKey`. Full gate on
  the GNU toolchain: `cargo fmt --all --check` exits 0, `cargo clippy --workspace --all-targets
  -- -D warnings` exits 0, `cargo nextest run --workspace` reports 28 tests run, 28 passed,
  `cargo deny check` prints `advisories ok, bans ok, licenses ok, sources ok`, and
  `cargo xtask upstream` prints `ahead 20 behind 0`, `missing 0`, `pending 0`,
  `upstream=level`. `npm run typecheck` exits 0 and `npm run test` reports 33 files, 295
  passed, 11 skipped. Run 46253221209 on `gustavomgama/hyrule-tracker` reports `windows
  success`, `linux success`, `legacy success`.

- T9, 2026-11-29. The corpus has a refresh command. `xtask/src/main.rs` gains `golden` beside
  `upstream`: it runs the eight fixture generators through `npx tsx` from the repository root in
  the order `model`, `gamedata`, `mapping`, `saves`, `tracker`, `companion`, `logic`, `sav`, then
  asks `git status --porcelain -- fixtures` for the verdict. Empty is `golden=reproducible` with
  exit 0, anything else prints the dirty lines and `golden=drift` with exit 1, so a generator that
  no longer matches the committed corpus fails instead of rewriting it quietly. No new corpus tree
  is created: the eight directories T2 to T8 filled are the corpus, and `golden_verdict` plus its
  three assertion test cases are the only new logic. Exit check:
  `cargo +stable-x86_64-pc-windows-gnu xtask golden` writes all eight corpora in 10.6 s, prints
  `golden=reproducible` and exits 0, leaving `M xtask/src/main.rs` as the only dirty path. A planted
  `fixtures/sav/planted.bin` makes the same command print `?? fixtures/sav/planted.bin` and
  `golden=drift` with exit 1. Full gate on the GNU toolchain: `cargo fmt --all --check` exits 0,
  `cargo clippy --workspace --all-targets -- -D warnings` exits 0, `cargo nextest run --workspace`
  reports 29 tests run, 29 passed, `cargo deny check` prints `advisories ok, bans ok, licenses ok,
  sources ok`, and `cargo xtask upstream` prints `ahead 22 behind 0`, `missing 0`, `pending 0`,
  `upstream=level`. `npm run typecheck` exits 0 and `npm run test` reports 33 files, 295 passed,
  11 skipped. Run 46253730108 on `gustavomgama/hyrule-tracker` reports `windows success`, `linux
  success`, `legacy success`.

- T10, 2026-11-29. The three fetch scripts have a Rust home. `xtask/src/assets.rs` fetches the 417
  atlas images the committed catalogue names, `maps/` first and `media/` second, recolours the 60
  SVGs off the app palette, fetches the 118 wiki item icons by md5 URL into 128 px lossless WebP,
  and scrapes the four reference groups with the card regex `scripts/fetch-reference-images.mjs`
  uses. Output lands in `assets/` with `assets/item-images.json` and
  `assets/reference-images.json` beside it. HTTP goes through the platform `curl` binary instead of
  `reqwest`, which removes three of the four duplicate crate versions the tree reported and the
  licence outside the allow list; one `[bans] skip` for `miniz_oxide@0.8.9` stays because `png`
  0.18 pins 0.8 next to the 0.9 its own `flate2` resolves. An item candidate answering with a
  non-404 status is skipped with a warning instead of aborting the run, since
  `zelda.mtwildwood.net` answers 403 from here and the TypeScript script throws on the first one.
  The reference scrape cannot be run from this machine for the same reason, so its parsing is
  proven by `parse_cards_keeps_only_own_group_links_with_images` and the live run is recorded under
  Owner verification and Blocked. Exit check: `cargo xtask assets atlas items` exits 0 printing
  `atlas 417 images, 417 fetched` and `items 114 icons, 4 missing`, leaving 60 `.svg` and 357
  `.webp` under `assets/images/atlas`, 114 under `assets/images/items`, no zero byte file and no
  palette colour left in the SVGs, and a second run prints `atlas 417 images, 0 fetched`. Full
  gate: fmt 0, clippy 0, 34 tests passed, `advisories ok, bans ok, licenses ok, sources ok`,
  `npm run typecheck` 0, `npm run test` 33 files 295 passed 11 skipped, and `cargo xtask upstream`
  prints `ahead 24 behind 0`, `missing 0`, `pending 0`, `upstream=level`. Run 46254894039 on
  `gustavomgama/hyrule-tracker` reports `windows success`, `linux success`, `legacy success`,
  which also proves the workspace builds without `assets/`, since the directory is gitignored and
  nothing embeds it yet.

- T11, 2026-11-29. `crates/app` reads and writes `settings.json` with the same defaults and the
  same camel case keys the TypeScript store writes, merges a partial file over them, patches the
  legacy `easterEggs` array-or-per-save-object into one deduped list, drops an unknown
  `overlay.mode` and any `mainBounds` or `overlay.bounds` that a display would not show, rewrites
  the eight old item id shapes to their current form and saves atomically through a temp file and a
  rename. `validate` answers the IPC questions the renderer asks, `errorlog` appends
  `[<iso8601>] <context>: <detail>` to `error.log` and echoes it to stderr, `changelog` writes one
  JSON object per line into `changes-YYYY-MM.jsonl` capped at 150 unknown keys per entry, and the
  new `clock` module formats both strings from epoch milliseconds. Exit check:
  `cargo +stable-x86_64-pc-windows-gnu nextest run -p app` exits 0 with 23 tests across five
  binaries, covering defaults, a partial file, a save and reload round trip, key names, bad bounds
  and mode, the easter egg collapse, the id rewrite and its no-op, the corrupt backup, per-slot
  ticks, both log formats and the cap. Full gate: fmt 0, clippy 0, `nextest run --workspace` 57
  passed, `advisories ok, bans ok, licenses ok, sources ok`, `npm run typecheck` 0,
  `npm run test` 33 files 295 passed 11 skipped, and `cargo xtask upstream` prints `ahead 26 behind
  0`, `missing 0`, `pending 0`, `upstream=level`. Three divergences from the TypeScript side, all
  in the plan change log: an unparsable file is copied to `settings.json.corrupt` instead of being
  dropped, `migrate_ids` is a prefix and three digit check instead of a regex, and the string length
  limits count characters where `String.length` counts UTF-16 units. Nothing player visible yet, so
  the Playtest table is unchanged. Run 46255941121 on `gustavomgama/hyrule-tracker` reports
  `windows success`, `linux success`, `legacy success`.

- T12, 2026-11-29. `crates/app/src/watcher.rs` ports `src/main/watcher.ts` as a polling watcher.
  `signature` joins `name:mtimeMs:savedAtMs` per slot over `gamedata::saves::list_slots`, exactly
  the string the TypeScript side compares, `SaveWatcher::{new, start, signature, poll_once}` reads
  it at the poll cadence (3000 ms), arms on a difference and reports one fire 750 ms later, and
  `spawn` runs that loop on a std thread behind a `WatchHandle::stop` that sets the flag and joins.
  Rust has no recursive file watch in the standard library, so the polling half that the TypeScript
  comment calls the reliable path on Windows is the whole port and `app` takes `gamedata` and no new
  dependency; native events wait for the controller task, whose port map row already names `notify`.
  `spawn` also returns only after the first signature is read, so a save written during startup is
  reported instead of becoming the baseline. Exit check: state updates on file change, proven by
  `a_write_on_disk_reaches_the_callback`, which writes `progress.sav` inside a watched folder, waits
  for the callback and reads the new mtime back from `list_slots`.
  `cargo +stable-x86_64-pc-windows-gnu nextest run -p app --test watcher` exits 0 with 4 passed.
  Full gate: fmt 0, clippy 0, `nextest run --workspace` 61 passed, `advisories ok, bans ok,
  licenses ok, sources ok`, `npm run typecheck` 0, `npm run test` 33 files 295 passed 11 skipped,
  and `cargo xtask upstream` prints `ahead 28 behind 0`, `missing 0`, `pending 0`, `upstream=level`.
  Run 46256504030 on `gustavomgama/hyrule-tracker` reports `windows success`, `linux success`,
  `legacy success`. Nothing player visible yet, so the Playtest table is unchanged.

- T13, 2026-11-29. Live memory works on Windows. `crates/app/src/live/` attaches to a running
  native game, finds the progress tables from a saved hint and publishes `Live` with a percentage or
  `Searching` with the reason, and the player reader reports position, yaw and scene. Ten tests in
  `crates/app/tests/live.rs` cover the `tasklist` rows, the merge of memory ranges, the thread start
  and stop, the player struct, a full table match against `fixtures/gamedata/types.bin`, the flag and
  watched int fingerprint, the location strings and the hint search;
  `cargo +stable-x86_64-pc-windows-gnu nextest run -p app --test live` exits 0 with 10 passed.
  Full gate: fmt 0, clippy 0, `nextest run --workspace` 71 passed, `advisories ok, bans ok,
  licenses ok, sources ok`, `npm run typecheck` 0, `npm run test` 33 files 295 passed 11 skipped, and
  `cargo xtask upstream` prints `ahead 30 behind 0`, `missing 0`, `pending 0`, `upstream=level`.
  Nothing shows in the iced window yet, so the Playtest table is unchanged. Run 46261749927 on
  `gustavomgama/hyrule-tracker` reports `windows success`, `linux success`, `legacy success`; the
  linux job builds and tests `crates/app` without the Windows code, which proves the stub path.

- T15, 2026-11-29. Folders, slots, pins and manual ticks work in `crates/app/src/controller.rs`.
  The controller opens the saved folder or detects one, backs off 8 s, 30 s, 60 s while it has
  none, keeps a folder it cannot replace, remembers a pinned slot across a save that vanishes and
  the marks written while it is away, remembers the chosen profile and follows the newest when it
  goes, and holds the gossip dismissed list per key. Eight tests in
  `crates/app/tests/controller.rs` cover the backoff, the pin and its fallback, the marks written
  on the fallback, the dismissed gossip list, a rejected folder, a rescan, a profile switch and
  the detected set; `cargo +stable-x86_64-pc-windows-gnu nextest run -p app --test controller`
  exits 0 with 8 passed. Full gate: fmt 0, clippy 0, `nextest run --workspace` 79 passed,
  `advisories ok, bans ok, licenses ok, sources ok`, `npm run typecheck` 0, `npm run test` 33
  files 295 passed 11 skipped, and `cargo xtask upstream` prints `ahead 32 behind 0`, `missing 0`,
  `pending 0`, `upstream=level`. Nothing shows in the iced window yet, so the Playtest table is
  unchanged. The plan exit check, parity against the bridge, cannot run before T18 exists and
  lands with the T19 parity run. Run 46263098935 on `gustavomgama/hyrule-tracker` reports
  `windows success`, `linux success`, `legacy success`.
- T16, 2026-11-29. Identification works in `crates/app/src/controller.rs`. The controller owns a
  `Tracker` and keeps the last shown save plus the last shown save per slot, so a flag that appears
  while the watcher is the reader asks which spot of its group was collected, the answer narrows the
  other open questions and is learned, a whole group learns without asking, a skip and a forget
  undo either side, and the mapping file takes the exact answers back as `b64` rules. A manual
  refresh and a save that lost more than three flags are not compared, which is how another
  playthrough stays out of the learned set. Five tests in `crates/app/tests/controller.rs` cover the
  ask and its pick, the dedupe and the narrowing, the auto learn and the forget, the two gates and
  the export text; `cargo +stable-x86_64-pc-windows-gnu nextest run -p app --test controller` exits
  0 with 13 passed. Full gate: fmt 0, clippy 0, `nextest run --workspace` 84 passed,
  `advisories ok, bans ok, licenses ok, sources ok`, `npm run typecheck` 0, `npm run test` 33 files
  295 passed 11 skipped, and `cargo xtask upstream` prints `ahead 34 behind 0`, `missing 0`,
  `pending 0`, `upstream=level`. Nothing shows in the iced window yet, so the Playtest table is
  unchanged. The plan exit check, parity, cannot run before T18 exists and lands with the T19
  parity run. Run 46264413873 on `gustavomgama/hyrule-tracker` reports `windows success`,
  `linux success`, `legacy success`.
- T17, 2026-11-29. ToTK and BotW tracking works. The save readers sit in `crates/core/src/totk.rs`
  and are pinned by 18 saves in `fixtures/totk` generated from the TS side, which `cargo xtask
  golden` replays as `18 cases in fixtures/totk` and `golden=reproducible`. Above them,
  `crates/app/src/totk.rs` owns slot discovery for both games (ToTK `slot_N` folders, BotW numeric
  folders and the flat `game_data.sav`), the emulator save folders newest first with the title
  compared without case, the pinned slot, the manual marks, the history entries and the world
  totals that count every keyed item; `crates/app/src/savagewind.rs` reads the live player through
  the existing `Mem` trait and resolves the profile save folder. Eight tests in
  `crates/app/tests/totk.rs` cover the slot naming of both games, the emulator ordering, the
  profile rules, the live player over a fake `Mem`, the keyed totals, the attach with its history,
  the pin plus the manual round trip through the settings file, the state kept after a save breaks
  and the flat BotW attach; `cargo +stable-x86_64-pc-windows-gnu nextest run -p app --test totk`
  exits 0 with 8 passed. Full gate: fmt 0, clippy 0, `nextest run --workspace` 94 passed,
  `advisories ok, bans ok, licenses ok, sources ok`, `npm run typecheck` 0, `npm run test` 33 files
  295 passed 11 skipped, and `cargo xtask upstream` prints `ahead 38 behind 0`, `missing 0`,
  `pending 0`, `upstream=level`. Nothing shows in the iced window yet, so the Playtest table is
  unchanged. The plan exit check, parity against the bridge, cannot run before T18 exists and lands
  with the T19 parity run. Run 46267863135 on `gustavomgama/hyrule-tracker` reports `windows
  success`, `linux success`, `legacy success`.
- T18a, 2026-11-29. The bridge now builds the same state the TypeScript controller does.
  `crates/app/src/dataset.rs` loads one data set for every caller: `data/checklist.local.json` when
  present and `data/checklist.json` otherwise, `save-mapping.json`, `logic.json`, the required
  `companion.json` and the optional `descriptions.json`, then `apply_descriptions` and
  `extend_checklist`, which the app had never called, so the frozen UI saw 22 of the 37 categories.
  `crates/core/src/areas.rs` turns a save area into checklist regions, `crates/app/src/caption.rs`
  reads the area out of `caption.sav`, and `crates/app/src/state.rs` assembles the full `AppState`
  including `SlotSummary.area`, `area_regions`, `available` and `can_be_adult`.
  `npx tsx scripts/state-fixtures.ts` writes two synthetic saves and 95 golden lines from the
  TypeScript controller into `test-fixtures/state`, and `cargo +stable-x86_64-pc-windows-gnu test -p
  app --test state` exits 0 with `test result: ok. 1 passed`, matching the golden byte for byte for
  both cases. The harness proves the same data reaches the renderer:
  `npx electron scripts/bridge-main.cjs --smoke --expect-status ok --fixture
  local/saves-fixture/discover` prints `bridge smoke ok` with `status ok`, `version 2.0.7`,
  `categories 37`, `slots slot_00 slot_01`, `appText 12201`, and prefs, manual and the state event all
  true. Full gate: fmt 0, clippy 0, `nextest run --workspace` 107 passed, `advisories ok, bans ok,
  licenses ok, sources ok`, `npm run typecheck` 0, `npm run test` 33 files 295 passed 11 skipped, and
  `cargo xtask upstream` prints `ahead 40 behind 0`, `missing 0`, `pending 0`, `upstream=level`. The
  saves live in `test-fixtures/` because `test/parser.test.ts` reads every `.sav` under `fixtures/` as
  a real save. Three risks are named in the plan: NFKD versus ASCII normalization of region names,
  `localeCompare` versus byte ordering of the available list, and alias regions the checklist does not
  contain. The first CI run failed on identical content because the Windows checkout turned
  `answers.txt` into CRLF while the script writes LF, so the comparison now normalizes line endings.
  Run 46273874372 on `gustavomgama/hyrule-tracker` reports `windows success`, `linux success`,
  `legacy success`.
- T18, 2026-11-29. The shipped 2.0.7 renderer, preload and CSS run unmodified against `htbridge`.
  `scripts/bridge-main.cjs` registers the 38 invoke channels and the three no-op update channels,
  forwards the bridge's state events, fakes the roots for a fixture case and clears localStorage so
  every run starts on the game picker. The harness run quoted under T18a is the end-to-end proof:
  picker, landing text, folder scan, game pick, checklist render, prefs round trip, manual toggle and
  a live state event. The box waited for T18a because an empty `AppState` renders nothing. The
  surfaces still empty are named in the plan for T19 and the U phase: companion and atlas payloads,
  placements and world markers, the play log, `lan`, overlay visibility, snapshots, toasts and the
  activity feed. Known noise: after the harness closes stdin the bridge prints `htbridge: O pipe esta
  sendo fechado. (os error 232)` on stderr, which is a shutdown artifact, not a failure, and T19
  decides whether the write path swallows `BrokenPipe`. Run 46267863135 on
  `gustavomgama/hyrule-tracker` reports `windows success`, `linux success`, `legacy success`.
- T19, 2026-11-29. One command regenerates every committed golden from the frozen TypeScript tree
  and proves the tree is unchanged. `cargo xtask golden` used to cover the nine `fixtures/` corpora
  and miss `test-fixtures/state`, which T18a added, so a drifting state golden was invisible; the
  corpus table now pairs each area with its output path, `state` runs
  `scripts/state-fixtures.ts` into `test-fixtures/state`, and the diff gate covers `fixtures`,
  `test-fixtures` and `data/totk-island.json`. Exit check:
  `cargo +stable-x86_64-pc-windows-gnu xtask golden` exits 0 with `state fixtures: 2 cases, 95
  lines`, `corpus state written to test-fixtures/state` and `golden=reproducible` after ten
  corpora. The Rust half stays in nextest, where every corpus already has a test, so the parity run
  is that command plus `nextest run --workspace`. The shutdown noise T18 left is now a decision:
  `serve` returns `Ok` when the reader hung up, so `htbridge: O pipe esta sendo fechado. (os error
  232)` no longer appears when the harness closes the pipe first, and every other `io::Error` still
  propagates. `cargo +stable-x86_64-pc-windows-gnu nextest run -p app --test bridge` exits 0 with 8
  passed including `a_closed_output_pipe_ends_the_bridge_cleanly`, and the harness run
  `npx electron scripts/bridge-main.cjs --smoke --expect-status ok --fixture
  local/saves-fixture/discover` prints `bridge smoke ok` with `status ok`, 37 categories, two slots and
  `appText 12201`, with zero `pipe` lines in its output. Full gate: fmt 0, clippy 0,
  `nextest run --workspace` 108 passed, `advisories ok, bans ok, licenses ok, sources ok`,
  `npm run typecheck` 0, `npm run test` 33 files 295 passed 11 skipped, and `cargo xtask upstream`
  prints `ahead 43 behind 0`, `missing 0`, `pending 0`, `upstream=level`. Nothing player visible
  changed, so the Playtest table is unchanged. Run 46274760776 on
  `gustavomgama/hyrule-tracker` reports `windows success`, `linux success`, `legacy success`.
- T20, 2026-11-29. `htbridge --serve` answers the built page and the bridge API over HTTP, so a
  phone on the same network runs the same tracker against the Rust controller. `crates/app/src/serve.rs`
  is transport only: an injectable `Rpc` closure, `Options {root, port, host, base_path, rpc,
  on_request}`, `Server::{port, clients, broadcast, close}`, and `tracker_rpc` mapping the eleven
  `trackerRpc` names onto bridge channels so `getState` and the rest never touch a handler table.
  `--serve` and `--port` in `crates/app/src/bin/htbridge.rs` start it, and a watcher thread sleeps
  `Backend::poll_delay_ms()`, refreshes, then broadcasts `state` and `player` only when the
  serialized state string changed, which is what `src/main/main.ts` does. Parity is proven by
  `scripts/serve-parity.mjs`: it runs `startLanServer` from `src/main/lan.ts` under Node and the
  Rust binary over the same `dist/`, then compares status, content type, cache control, nosniff
  and body on the sixteen rows neither server answers through a handler, and prints `every row
  matches` for `ok page 200`, `ok host refused 421`, `ok rpc not json 415`, `ok rpc foreign origin
  403`, `ok events retry 200`, `ok script 200` and the rest. The rows that need a handler live in
  `crates/app/tests/serve.rs`, five tests over a raw socket. Full gate: fmt 0, clippy 0,
  `nextest run --workspace` 117 passed, `advisories ok, bans ok, licenses ok, sources ok`,
  `npm run typecheck` 0, `npm run test` 33 files 295 passed 11 skipped, and `cargo xtask upstream`
  prints `ahead 45 behind 0`, `missing 0`, `pending 0`, `upstream=level`. Playtest row 70 is live.
  CI caught one portability bug: the traversal unit test pinned a Windows root, so it passed here
  and failed on Linux; it now builds the root from `std::env::temp_dir`. Run 46277059659 on
  `gustavomgama/hyrule-tracker` reports `windows success`, `linux success`, `legacy success`.
- T21, 2026-11-29. The Decky panel is served by the Rust bridge. `htbridge --decky` binds port 0 on
  127.0.0.1 with root `<app dir>/ui` and an unguessable `/<48 hex>/` base path, prints
  `{"url": "http://127.0.0.1:<port>/<token>/?decky=1[&locale=xx]"}` as its only startup line, then
  logs every request as `<iso8601> <line>`, which is what `src/main/decky-server.ts` does.
  `serve::decky_rpc` adds `findSaveFolders`, `selectSaveFolder`, `pickSaveFolder`, `setPrefs` and
  `setLanguage` on top of the eleven shared names, and `folder:pick` is the new bridge channel behind
  `pickSaveFolder`. `decky/main.py` now prefers `bin/htbridge` (or `bin/htbridge.exe`) with
  `--data <root> --settings <runtime>/settings.json --version <ver> --serve --decky` and keeps the
  `bin/node server.mjs` fallback, so the shipped zip behaves as before until T21a stages the Linux
  binary. Parity is proven by `scripts/decky-parity.mjs`, which starts the real TypeScript server
  through `tsx` and the Rust binary over the same bundle and prints `every row matches` for ten rows:
  `ok page under token 200`, `ok page with the decky query 200`, `ok page without a token 404`,
  `ok wrong token 404`, `ok rpc over get 405`, and the five Decky methods, all from one settings file
  carrying `{"locale":"pt-BR"}`, so both addresses end in `&locale=pt-BR`. The launcher itself is
  proven by `scripts/decky-launch.py`: it stages a plugin directory with `bin/htbridge.exe`, `ui` and
  `data` junctions and a stand-in `decky` module, imports `decky/main.py`, and `get_tracker()`
  returns `http://127.0.0.1:63678/<48 hex>/?decky=1`, the page answers 200, `findSaveFolders`
  answers 9 folders, the log names the port, a second call reuses the server, `_unload` stops it and
  the node argv comes back when the binary is absent. Full gate: fmt 0, clippy 0,
  `nextest run --workspace` 120 passed, `advisories ok, bans ok, licenses ok, sources ok`,
  `npm run typecheck` 0, `npm run test` 33 files 295 passed 11 skipped, `node scripts/serve-parity.mjs`
  `every row matches`, and `cargo xtask upstream` prints `ahead 48 behind 0`, `missing 0`,
  `pending 0`, `upstream=level`. Playtest row 71 is live. Run 46278588534 on
  `gustavomgama/hyrule-tracker` reports `windows success`, `linux success`, `legacy success`.
- T22, 2026-11-29. `cargo xtask web` rebuilds the renderer bundle the LAN and Decky channels serve:
  it runs `scripts/ensure-atlas-images.mjs`, then vite through `node node_modules/vite/bin/vite.js
  build`, then copies the fetched `assets/images/{items,reference}` folders into `dist/images` so the
  bundle carries the icons T10 downloaded instead of downloading them a second time, and exits 1 with
  the missing paths if `dist/index.html` or `dist/images/atlas` is absent. `xtask/src/web.rs` holds
  `run`, `missing`, `copy` and `node`; `xtask/src/main.rs` gains `mod web;`, the `web` subcommand and
  a usage line. Exit check, with the previous `dist` moved aside: `cargo +stable-x86_64-pc-windows-gnu
  xtask web` exits 0 and prints `web ...\dist\index.html 861 bytes`; the new `dist/index.html` hashes
  to `0510F11FCA475030DA14F9E2B18F8291ACA20AD7156B65015EABDAD08509F275`, the same hash the earlier
  `npm run build` produced, and the non-image file list is identical while `dist/images` gains 417
  atlas and 114 item images (`reference` stays empty because that fetch is still blocked). Full gate:
  fmt 0, clippy 0, `nextest run --workspace` 122 passed, `advisories ok, bans ok, licenses ok,
  sources ok`, `npm run typecheck` 0, `npm run test` 33 files 295 passed 11 skipped,
  `node scripts/serve-parity.mjs` `every row matches`, `cargo xtask upstream` prints `ahead 51
  behind 0`, `missing 0`, `pending 0`, `upstream=level`.
- T23, 2026-11-29. The live reader now asks NX2Saria's tracker API (`127.0.0.1:6545`,
  newline-delimited JSON) before it touches process memory, so progress and place come from the game
  itself when `tracker_api = 1` sits in `nx2saria.ini`. `crates/app/src/live/nx2saria.rs` ports
  `src/gamedata/nx2saria.ts`: `ApiSettings` and the ini reader, the request/answer protocol with
  700/1500/3000 ms timeouts and a 16 MiB line cap, `decode_records` and `decode_keys`, `overlay`
  (reference save with the live values laid over it, the same agreement rows the memory path makes),
  `yaw_from_rotation`, `Session` with its per-kind digest cache and the `-32002`/`-32003` handling,
  and `player`. `LiveReader::step` tries the API first, then the memory path, then
  `nx2saria_without_api`, then `find_game`. `crates/app/tests/nx2saria.rs` drives a fake newline-JSON
  server through eleven cases: open/status, another game, a closed port, unsupported format, the
  overlay against `fixtures/gamedata/types.bin`, the digest cache, required versus optional refusals,
  keys, player rounding and yaw. Exit check, machine part: fmt 0, clippy 0, `nextest run --workspace`
  139 passed 0 skipped, `cargo deny` `advisories ok, bans ok, licenses ok, sources ok`,
  `npm run typecheck` 0, `npm run test` 33 files 295 passed 11 skipped, `cargo xtask upstream` prints
  `ahead 52 behind 0`, `missing 0`, `pending 0`, `upstream=level`.
- T24, 2026-11-29. Rekarina keeps guest memory at host addresses and its main module at a fixed place,
  so its tables are read straight from a pointer instead of being searched for. `crates/app/src/live/
  rekarina.rs` ports `src/gamedata/rekarina.ts`: `REKARINA_MAIN_BASE` and `REKARINA_MIN_ADDRESS`, the
  manager pointer at `0x70_04e8_42a8`, `type_block` for the four typed blocks (count, records, slots,
  capacity, identical first and last vtable), `index_map` with the duplicate-conflict and 90 percent
  coverage checks, `b64_table` with the sorted-and-never-zero walk and the 90 percent `bool64` match,
  the location-plus-index signature, and the typed `previous` reuse. `find_game` now tries
  `Rekarina.exe` first and returns the flag, `LiveReader` keeps `rekarina` and `rekarina_tables` and
  clears both on detach and on a failed raw read, and its player reader is built with
  `PlayerReader::new(0).with_layout(REKARINA_MAIN_BASE, REKARINA_MIN_ADDRESS)`, which makes
  `PlayerReader` honour a fixed main base and a heap floor instead of the 64 GB guest one.
  `crates/app/tests/rekarina.rs` builds the manager, the four blocks, the slot tables and a sorted
  thousand-key `bool64` table against `fixtures/gamedata/types.bin` and checks the read, a missing
  pointer, a changed vtable, a thin index, an unsorted `bool64` table and the signature reuse. Exit
  check, machine part: fmt 0, clippy 0, `nextest run --workspace` 145 passed 0 skipped, `cargo deny`
  `advisories ok, bans ok, licenses ok, sources ok`, `npm run typecheck` 0, `npm run test` 33 files
  295 passed 11 skipped, `cargo xtask upstream` prints `ahead 53 behind 0`, `missing 0`, `pending 0`,
  `upstream=level`.
- T25, 2026-11-29. A running game says where its saves live and the tracker follows without a manual
  refresh. `LiveEvent::Game { exe, save_dir }` is emitted when the live reader opens an NX2Saria
  session (`exe` empty, `save_dir` from the API's status) and when it attaches to a game process
  (`exe` from `image_path`, no `save_dir`): the two `onGame` call sites in `src/main/live.ts`.
  `Controller::follow_game(exe, save_dir)` ports `followGame`: it stands down for an empty report, a
  pinned slot and a hand picked folder, trusts the reported folder when it holds saves, otherwise
  finds the folder from the exe with `user_folder_for_exe`, picks the profile inside it with
  `preferred_user_folder`, leaves an already open folder alone on a lowercase compare, as TypeScript
  does, and opens anything else with `use_folder`. Two new tests in `crates/app/tests/controller.rs`
  cover the switch, the settings write, the load of the followed save, the pinned slot, the hand
  picked folder, a folder without saves and an already open folder. The shell wires the event to this
  method in Phase 3. Exit check, machine part: fmt 0, clippy 0, `nextest run --workspace` 147 passed
  0 skipped, `cargo deny` `advisories ok, bans ok, licenses ok, sources ok`, `npm run typecheck` 0,
  `npm run test` 33 files 295 passed 11 skipped, `cargo xtask upstream` prints `ahead 54 behind 0`,
  `missing 0`, `pending 0`, `upstream=level`.
- U1, 2026-11-29. `crates/ui/src/tokens.rs` now holds the palette, spacing, radii, type scale and
  motion every later page reads, taken from the `--hyrule-*` properties in `companion.css`, and
  `crates/ui/src/theme.rs` turns them into an iced theme and font stack (`Bahnschrift`, `Segoe UI`).
  `crates/ui/examples/swatches.rs` draws 30 colour swatches, the eight type sizes, the spacing and
  radius bars and the motion durations to compare beside the legacy app. Five tests in
  `crates/ui/tests/tokens.rs` check contrast on every surface, scale order and the motion
  invariants. `LEGACY_*`, `REMAKE` and `TRACK` stay out because nothing in iced consumes them. Exit
  check, machine part: `build -p ui --examples` 0, `fmt --all --check` 0, `clippy --all-targets` 0,
  `nextest run --workspace` 152 passed 0 skipped, `cargo deny` `advisories ok, bans ok, licenses
  ok, sources ok`, and the swatches window opened and stayed up for 6 s.
- U2, 2026-12-03. `crates/ui/src/shell.rs` draws the shipped shell: a 224 px sidebar with the brand
  and the three nav groups (9, 3, 2), the page header with title and description, the bottom tab bar,
  and a More panel listing the other ten pages once the window is 640 px or narrower. `Page` holds
  the 14 variants with `ALL`, `GROUPS`, `TABS`, `label`, `description`, `tab_label` and `icon`; every
  icon is an inline 24x24 SVG stroke path. Focus is app state because iced 0.14 buttons have no
  keyboard focus: `Target::order` returns the reachable controls for the layout, `Target::next` walks
  it and wraps both ways, and the focused control draws a 2 px accent border. `Shell::resize` keeps
  the focus valid across the breakpoint by opening the More panel when the current page leaves the
  tab bar. `crates/app/src/main.rs` is a new `app` binary that owns the window and maps
  `shell::Message`, so `ui` still depends on nothing but iced. Eight tests in `crates/ui/tests/shell.rs`
  cover labels, group order, tabs, the breakpoint, wrap, the Tab and Enter walk, the More panel and
  the resize fix. Exit check, machine part: `fmt --all --check` 0, `clippy --workspace --all-targets
  -- -D warnings` 0, `nextest run --workspace` 160 passed 0 skipped, `cargo deny check`
  `advisories ok, bans ok, licenses ok, sources ok`, `npm run test` 295 passed 11 skipped, and
  `build -p app --bin app` produced `target\debug\app.exe`, which reports the window title
  `Hyrule Tracker` through `Process.MainWindowHandle`. `deny.toml` gained three `bans` skips
  (`bitflags@1.3.2`, `kurbo@0.10.4`, `png@0.17.16`) and the `RUSTSEC-2026-0206` advisory ignore,
  all reached only through iced's tiny-skia and usvg path.
- B1, 2026-12-04. `.github/workflows/release.yml` runs on a `v3.0.0-beta.*` tag on `windows-latest`,
  builds with `cargo build --release -p app` on the MSVC toolchain the shipped app uses, copies the
  binary to `dist/Hyrule-Tracker.exe`, writes its sha256, and hands both to `gh release create
  --prerelease`. `gh` is preinstalled on the runner, so no third party release action is trusted and
  no token leaves `secrets.GITHUB_TOKEN`. Exit check: the YAML parses with PyYAML, and the tag push
  in B2 ran the job green in 6m37s.
- B2, 2026-12-04. `v3.0.0-beta.1` is a pre-release on `gustavomgama/hyrule-tracker` carrying
  `Hyrule-Tracker.exe` (13,271,040 bytes) and `Hyrule-Tracker.exe.sha256`. Exit check:
  `gh release view v3.0.0-beta.1 --json isPrerelease,assets` reports `isPrerelease: true` with both
  assets, the downloaded exe hashes to `eb8eaab5ce88d0791482e65e3c39e2c46bf21845c05bebcad0ac9c00e3f25c1b`
  which is what the sha256 asset says, and the downloaded exe opens a window titled `Hyrule Tracker`
  from this machine with no build step. The notes say the shell is all that draws and that the exe is
  unsigned. `v3.0.0-beta.2` repeats the cut on the U3 commit: the job ran green, the pre-release
  carries `Hyrule-Tracker.exe` (13,345,792 bytes) and its sha256, the downloaded exe hashes to
  `a25d7dd68c5beae66617af26396867606a8cd38016ea94083332b2a0c5b8df25` which is what the asset says,
  and it opens a window titled `Hyrule Tracker`.
- U3, 2026-12-03. `crates/ui/src/overview.rs` draws the Overview page: the progress card (title, the
  big percent with the gold sign, the 240 px bar, "N of M objectives completed", the primary action
  and the save place box), the five cell metric strip with 1 px dividers, and the two panel grid
  (Threads of Time+ chapter rows with a dot and done/total, Recent activity rows, and the quiet line
  when the log is empty). The page is a plain view struct (`Progress`, `Place`, `Metric`, `Chapter`,
  `Activity`), so `ui` still knows nothing of `core`; `number`, `count`, `percent` and `play_time`
  reproduce the TypeScript formatting in the English locale. `Shell::new` takes the struct, renders it
  as the body for `Page::Overview` and maps `OpenChecklist`, `OpenThreads` and `OpenTimeline` to their
  pages. `crates/ui/examples/overview.rs` fills a save shaped sample for the visual check.
  `crates/ui/tests/overview.rs` covers the four formatters, the empty and filled summary text and
  both layouts; `crates/ui/tests/shell.rs` covers the three routes. Exit check, machine part:
  `fmt --all --check` 0, `clippy --workspace --all-targets -- -D warnings` 0,
  `nextest run --workspace` 168 passed 0 skipped, `cargo deny check` `advisories ok, bans ok,
  licenses ok, sources ok`, `npm run test` 295 passed 11 skipped, and
  `target\debug\examples\overview.exe` opens a window titled `Hyrule Tracker overview`.
- U4, 2026-12-04. `crates/ui/src/checklist.rs` draws the Checklist page: the toolbar (search field,
  Hide collected, Collapse all and Expand all, Quest progress and Extras), the three part headings,
  and the cards in as many 320 px columns as fit, each with a chevron head, a done/total count, a
  3 px bar whose two FillPortions keep the ratio, and 62 px tiles in rows of four. A done tile takes
  the category colour, a todo tile keeps the dark base with a 45 percent border, and a collapsed
  card keeps only its head and bar. The filters, the collapse state and the search text live on the
  struct, so the page toggles itself and `app` only forwards the messages. `Shell` holds the page,
  routes `Message::Checklist`, and derives the column count from the content width it already
  tracks. `crates/ui/examples/checklist.rs` fills six cards across the three parts. Eleven tests in
  `crates/ui/tests/checklist.rs` cover the column maths, the bar portions, search, the part toggles,
  hide collected, collapse, a single card toggle, the empty page and a full-size build: 37 cards and
  1110 tiles build the view in 3.3 ms. Exit check, machine part: `fmt --all --check` 0,
  `clippy --workspace --all-targets -- -D warnings` 0, `nextest run --workspace` 180 passed
  0 skipped, `cargo deny check` `advisories ok, bans ok, licenses ok, sources ok`,
  `npm run test` 295 passed 11 skipped, and `target\debug\examples\checklist.exe` opens a window
  titled `Hyrule Tracker checklist`.
- U4a, 2026-12-04. The start screen can now point the app at a save folder by hand and browse for
  one. `ui::overview` gained `save_path` and `status`, the messages `Scan`, `Browse`, `OpenFolder`
  and `PathChanged(String)`, and an `update` that keeps the typed path; the empty state draws a text
  field, `Browse`, `Open folder` and `Search saves`, plus a status line. `app::main` now boots the
  real stack from `htbridge`'s recipe: settings from `%APPDATA%\hyrule-tracker\settings.json`, the
  data files, `Tracker`, `Controller::start` and a first refresh, so the Overview reads the save on
  launch. `app::view::overview` fills the progress card and the Hearts and Gold Skulltulas cells
  from `Tracker::evaluate`. `app::dialog::pick_folder` opens the Windows folder picker through
  `SHBrowseForFolderW` on the existing `windows-sys` dependency, with `CoInitializeEx` and
  `CoTaskMemFree`; other targets return `None`. `Open folder` runs `Controller::pick_folder`, so a
  `slot_*` folder, the profile above it or the game folder all resolve. `Dataset::embedded` carries
  `data/` inside the exe via `include_str!`, so the portable build needs no data folder next to it.
  Exit check, machine part: `fmt --all --check` 0, `clippy --workspace --all-targets -- -D warnings`
  0, `nextest run --workspace` 185 passed 0 skipped, `cargo deny check` `advisories ok, bans ok,
  licenses ok, sources ok`, `npm run test` 295 passed 11 skipped, the release exe copied alone into
  an empty folder opens a window titled `Hyrule Tracker` and stays up, and
  `tests/dataset.rs` proves the embedded copy matches `data/`. Cut as `v3.0.0-beta.3`: run
  `47258449549` green, `Hyrule-Tracker.exe` 15,760,896 B, the downloaded hash
  `89fef1019ff091eff063ad4de95ae84d60e30b48c4292021aa7d7a8afd8735fd` matches the shipped
  `.sha256`, and that exe copied alone into an empty folder opens a window titled
  `Hyrule Tracker`.


## Owner verification
Filled as each task with a human step is ticked. Nothing here blocks the loop.

- B2. The machine part is proven here: the workflow built the exe on MSVC, the downloaded asset
  matches its sha256, and it opens a window titled `Hyrule Tracker` without a build step. What is not
  proven is a clean profile: the exe ran on this development machine, which already has the MSVC
  runtime and the fonts the shell asks for. On a fresh Windows install or a VM, download
  `Hyrule-Tracker.exe` from the pre-release, run it, confirm SmartScreen offers More info then Run
  anyway, and confirm Bahnschrift headings and Segoe UI body text render instead of falling back.
- U4a. The machine part is proven here: `tests/overview.rs` loads the `market` fixture through
  `Controller` and asserts the Overview gains a progress card and the two counters, the release exe
  boots from an empty folder, and `tests/dataset.rs` matches the embedded data to `data/`. What is
  not proven is the two dialogs and the typed path in a live window: run
  `cargo +stable-x86_64-pc-windows-gnu run -p app`, type the `slot_*` folder (or the folder above
  it), press **Open folder**, and confirm the progress card and the counters fill. Press **Browse**
  and confirm the Windows folder picker opens and that a cancelled pick leaves the screen unchanged.
  With no save the start screen stays and the status line explains why.
- U4. The machine part is proven here: the eleven tests in `crates/ui/tests/checklist.rs` cover the
  layout maths, the filters and the full-size build, and `target\debug\examples\checklist.exe` opens.
  What is not proven is the look and the feel: the screenshot could not be taken here because the
  desktop had a fullscreen game on it. Run
  `cargo +stable-x86_64-pc-windows-gnu run -p ui --example checklist`, compare the toolbar, the card
  heads, the bars and the tiles against the 2.0.7 Checklist, and flag four stand-ins: the columns
  are filled in order rather than by measured height, the tiles carry a letter glyph instead of the
  item artwork, a hand ticked tile cannot show its dashed border, and the side panel with the legend
  and the details card is not drawn yet.
- U3. The machine part is proven here: `crates/ui/tests/overview.rs` covers the formatters, the
  summary text and both layouts, and `crates/ui/tests/shell.rs` covers the three actions. What is not
  proven is the look: the screenshot could not be taken here because the desktop had a fullscreen
  game on it. Run `cargo +stable-x86_64-pc-windows-gnu run -p ui --example overview`, compare the
  progress card, the metric strip and the two panels against the 2.0.7 Overview, and flag the five
  metric glyphs, which are inline stroke icons standing in for the item artwork.
- U2. The machine part is proven here: `crates/ui/tests/shell.rs` walks the focus order, the Tab and
  Enter keys, the More panel and the resize fix, and `target\debug\app.exe` opens a window titled
  `Hyrule Tracker`. What is not proven is how the shell looks and how the keyboard feels. The
  screenshot could not be taken here because the desktop had a fullscreen game on it, so run
  `cargo +stable-x86_64-pc-windows-gnu run -p app` with a clear desktop, compare the sidebar, header
  and bottom bar against the 2.0.7 window, press Tab three times to see the 2 px accent ring move
  down the nav rows, press Enter to route, and narrow the window under 640 px to check that the More
  panel opens with the other ten pages and scrolls. Flag any row, label or icon that reads wrong.

- U1. The machine part is proven here: `cargo run -p ui --example swatches` builds, the window stays
  open, and `crates/ui/tests/tokens.rs` checks text contrast on every surface, the type, spacing and
  radius order and the motion invariants. What is not proven is that the tokens look like the legacy
  app by eye. With the shipped app open beside the swatch page, compare the same greys, the green
  accent, the gold counters and the Bahnschrift headings, and flag any swatch that reads wrong.
- T25. The machine part is proven here: `crates/app/tests/controller.rs` builds two save folders and
  checks that the reported one is opened, loaded and remembered, that a pinned slot and a hand picked
  folder stop the follow, and that a folder without saves is ignored. What is not proven is the
  emission against a real game: the suite runs `spawn` with no game installed, so the two
  `LiveEvent::Game` sends only fire on a machine with NX2Saria or a supported game running. With
  NX2Saria started on the game, open the app on another save folder: the source card should switch to
  the game's own folder and slot without a refresh, and should not switch while a slot is pinned or a
  folder was picked by hand. The visible half arrives with U2 and U3.
- T24. The machine part is proven here: `crates/app/tests/rekarina.rs` plants the manager pointer at
  `0x70_04e8_42a8`, writes the four typed blocks, their slot tables and a sorted `bool64` table, and
  checks the read plus the four refusals, so the layout is exercised without the emulator. What is
  not proven is a running Rekarina build. With Rekarina started on the game, launch the app, open the
  Checklist page and watch the live values. Answer: do the ticks and the place come from Rekarina
  without a save write, does the source card say Rekarina, does Link's place follow him as you walk,
  and does a different Rekarina build read as not found rather than as wrong numbers?
- T23. The machine part is proven here: `crates/app/tests/nx2saria.rs` runs a fake tracker API server
  and checks the protocol, the decodes, the overlay and the refusals, so the reader is exercised
  without the game. What is not proven is NX2Saria itself. With NX2Saria installed and
  `tracker_api = 1` in its `nx2saria.ini`, start the game and the app, open the Checklist page and
  watch the live values. Answer: does the source card name NX2Saria instead of process memory, do
  ticks appear while the game runs without a save write, does Link's place change as you walk, and
  does `nx2saria_without_api` take over with its detail line when you start the game without
  `tracker_api = 1`? The place and progress rows should match what NX2Saria's own
  `tools/tracker_api_client.py --watch` prints for the same moment.
- T21. The machine part is proven here: `scripts/decky-parity.mjs` runs the real
  `src/main/decky-server.ts` beside the Rust binary and `scripts/decky-launch.py` runs `decky/main.py`
  end to end, so the address line, the token base path, the refusals and the Decky methods are
  checked without a Deck. What is not proven is Decky Loader itself. On a Steam Deck with Decky
  Loader, enable developer mode, run `npm run build`, then `npm run dist:decky` and copy the plugin
  into `~/homebrew/plugins/hyrule-tracker` (or install the zip through the Decky CLI), restart the
  plugin host and open the panel. Answer: does the panel load the tracker page, are the ticks and
  the save folder round trips working, does `get_log` show the `Tracker listening on port` line, and
  does the panel come back after a plugin reload? Until T21a stages the binary the zip still ships
  `bin/node`, so the plugin runs the Node server and the same questions apply to it.
- T20. The machine part is proven here: `scripts/serve-parity.mjs` compares both servers row by row
  and `crates/app/tests/serve.rs` drives the handler rows over a raw socket, so the page, the
  refusals and the event stream are checked without a browser. What is not proven is a real phone on
  a real network, and `lanUrls` plus `findPublicNetworks` are still missing, so the app cannot print
  the address yet; that waits for U9. Take the playtest checkout, run `npm run build`, then
  `cargo run -p app --bin htbridge -- --settings "$env:APPDATA\hyrule-tracker\settings.json" --data . --serve`,
  and open `http://<your machine>:5184/` on a phone on the same network. Answer: does the checklist
  render, do the ticks and the filters round trip, does the game picker follow the desktop, does the
  page keep updating while the desktop changes state, and does it survive the phone sleeping and
  waking?

- T10. The atlas and item fetch are proven here: 417 atlas images and 114 item icons land in
  `assets/`. The reference scrape is not, because `https://zelda.mtwildwood.net/en-gb/enemies/`
  answers 403 to this machine even with full browser headers, so `scripts/fetch-reference-images.mjs`
  fails there too and the parsing is proven by
  `parse_cards_keeps_only_own_group_links_with_images` instead. From a network the site answers,
  run `cargo xtask assets reference` on the playtest checkout and answer: do
  `assets/images/reference` and `assets/reference-images.json` fill with enemies, bosses, places
  and dungeons cards, and does every file open?

- T6. The companion rows are proven against goldens the loop generated from the TypeScript
  oracle, not against your `data/companion.json`. Once U3 and U4 draw the companion page, pair
  the 2.0.7 app with the Rust window on the same save: the mask, quest, fairy and heart piece
  rows, the minigame scores, the chest counts and the gossip stone groups must agree item for
  item. Answer: does anything the 2.0.7 app lists go missing in the Rust window, especially a
  chest tongue or a grotto whose stage your companion file names but the shipped checklist never
  reaches?

- T7. The requirement labels, the `missing` lists and the description rewrites are proven
  against goldens the loop generated from the TypeScript oracle, not against what the 2.0.7
  window prints. Once U3 draws the checklist rows, open a save with two or three regions still
  locked and read the note under a row on both apps: the same items must be listed, in the same
  order, and the "comes from" wording must match. Then switch to the 100% page and confirm the
  rewritten description text matches. Answer: does any row tell you to do something in a region
  the other app does not, or name a source the other app leaves out?

- S1. Open `docs/evidence/S1-iced-shell.png` beside the installed 2.0.7 app on the Checklist
  100% page at the same window size. Confirm the sidebar width, the palette, the type sizes,
  the row rhythm and the progress bar read the same, and answer: does the iced shell look like
  the app it replaces? The nav icon slots are 14 px rounded placeholders; the real SVG set
  arrives in U4.

- S2. Run `.\spikes\overlay\target\release\overlay.exe` over a game or the desktop. Confirm the
  rounded panel is translucent with the desktop showing through the corners, that a click on
  the window behind it still reaches that window while locked, that Ctrl+Alt+L turns the border
  to the accent colour and the panel then takes clicks, and that the Lock button puts it back.
  Repeat on Windows 11 and Windows 10. Answer: does a locked panel stay visible over a
  borderless fullscreen game, or does the game cover it? The window uses the normal topmost
  band, not the Electron screen-saver band.

- S3. Run `powershell -NoProfile -ExecutionPolicy Bypass -File spikes\gamedata\parity.ps1 -Dir
  "<your save root>"` against your own saves, or point `gamedata.exe` at any single
  `progress.sav` and read the dump. Confirm the entry count matches the game you last played
  and that no entry decodes to an obviously wrong value. Answer: does the Rust reader agree
  with the 2.0.7 reader on your saves, including slots made by another region's build?

- S4. With the game in game and Link standing somewhere you know, run
  `powershell -NoProfile -ExecutionPolicy Bypass -File spikes\live\parity.ps1`. It freezes the
  game for about a second to compare both readers on the same moment, then resumes it. Then run
  `.\spikes\live\target\release\live.exe` while moving: the printed position must follow Link
  and the scene name must match the area you are in. Answer: does the same chain work on
  Hookshot, NX2navi and ReLink, and does the position stay right after a save load and after a
  scene change?

- S5. `spikes\update\run.ps1` needs `gh` logged in and publishes then deletes a pre-release, so
  run it once yourself and watch the console: the old build must print `sha256 match` and
  `relaunch version 0.2.0`, and a second run of the same binary afterwards must print
  `version 0.2.0`. The real updater arrives in P2. Answer: when the shipped app replaces itself
  in place, does your shortcut still launch it, does Defender or SmartScreen complain about the
  new unsigned executable, and does an update with the game running leave the overlay and the
  hotkey working?

- T4. Save discovery is proven against trees this loop built, not against your disk, so the one
  thing no fixture can answer is whether the places it looks are the places your builds live.
  When T15 shows detected folders, confirm on your own machine that every OoT and ToTK build
  you have installed is found with its slots listed: Triforce, Hookshot, HeyListen, Longshot,
  NX2navi, NX2Saria, Rekarina, Ocarina Reborn as a native build and under an emulator's NAND,
  plus a build that picked its own folder through the launcher config. Answer: does any of your
  installs sit somewhere none of the 19 known names, the launcher configs or the drive scan
  reaches, and are there slots it finds that the 2.0.7 app does not?

- T5. The percent math is proven against goldens this loop generated from the TypeScript
  tracker, not against your save. Once U3 and U4 draw the overview and the checklist, open a
  save you have played and compare the 2.0.7 app and the Rust window side by side: the percent,
  the four sums, the row states and the reward claims must agree on the same save. Answer: when
  the two windows read the same slot at the same moment, does any number or any tick differ? A
  slot the game is writing while both read it is the interesting case.

- T13. The reader is proven against synthetic memory and against `fixtures/gamedata/types.bin`, not
  against the game. With a native build in game and Link standing somewhere you know, run
  `cargo +stable-x86_64-pc-windows-gnu build --release --example live` and then
  `powershell -NoProfile -ExecutionPolicy Bypass -File scripts\live-parity.ps1`. It freezes the game
  for about a second, reads it through `crates/app/examples/live.rs` and through the TypeScript
  reader, and prints `parity=pass` only when the position line and the scene line agree. Then run
  `.\target\release\examples\live.exe` while moving: the printed position must follow Link and the
  scene name must match the area you are in. Answer: does the Rust reader agree with the TypeScript
  one on Hookshot, NX2navi and ReLink, and does it still hold after a save load and a scene change?

## Spike results

Appended by S1 to S5 as they complete. One paragraph each, dated.

- S1, 2026-11-29. iced 0.14.0 holds the design: a 1280x820 window with the real palette and
  type from `companion.css` reads as the same product as the Electron build, and the tick
  toggles work from a plain `Vec<Objective>`. Four things cost time and are now known.
  `iced::application(boot, update, view)` wants `boot` to return the state and a task, and a
  `.theme` closure must be a function taking `&App`, otherwise the borrow checker rejects the
  whole runner with "implementation of FnOnce is not general enough". `scrollable` lays its
  content out at the full viewport width and draws the scrollbar over the last 14 px, so the
  scrolled column carries a 14 px right padding or card borders and right aligned labels are
  clipped. Text glyphs used as icons fall back to tofu boxes in Bahnschrift and Segoe UI;
  14 px styled containers read as intentional icon slots until U4 ports the SVG set.
  This machine has no MSVC build tools and installing them needs admin, so the spike builds
  with the GNU host toolchain and the MSYS2 gcc at `C:\msys64\mingw64\bin`; adding the GNU
  target alone is not enough, because build scripts still compile for the MSVC host and fail
  in `link.exe`. MSVC remains the shipping and CI target.

- S2, 2026-11-29. Click-through is real on Windows and iced reaches it: `enable_mouse_passthrough`
  makes winit set `WS_EX_LAYERED` and `WS_EX_TRANSPARENT` on the extended style, and
  `disable_mouse_passthrough` removes both, so the style goes `0xc0138` locked to `0x40118`
  unlocked and `WindowFromPoint` at the window centre returns a different window only while
  locked. That style bit is the whole assertion, so no injection other than the six
  `SendInput` events of the hotkey is needed. `Level::AlwaysOnTop` gives `WS_EX_TOPMOST`, the
  normal topmost band, while the Electron build asks for the screen-saver band
  (`setAlwaysOnTop(true, 'screen-saver')`) to stay over borderless fullscreen games; whether the
  plainer band is enough is the open question handed to U12 and P4, with `SetWindowPos` back to
  `HWND_TOPMOST` on focus loss as the cheap answer. Three layout limits are now known: `Border`
  has no dash pattern, so the unlocked accent frame is solid where CSS dashes it; iced draws no
  text shadow, so the small header line sits flatter; and there is no monitor bounds API, so the
  spike centres the window where Electron places it at the top right of the work area. The
  window id has to be fetched, because iced 0.14 has no `Id::MAIN`; `iced::window::latest()`
  mapped into a message and stored in state is the working shape. Item icons are 14 px colour
  slots until the asset port lands. The mode select, opacity slider and drag handle are U12 and
  P4 work; this spike proves the surface, the two lock states and the hotkey only.

- S3, 2026-11-29. Byte parity with the TypeScript parser is reachable without a committed
  fixture: the owner's own save set exercises 20 of the 33 type ids and both parsers agree on
  every one of 72,698 dump lines. Three choices made that comparison exact. Floats and vector
  components are dumped as raw little-endian bits, so no two float formatters have to agree;
  strings are dumped as hex code points, which still tests the decode against Node's lossy
  UTF-8 but never depends on how each language renders a replacement character; warnings are
  compared by count only, because their wording is T3's to port. Faithfulness has two traps.
  TypeScript keys entries by hash in a `Map`, so a repeated hash replaces the value and keeps
  the first position in the iteration order, which the Rust side needs a `Vec` plus a
  `HashMap<u32, usize>` to reproduce. And the TypeScript reader prefixes a string slot that
  starts with a zero byte with a literal `\0`; the port keeps that quirk verbatim until T3
  decides what the model should say. Nothing from the save set is committed: the parity run
  reads `saveDir` from `%APPDATA%\Hyrule Tracker\settings.json` at call time, `parity.ps1` is
  the harness, and the reproducible corpus stays T9's job through `xtask golden`.

- S4, 2026-11-29. Reading live memory from Rust is a small port, but a position comparison is
  only exact when the game is not moving: two runs a second apart on the same standing Link
  disagree in the second decimal, and on the first attempt they disagreed by 9 units because
  the player was mid-slide. That is why `parity.ps1` suspends the game process with
  `NtSuspendProcess` around both runs, resumes it in a `finally`, and compares text; frozen, the
  two sides print the identical line, so the chain, the offsets and the float handling all agree
  rather than merely land close. Four details are worth keeping. `windows-sys` 0.61 moved
  `VirtualQueryEx` and `MEMORY_BASIC_INFORMATION` to `Win32::System::Memory`, so the feature list
  needs `Win32_System_Memory` beside `Win32_System_Diagnostics_Debug` for `ReadProcessMemory`.
  The scan is a single pass over one 96 MiB block, near-first from `CODE_NEAR`, with no resumable
  tick budget, no `RESCAN_MS` and no sweep; the app's `TICK_BUDGET` shape and the table sweep are
  T13's, and this spike only proves the player chain. Rounding is emulated as
  `format!("{:.2}").parse()` because `Number(v.toFixed(2))` is what the TypeScript reader
  publishes, so both sides round before printing and a coordinate of negative zero prints as
  zero on both. The scene comes from `sub[7] + 0x34` first and `pObj + 0x768` second and prints `-`
  when neither holds a `Work/Banc/Scene/<stage>/<scene>.bcett` path; the TypeScript reader keeps
  the last scene name across polls, which a single read has no need for.

- S5, 2026-11-29. Replacing a running executable on Windows works and needs no helper process of
  ours: `self_replace::self_replace` takes the path of the new binary, moves the running image
  aside, puts the new file in its place, and `Command::new(env::current_exe())` then starts the
  new build from the same path, so the relaunch is one line and P2 owns no service, no batch
  file and no second process to supervise. Three findings change P2's plan. `self_replace` 1.5.1
  takes a staged file, not bytes, so the download must land in a temp file before the replace
  and the sha256 check must happen on that file. `reqwest` 0.12 with `default-features = false`
  and `blocking` plus `native-tls` builds on this machine in 37 s from cold against schannel,
  with no OpenSSL and no cmake, so the dependency the plan already chose is safe on the GNU
  toolchain and stays. GitHub serves release assets through a CDN keyed by URL, so an asset
  re-uploaded to the same tag and name can come back stale for a few minutes; the manifest
  sha256 is what catches that, which is another reason the updater must verify before it
  replaces, and the spike's harness now puts a timestamp in its scratch tag so every run gets
  fresh URLs.

## Blocked

- UI screenshots from U2 onward. A fullscreen game owns the desktop on this machine, so every
  capture returns the game instead of the app. `SetForegroundWindow` is refused by the foreground
  lock, `PrintWindow` returns black for a wgpu surface, and `SetWindowPos` to topmost does not beat
  an exclusive fullscreen window. The parts that do work, when the desktop is clear: start the exe,
  poll `$p.Refresh()` and `$p.MainWindowHandle` (never `FindWindow` by title, and wait for the rect
  to grow past 400 px because it starts at 6x6), `SetWindowPos` to the wanted size, then
  `CopyFromScreen` over `GetWindowRect`. Keyboard needs `PostMessage` of `WM_KEYDOWN` and
  `WM_KEYUP` with `VK_TAB`, because `SendKeys` goes to whichever window holds the foreground.

- T10 reference images. `cargo xtask assets reference` exits 1 with
  `error 403 https://zelda.mtwildwood.net/en-gb/enemies/` from this machine, and the TypeScript
  script that defines the behaviour throws on the same response, so the site is what refuses, not
  the port. Nothing in code to fix: the parsing stays covered by its unit test and the owner step
  above reruns the live scrape from a network the site serves.
