# U4 Checklist page

## Goal

`Page::Checklist` draws the shipped checklist body: a toolbar with search and the four filters,
the three part headings, and cards laid out in columns with a head, a progress bar and tiles.

## Non-goals

Reading checklist data from `core`, the categories menu, the slot select, the side panel with the
legend and details, item artwork, locale switching, screenshots taken here.

## Acceptance checks

- `cargo nextest run -p ui` passes, including the checklist tests.
- `cargo clippy --workspace --all-targets -- -D warnings` is clean.
- `cargo run -p ui --example checklist` opens a window with the sample cards drawn.

## Files expected to change

- `crates/ui/src/checklist.rs` (new), `crates/ui/src/lib.rs`, `crates/ui/src/shell.rs`
- `crates/ui/examples/checklist.rs`, `crates/ui/tests/checklist.rs`, `crates/ui/tests/shell.rs`
- `crates/app/src/main.rs`

## Impact

`Shell::new` gains a third argument, so `crates/app/src/main.rs` and the three call sites in
`crates/ui/tests/shell.rs` change with it. `shell::Message` gains `Checklist(checklist::Message)`
and loses `Copy`, because the search text is a `String`. The shell gains a `width` field so the
column count follows the content width.

## Risks

The columns fill in order instead of by measured height, the tiles use letter glyphs instead of the
item art, and a hand ticked tile cannot draw its dashed border. The screenshot check stays a human
step because a fullscreen game owns the desktop here.
