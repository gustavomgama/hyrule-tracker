# U3 Overview page

## Goal

`Page::Overview` draws the shipped Overview body under the shell header: progress card, five cell
metric strip, chapter and activity panels, and the empty save prompt when no save is loaded.

## Non-goals

Overview data wiring from `core` (arrives with the controller task), item artwork images, the
progress photo, locale switching, screenshots taken here.

## Acceptance checks

- `cargo nextest run -p ui` passes, including the new formatting and layout tests.
- `cargo clippy --workspace --all-targets -- -D warnings` is clean.
- `cargo run -p ui --example overview` opens a window with the sample save drawn.

## Files expected to change

- `crates/ui/src/overview.rs` (new), `crates/ui/src/lib.rs`, `crates/ui/src/shell.rs`
- `crates/ui/examples/overview.rs`, `crates/ui/tests/overview.rs`, `crates/ui/tests/shell.rs`
- `crates/app/src/main.rs`

## Impact

`Shell::new` gains a second argument, so `crates/app/src/main.rs` and the three call sites in
`crates/ui/tests/shell.rs` change with it. `shell::Message` gains `Overview(overview::Message)`;
`app` forwards shell messages unchanged, so nothing else moves.

## Risks

Metric glyphs are stroke stand-ins for webp item art. The place box is a fixed 240 px where the CSS
uses a percentage. The screenshot check stays a human step because a fullscreen game owns the
desktop here.
