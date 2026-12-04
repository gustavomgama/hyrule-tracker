# U4a Save folder entry and picker

## Goal

The Windows app can read a save without an emulator handshake: type or paste a save folder, press
Open folder, or press Browse and pick it in the Windows folder picker. A load fills the Overview.

## Non-goals

Chests, rupees and play time counters, the place box (needs the caption pipeline), the Checklist
page data, drag and drop, remembering a rejected path, non-Windows folder dialogs.

## Acceptance checks

- `cargo nextest run -p app` passes, including `tests/overview.rs` and `tests/dataset.rs`.
- `cargo clippy --workspace --all-targets -- -D warnings` is clean.
- The release exe copied alone into an empty folder opens a window titled `Hyrule Tracker`.

## Files expected to change

- `crates/app/src/main.rs`, `dataset.rs`, `lib.rs`, `dialog.rs` (new), `view.rs` (new), `Cargo.toml`
- `crates/ui/src/overview.rs`, `crates/ui/src/shell.rs`
- `crates/ui/tests/overview.rs`, `crates/ui/tests/shell.rs`, `crates/app/tests/overview.rs`,
  `crates/app/tests/dataset.rs`
- `README.md`

## Impact

`app::main` now owns a `Controller`, a `Refresh` and a status line, so a failed boot shows a message
instead of an empty screen. `Dataset` gains `embedded`; `load` keeps its signature. `ui::overview`
gains two fields and four messages; `shell::Message::Overview` routes the non-navigation ones to
`Overview::update` and no longer maps every variant to a page. `windows-sys` gains
`Win32_UI_Shell`, `Win32_UI_Shell_Common` and `Win32_System_Com`.

## Risks

The folder dialog blocks the UI thread while it is open, which is how native modal dialogs work.
`CoInitializeEx` may return a mode error on a thread the runtime already initialised; the call is
ignored because the dialog still works in that case. The embedded dataset adds about 350 KB to the
binary and must be refreshed with `data/`; `tests/dataset.rs` fails when the two drift.
