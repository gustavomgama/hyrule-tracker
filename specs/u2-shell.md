# U2 shell

## Goal

`crates/ui` draws the shell the 2.0.7 window draws: a 224 px sidebar with the brand and three
nav groups, the page header carrying the title and description, a bottom tab bar plus a More
panel under 640 px, and a keyboard focus order that reaches every control and wraps. A new
`crates/app` binary named `app` runs it.

## Non-goals

Page bodies (U3 to U8), the connection pill, save source card and version footer (U9 and the
save wiring), locale loading (U11), the overlay (U12), journal titles for BotW and TotK (U6),
icons outside the nav set, and window chrome.

## Acceptance checks

- `cargo +stable-x86_64-pc-windows-gnu nextest run -p ui --test shell` passes.
- `cargo +stable-x86_64-pc-windows-gnu build -p app --bin app` succeeds and `target\debug\app.exe`
  reports the window title `Hyrule Tracker` to `Process.MainWindowHandle`.
- Human step (Owner verification): run `target\debug\app.exe` with no fullscreen app on the
  desktop, check the wide layout, press Tab three times for the accent ring, and narrow the
  window under 640 px for the More panel.

## Files expected to change

- `crates/ui/src/shell.rs`, `crates/ui/src/lib.rs`, `crates/ui/Cargo.toml` (`svg` feature).
- `crates/ui/tests/shell.rs`.
- `crates/app/src/main.rs`, `crates/app/Cargo.toml` (`ui` and `iced`).
- `docs/rust-port-progress.md`, `docs/rust-port-plan.md`.

## Impact

- `crates/ui/src/lib.rs` gains one module; no existing symbol changes.
- `crates/app` gains a binary and two dependencies. `htbridge` and the `app` library are
  untouched, so T18, T20, T21 and T25 keep their entry points.
- `ui` still depends on nothing but `iced`; the shell owns its own `Message` and `app` maps it.
- `deny.toml` already allows the `svg` feature's crates through the iced tree.

## Risks

- iced buttons carry no keyboard focus, so focus is state and the ring is drawn by hand. A
  target missing from the order is unreachable without a mouse, which the tests cover.
- Resizing across the breakpoint can drop the focused target. `Shell::resize` keeps the focus
  valid by opening the More panel when the current page leaves the tab bar.
- Labels are the English column of `strings.txt` until U11 adds the loader, so a widget holding
  a literal instead of `Page::label()` would slip past the tests.
