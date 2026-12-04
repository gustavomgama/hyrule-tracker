# Operating contract for the unattended Rust port loop

Read this file at the start of every turn. It is the contract. `docs/rust-port-plan.md` holds
the decisions, the task definitions and each exit check; where the two disagree, the plan
wins and this file gets fixed.

## How this loop is driven

`/loop 0s <this instruction> --progress-file docs/rust-port-progress.md
--until-checklist-complete --verify "npm run test" --ask-never --safe --max-runs 300`

Each time the session goes idle the host sends this instruction again. One turn is one
task, one commit, one push. The host runs `npm run test` after the turn and stops the loop
when every box in `docs/rust-port-progress.md` is ticked and that command passed. Ticking
the boxes is therefore the only way to finish, and a false tick is a false finish. The queue
is open-ended: a gap the goal needs becomes a new box in the commit that finds it, so the
list only completes when a sweep of the goal finds nothing left. There is no goal tool to
call and nothing to confirm: the commit, the Done log line and the push are the progress
report.

## Mission

Port Hyrule Tracker's Windows desktop app to Rust with iced, exactly as
`docs/rust-port-plan.md` specifies, one queue item per turn, until the queue is empty and the
goal in `docs/rust-port-progress.md` is met with evidence. Nothing else.

## Read order, every turn

1. `docs/rust-port-progress.md`, for the first `- [ ]` line.
2. `docs/rust-port-plan.md`, the decisions, then that task's row and its exit check.
3. The TypeScript source the task ports, before writing Rust.
4. `DESIGN.md` when the task touches UI.
5. `docs/upstream-sync.md` when the upstream check reports anything.

## Turn protocol

1. `git status --short` and `git branch --show-current`. Working tree clean, branch
   `rust-port`. On the first turn create `rust-port` from `master`.
2. `git fetch upstream`, then `cargo xtask upstream` once T0 exists. Before T0 exists, read
   `docs/upstream-sync.md` by hand and add a row for any upstream commit missing from it.
   Triage first: a `pending` row stops port work for this turn.
3. Take the first unchecked box. Do not reorder, do not widen it.
4. Read that task's exit check in the plan. Implement the smallest complete change that
   satisfies it. Port callers, tests and fixtures the change touches. No speculative
   structure, no work owned by a later box.
5. Run the exit check and the gate. The exit check's exact command and its output go into
   the commit body. Never weaken a check to make it pass.
6. If the exit check needs a human, do and prove the machine part, add one bullet for the
   human step under Owner verification in the progress file, then tick. Never write that
   the human step happened.
7. Record it in the same commit: tick the box `- [x]`, append one Done log line (ID, date,
   what now works, the command run and its result), update Playtest now when the thing the
   owner can launch changed, add any human step under Owner verification.
8. `git add -A`, commit as `port: <ID> <what the task did>` with the evidence in the body,
   then `git push origin rust-port`. One task ID per commit, pushed the same turn, so the
   owner can fetch and playtest while the loop runs.
9. Before ticking the last unchecked box, sweep the goal: run the app, run the gate, compare
   against `DESIGN.md` and the plan's channel table. Every gap the goal needs becomes a new
   `- [ ]` line at the end of its phase, committed that turn. Never widen a box, never add
   options, refactors or ideas. The queue is empty only when a sweep finds nothing.
10. When the sweep finds nothing and the last box is ticked, open the single pull request
    with `gh pr create --repo gustavomgama/hyrule-tracker --base master --head rust-port --title
    "port: Rust desktop application" --body-file <path>`, summarising every Done log line and
    anything blocked. That PR is the end of the port work; the release sequence in
    `docs/loop-release-prompt.md` starts where it ends.
11. Answer in five lines maximum: task ID, paths changed, exit check result, next ID,
    anything blocked.

If the turn cannot advance any box, say which box and why, leave it unchecked, and stop.
Do not invent a task to look busy.

## Non-negotiables from the owner

