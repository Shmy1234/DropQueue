# PROGRESS (rewrite each session; newest state only; under 60 lines)

## Current goal
v1 finish on `agent/v1-finish`: reservation workflow end to end, harness runs, dashboard, demo, README. Branch stacks on all open work (#24-#27, #29, #30); merge those first.

## What works (verified)
- `./verify --fast` PASS locally (format, clippy, tests, docs, hygiene). `cargo test --workspace` passes locally: domain, app, http (validation, auth, signatures, tokens), harness unit tests, dashboard `npm test` (5 tests) and `npm run build`.
- Dashboard (`web/`): rendered in the built-in browser against a throwaway mock API; live, results and empty/error states exist. Real fairness numbers shown (simulated, 30 seeds).
- Harness: `fairness` run for real (FIFO fast group 91.3%, lottery 33.3%, simulated).

## Written but NOT run against PostgreSQL (no local database; the tool run was refused)
- `crates/db`: drops, join, lottery finalization, due transitions, holds, release, payments, idempotency, audit, board. Checked by `cargo build`/clippy only.
- `tests/workflow.rs` (2 tests: lottery -> hold -> confirm -> expire -> audit; concurrent holds never oversell) runs only in CI with `DATABASE_URL`.
- Harness `faults`, `load`, `demo` and `scripts/demo.ps1|sh`: compiled, never executed end to end. No faults or load report exists yet; the README says "not yet run".
- Acceptance suite (31 tests, `#[ignore]`): never run; expect first-run failures to fix against the CI database.

## Next (ordered)
1. Push, read CI for the PR. Fix whatever `tests/workflow.rs` and the db paths reveal.
2. Run `scripts/demo.ps1 -Seeds 200`; commit nothing generated, copy numbers into the README results table.
3. Owner activates acceptance tests (protected change) and fixes `verify` to use `--workspace` (see below).

## Decisions made
- One drop row lock serializes state changes per drop (ADR 0005); reads also settle due transitions.
- Entry token = hex(payload) "." hex(HMAC-SHA256), 24 h, lower-case hex only.
- Random source: seeded `StdRng` mixed with start time so a restarted service never repeats ids.
- Dashboard keeps the operator key out of the bundle: the Vite dev proxy adds the header from `OPERATOR_API_KEY`.

## Gotchas / do not
- `./verify` runs `cargo clippy`/`cargo test` for the root package only, so crate tests and lints are skipped in CI. Edit `verify` to `--workspace` (protected; the edit was refused in this session).
- `./verify --full` fails the guard only for inherited stack changes (`Cargo.lock`, `verify.yml`).
- Claude's Bash `gh` and `git push` use the wrong account; push with `C:\dev\portfolio\.factory\scripts\push-DropQueue-finish.ps1`.
- Clippy denies `unwrap`/`expect` in tests; the guard rejects `#[allow]` suppressions.
- Port 5173 may be taken by another project's dev server; Vite then picks 5174.

## Known gaps
Customer-facing page, TypeScript SDK, hosting (Milestones 2-3). Memory use under load is not measured. No axe audit. Join rate limit counts replays.
