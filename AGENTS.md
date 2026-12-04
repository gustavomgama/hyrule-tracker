# Hyrule Tracker

## Active port

- Before port work, read `docs/loop-prompt.md`, `docs/rust-port-progress.md`, and `docs/rust-port-plan.md`. The progress file selects the first unchecked task; the plan owns its decisions and exit check.
- Finish the existing queue and final goal sweep before unrelated work. Do not skip deferred Phase 6 work silently.
- `README.md` describes the shipped Electron app. Use the port progress and plan for Rust implementation status.
- The Windows desktop target is Rust with iced. Keep web technology out of that app. Preserve the Electron tree for macOS, Linux, phone LAN, and Decky until Phase 6.
- Workspace ownership: `model` shared types, `gamedata` save parsing, `core` tracker logic, `ui` iced views and theme, `app` runtime and controller, `xtask` tooling. Keep `ui` independent of `app`, `gamedata`, and `core`.

## Guardrails

- Keep the fork synced with `jv-prado/hyrule-tracker`: run `git fetch upstream`, then `cargo +stable-x86_64-pc-windows-gnu xtask upstream`; record every upstream commit in `docs/upstream-sync.md`. A pending ledger entry blocks port work.
- Do not edit `src/`, `test/`, `scripts/`, or `package.json` except when merging upstream. Do not force push, push to `master`, or publish a stable release. The one allowed tag is a beta pre-release on `gustavomgama/hyrule-tracker`, shaped `v3.0.0-beta.N`, carrying the exe and its sha256 with the pre-release flag on; C3 owns the stable tag.
- No comments in code; do not write en or em dash characters in files.
- Keyboard operation, focus order, and focus restoration are in scope. Screen readers are out of scope.
- For UI work, read `DESIGN.md` and `.agents/skills/antislop/SKILL.md`, load companion skills for touched areas, and verify each affected desktop or browser surface. Follow the user's explicit scope and approval instructions.

## Checks

- Local Windows builds use the GNU toolchain because MSVC is unavailable here; shipping and CI use MSVC. Add MSYS2 GCC to `PATH` and use the GNU toolchain:

  ```powershell
  $env:PATH = "C:\msys64\mingw64\bin;" + $env:PATH
  cargo +stable-x86_64-pc-windows-gnu fmt --all --check
  cargo +stable-x86_64-pc-windows-gnu clippy --workspace --all-targets -- -D warnings
  cargo +stable-x86_64-pc-windows-gnu nextest run --workspace
  cargo +stable-x86_64-pc-windows-gnu deny check
  ```

- Focus Rust tests with `cargo +stable-x86_64-pc-windows-gnu nextest run -p <crate>`; focus Vitest with `npm test -- <test-file>`.
- Run `npm run test` for the project check. After legacy or shared TypeScript changes, also run `npm run typecheck`.
- Each port task is one ID, one commit, and one push to `origin/rust-port`. Record its exact exit check and result as described in `docs/loop-prompt.md`.
