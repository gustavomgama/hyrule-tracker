# T19 parity run over every fixture

## Goal

One command regenerates every committed golden from the frozen TypeScript tree and proves the
working tree is unchanged, so an empty diff means the Rust side still has an oracle that agrees.
The same turn stops the bridge from reporting a closed output pipe as an error.

## Non-goals

No new harness crate, no cross-language call from Rust tests, no change to how goldens are
produced or compared, no new fixture area.

## Acceptance checks (runnable commands)

- `cargo xtask golden` prints `corpus state written` and `golden=reproducible`, exit 0.
- `cargo nextest run -p app --test bridge` passes, including a pipe test.
- `npm run test`, `npm run typecheck` stay green.

## Files expected to change

- `xtask/src/main.rs`: one table of area, script and output path, `test-fixtures` in the diff gate.
- `crates/app/src/bridge.rs`: a closed output pipe ends `serve` with `Ok`.
- `crates/app/tests/bridge.rs`: the closed pipe and a real write error.
- `docs/rust-port-plan.md`, `docs/rust-port-progress.md`: decisions and the Done entry.

## Impact

- `cargo xtask golden`: the only caller is the operator and the loop. It now also runs
  `scripts/state-fixtures.ts`, so a machine without `node_modules` fails the same way it already
  did for the other nine areas. No workflow runs it.
- `serve`: called by `crates/app/src/bin/htbridge.rs`, which turns `Err` into exit code 1 and the
  `htbridge: ...` stderr line, and by `crates/app/tests/bridge.rs`. Only `BrokenPipe` changes
  meaning, from failure to a normal shutdown. Every other `io::Error` still propagates.
- `test-fixtures/state` becomes part of the diff gate. It is committed, so the check is stable
  across checkouts, and the golden test already normalizes line endings.

## Risks

A regeneration that rewrites the state golden on a machine whose locale differs would now fail the
gate instead of silently diverging, which is the intent. Nothing reads the exit code of
`cargo xtask golden` in automation today, so the stricter gate blocks nobody.
