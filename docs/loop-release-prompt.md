# Loop goal: finish the port and publish 3.0.0

Paste this into `/loop`, or point the host at this file. `docs/loop-prompt.md` is still the turn
protocol; this file adds the finish line and the release sequence, and it wins where the two differ.

```
/loop 0s "Read docs/loop-release-prompt.md and do one box." \
  --progress-file docs/rust-port-progress.md \
  --until-checklist-complete --verify "npm run test" --ask-never --safe --max-runs 400
```

## Mission

Finish every box in `docs/rust-port-progress.md` with evidence, then publish the stable Windows
release of the Rust app as `v3.0.0` on `gustavomgama/hyrule-tracker`. A ticked box without its exit
check is a false finish, and a release without its assets is a false release.

Phase 6 is deferred by owner instruction and holds no checkboxes, so the queue can reach zero. Its
channels stay building from the Electron tree and are never deleted. "Everything" means every box
from U3 to C3.

## Finish line

Three gates, in order. The loop owns A and C. B is the owner's.

**Gate A, everything built.** Every box from U3 to C2 is ticked with a Done log line and a green
gate. Every box that changed what the window shows has a beta cut. P5 has published `latest.json`,
the checksums and the portable exe to a pre-release, so the updater has a real manifest to read.
C1 leaves `npm run dist:mac`, `dist:linux` and `dist:decky` resolving. C2 leaves the README and
`DESIGN.md` describing two channels.

**Gate B, the owner's manual pass.** Recorded as bullets under Owner verification, never written by
the loop: install and run on Windows 11 and on Windows 10, clean profile with no dev tools, the
updater round trip from beta.N to beta.N+1, the overlay over a real game, and the tray, hotkeys and
folder dialogs. If any of them fails, the failing builder records a new box and the loop resumes.

**Gate C, the stable release.** Only when Gate B is recorded: the PR from `rust-port` to `master` is
open, the owner has merged it, and `HEAD` on `master` is green. Then tag and publish:

```
git checkout master
git pull
cargo +stable-x86_64-pc-windows-gnu fmt --all --check
cargo +stable-x86_64-pc-windows-gnu clippy --workspace --all-targets -- -D warnings
cargo +stable-x86_64-pc-windows-gnu nextest run --workspace
cargo +stable-x86_64-pc-windows-gnu deny check
npm run test
git tag -a v3.0.0 -m "Hyrule Tracker 3.0.0"
git push origin v3.0.0
```

The release workflow builds on MSVC and publishes `Hyrule-Tracker.exe`, its sha256, `latest.json`
and the checksum manifest, with `--latest` and without `--prerelease`.

## Ordering

1. U3 to U12, then P1 to P5, then C1 to C3, first unchecked box only.
2. After every box that changes what the window shows, cut the next `v3.0.0-beta.N` before starting
   the next box. Update `.github/beta-notes.md` first, because it is what testers read.
3. P5 before C1, so the manifest and the updater are real before the Electron Windows entry points
   are removed.
4. C3 is the last port commit. It opens the PR and stops the loop until the owner merges.

## Release rules

- Beta tags are `v3.0.0-beta.N`, always `--prerelease`, never `--latest`.
- The stable tag is `v3.0.0` and is cut from `master` after the merge, never from `rust-port`.
- `latest.json` names the version, the asset URL, the sha256 and the notes URL, and it is published
  with every release so the updater never sees a version whose asset is missing.
- A bad beta is fixed by the next number. A tag is never moved and never deleted.
- The release workflow tag pattern grows to `v3.*`; `--prerelease` is passed only when the tag
  contains `-beta`. That change belongs to P5 and needs its own commit.

## Never

- Never publish a stable release, create `v3.0.0`, or push `master` before Gate B is recorded.
- Never write under Owner verification that a manual step happened. Preparing it is the loop's job.
- Never tick two boxes in one commit, and never tick a box whose exit check did not run.
- Never weaken a check, skip a beta cut silently, or drop macOS, Linux, the phone LAN tracker or the
  Decky plugin. They stay on the unchanged Electron tree and keep resolving.
- Never fake an asset, a hash or a run URL. If `gh` cannot verify it, it did not happen.

## When the queue is empty

Sweep the goal against the tree: run the app, run the gate, compare against `DESIGN.md` and the
plan's channel table, and read the beta notes against what the window draws. Every gap becomes a new
`- [ ]` box in the commit that finds it. The queue is done only when a sweep finds nothing.

Then write the Gate B checklist as bullets under Owner verification with the exact commands and what
to look at, say that the loop is waiting on the owner, and stop. Do not invent a task to look busy,
and do not start Gate C early.

If C3 is the only unchecked box and Gate B is not recorded, that is the same state: write the
checklist, say the loop is waiting on the owner, and stop. Waiting is the correct answer, not a
failure, and it is what `--max-runs` is there to absorb.

## Answer format

Five lines: task ID, paths changed, exit check result, next ID, anything blocked. The commit, the
Done log line and the push are the progress report; there is nothing else to confirm.
