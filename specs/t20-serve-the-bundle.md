# T20 serve the bundle

## Goal

`htbridge --serve` listens on a port, serves the prebuilt `dist/` bundle and answers the JSON
and SSE API that `src/renderer/webApi.ts` already speaks, with the same status codes, headers
and frames as `src/main/lan.ts`.

## Non-goals

- The iced window's own LAN panel and `state.lan` urls: T20 is the server, U9 wires the panel.
- `lanUrls` and `findPublicNetworks`: they feed that panel, so they land with it.
- ToTK and BotW island methods (`refreshTotk`, `markTotkExtra`, `refreshBotw`, `markBotwExtra`,
  `pinTotkSlot`, `pinBotwSlot`): `AppState.totk` and `AppState.botw` are still `None`.
- Chunked request bodies, HTTP/2, TLS.

## Acceptance checks

- `cargo +stable-x86_64-pc-windows-gnu nextest run -p app --test serve`
- `cargo +stable-x86_64-pc-windows-gnu fmt --all --check` and `clippy --workspace --all-targets -- -D warnings`
- `node scripts/serve-parity.mjs` prints one `ok` line per request row and no mismatch
- `cargo xtask upstream` reports `upstream=level`

## Files expected to change

- `crates/app/Cargo.toml`: `axum`, `tokio`, `tokio-stream`
- `crates/app/src/serve.rs`, `crates/app/src/lib.rs`
- `crates/app/src/bin/htbridge.rs`: `--serve`, `--port`
- `crates/app/tests/serve.rs`
- `scripts/serve-parity.mjs`
- `docs/rust-port-plan.md`, `docs/rust-port-progress.md`

## Impact

- `axum` plus `tokio` are the first async runtime in the workspace, so the build and
  `cargo deny` graph grow. `crates/app` gains `serve`, nothing else in the crate changes.
- `htbridge` keeps its stdio bridge path; `--serve` only runs when the flag is present, so
  `scripts/bridge-main.cjs` and the Electron UI are unaffected.
- `dist/` is served read-only, so no legacy file is touched.

## Risks

- A new dependency needs a Change log entry in the same commit.
- The RPC map covers what the Rust bridge answers today, so six island methods return 404
  `Unknown method` until the island state lands.
