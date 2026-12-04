# Beta release

## Goal

A Windows tester can download `Hyrule-Tracker.exe` from a pre-release on
`gustavomgama/hyrule-tracker` and open the iced shell without building anything. The asset is built
by CI on MSVC, so it is the shipping toolchain rather than the GNU one used locally.

## Non-goals

Installer, portable zip, `latest.json`, checksum manifest, updater, signing, auto-start, tray, and
any stable release. P2, P3 and P5 own those, and C3 owns the stable tag. The beta ships one exe and
one sha256 line in the notes.

## Acceptance checks

- `cargo +stable-x86_64-pc-windows-gnu build --release -p app` exits 0 locally.
- Pushing a `v3.0.0-beta.N` tag makes the release workflow green on `windows-latest`.
- `gh release view v3.0.0-beta.1 -R gustavomgama/hyrule-tracker --json isPrerelease,assets` reports
  `isPrerelease: true` with the exe and its sha256 attached.
- The downloaded exe opens a window titled `Hyrule Tracker` on a clean Windows profile.

## Files expected to change

- `.github/workflows/release.yml`.
- `specs/beta-release.md`.
- `docs/rust-port-progress.md`, `docs/rust-port-plan.md`.
- `AGENTS.md`, so the guardrail allows beta tags and forbids stable ones.

## Impact

- The workflow is a new file. `ci.yml` and `upstream.yml` are untouched.
- A tag now publishes, so the guardrail in `AGENTS.md` has to name the allowed tag shape; `master`
  stays off limits and force push stays forbidden.
- `crates/app` gains no dependency. The release profile builds the same binary as the debug one.
- The release notes are the only place the beta's scope is written for testers, so they must say
  that pages, saves, the overlay and the updater are absent.

## Risks

- MSVC is unavailable on this machine, so a green workflow is the first proof the shipping toolchain
  compiles the tree. The GNU build only proves the code, not the toolchain.
- A tagged beta cannot be unpublished silently; a broken asset is fixed by cutting the next number.
- The exe is unsigned, so SmartScreen warns. The notes say so.
