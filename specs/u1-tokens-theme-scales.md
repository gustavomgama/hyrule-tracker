# U1 tokens, theme, type scale, spacing, motion

## Goal

`crates/ui` owns the palette, spacing, radii, type scale and motion values the legacy renderer
declares in `src/renderer/companion.css`, plus the iced theme and font stack, so every later page
reads one set of tokens instead of copying hex strings. A swatch example renders the whole set.

## Non-goals

- Any page, sidebar or widget: U2 onward.
- Container, button, checkbox and row styles: they land with the widgets that use them.
- Bundled font files, the locale aware fallback chain and the tofu list: U11.
- The overlay palette and its tokens: U12.
- The legacy `styles.css` palette (`LEGACY_*`, `REMAKE`): nothing in the iced app consumes it.

## Acceptance checks

- `cargo +stable-x86_64-pc-windows-gnu build -p ui --examples`
- `cargo +stable-x86_64-pc-windows-gnu nextest run -p ui`
- `cargo +stable-x86_64-pc-windows-gnu fmt --all --check`
- `cargo +stable-x86_64-pc-windows-gnu clippy --workspace --all-targets -- -D warnings`
- `cargo +stable-x86_64-pc-windows-gnu deny check`
- `cargo +stable-x86_64-pc-windows-gnu run -p ui --example swatches`
- `cargo xtask upstream` reports `upstream=level`

## Files expected to change

- `crates/ui/Cargo.toml`: `iced`
- `crates/ui/src/lib.rs`, `crates/ui/src/tokens.rs`, `crates/ui/src/theme.rs`
- `crates/ui/examples/swatches.rs`
- `crates/ui/tests/tokens.rs`
- `docs/rust-port-plan.md`, `docs/rust-port-progress.md`

## Impact

- `iced` enters the workspace as a library dependency for the first time, so `Cargo.lock` and the
  `cargo deny` graph grow by the whole iced, wgpu and font stack.
- `crates/ui` gains its first public items; nothing in `crates/app` imports them yet, so the
  application build and the `htbridge` binaries are unchanged.
- The tokens mirror `companion.css`, which Phase 6 deletes together with the web bundle; the
  contrast test is written against the tokens, not against the CSS file, so it survives that.

## Risks

- iced 0.14 must build with the GNU toolchain and pass `cargo deny`; the spike proves the build,
  not the licence graph.
- `Family::Name("Bahnschrift")` resolves through the system font database, so a machine without
  Bahnschrift falls back silently instead of failing the build.
- A wrong hex passes every test that is not a contrast test, so the swatch page stays the check.