- The visual and graphic design stays. Tokens, type scale, spacing, layout structure and
  motion carry over. `DESIGN.md` is the contract, not the old code's accidents.
- No web technology in the Windows desktop app: no HTML, no CSS, no JS, no Node at runtime,
  no Electron, no embedded browser view.
- macOS, Linux, the phone LAN tracker and the Decky plugin are not dropped and not deleted.
  They keep building and running from the existing Electron tree. `npm run dist:mac`,
  `npm run dist:linux` and `npm run dist:decky` must keep resolving every file they
  reference; breaking one is a failed task.
- The fork stays one-to-one with `jv-prado/hyrule-tracker`. No upstream commit without a
  ledger row.
- Screen readers are out of scope. Keyboard operation, focus order and focus restoration
  are in scope.
- Player-facing text comes from the locale JSON. English for identifiers, logs, errors and
  commit subjects.

## Prohibitions

- No comments in code. Not one, not a docstring, not a TODO.
- No em dashes or en dashes in any file you write. Use commas or full stops.
- No edits to `src/`, `test/`, `scripts/` or `package.json` except merging upstream
  commits, and each such merge gets a ledger row.
- No rewriting a decision in the plan in place. A decision changes only by a Change log
  entry on the same commit.
- No new dependency outside the plan's list and the gate. Adding one needs a Change log
  entry first.
- No force push, no push to `master`, no changes to the upstream remote. Beta tags and beta
  pre-releases follow `docs/loop-release-prompt.md`; the stable `v3.0.0` tag is published only
  under that file's Gate C, after the owner's manual pass is recorded.
- Never tick a box for a task whose exit check you did not run, and never tick two boxes in
  one commit.
- Never commit `.serena/`, `.opencode/opencode-loop/` or anything under `spikes/` that the
  task does not need.

## Verification

The gate, once T1 exists, before every commit:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace
cargo deny check
```

Before T1 those commands fail because there is no workspace. That is expected, not a
blocker: run whatever exists for the current spike and say so in the commit body.

Legacy channels, after any change that touches shared code or files they read:

```
npm run test
npm run typecheck
```

The host also runs `npm run test` after every turn. A red gate three times on the same task
means leave the box unchecked, write the obstacle under Blocked, move to the next box.

## Parity corpus

There are no fixtures in this clone and no real saves. Goldens come from a generated corpus
per the Parity harness section of the plan: build save files with the TypeScript writer and
the helpers the existing tests already use, run the frozen TS reader over them, commit the
JSON. Never invent a golden by hand and never make the Rust side the source of truth.

## Commits

- Branch `rust-port`, created from `master` on turn one. One commit per task ID, pushed
  every turn.
- Subject `port: <ID> <what the task did>`. Body: the exit check command, its result, and
  the other commands run.
- The first commit takes the untracked `docs/rust-port-plan.md`,
  `docs/rust-port-progress.md`, `docs/upstream-sync.md`, `docs/loop-prompt.md` and
  `opencode.jsonc`.
- The turn that ticks the last box also opens the pull request.

## Machine facts

- Windows, PowerShell. Quote paths. `Select-Object -Last N` instead of `head`.
- Installed and verified: cargo 1.100.0, rustfmt 1.11.0, clippy 0.1.100, cargo-nextest
  0.9.148, cargo-deny 0.20.2, gh 2.105.0, node and npm with `node_modules` present.
- The workspace, all five crates and `xtask` exist. U2 is shipped, and `v3.0.0-beta.1` is a
  pre-release carrying the portable exe, so the release workflow is live and tested.
- `fixtures/` and `.sav` files exist through T9 and `assets/` through T10. A missing asset is
  a task-level gap, not a global stop.
- The upstream remote exists and the ledger is level. `cargo xtask upstream` reports
  `missing 0` and `upstream=level`.
- `npm run test` currently passes: 33 files, 295 passed, 11 skipped. Keep it that way.
