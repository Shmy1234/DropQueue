# PROGRESS (rewrite each session; newest state only; under 60 lines)

## Current goal
v0.1 Milestone 1: reservation core and fault harness (`docs/spec.md`, approved 2026-12-08).

## Done (verified)
- Spec, architecture and 31 pending acceptance tests on branch `human/v01-spec` (PR open, not merged).
- Cargo scaffold: `dropqueue` and `dropqueue-harness` binaries (empty `main`), `acceptance` test target, workspace lints, toolchain pinned to 1.100.1.
- `./verify --fast` and `./verify --full` pass locally; the acceptance tests compile and are reported as ignored.

## In progress
Nothing. Waiting for the owner to review and merge the spec PR.

## Next (max 5, ordered)
1. Break Milestone 1 into tickets (`to-tickets`): crates domain, app, db, http; then service binary; then harness.
2. First tickets: domain (lottery ranking, frontier, state machines) with unit and property tests; ADRs listed in `docs/architecture.md`.
3. Postgres schema, migrations and audit views; integration tests against real Postgres.
4. Activation PR (owner): remove the pending markers and add a Postgres service container to CI.

## Decisions made
- Test seam: real service process over HTTP on a fresh Postgres database per test; tests play the payment provider.
- Manual test clock (`CLOCK_MODE=manual`, only with `APP_ENV=test`); no sleeps.
- Invariants audited by direct SQL views and the operator audit endpoint.
- Harness CLI with JSON reports drives faults, load and fairness.
- Pending marker: `#[ignore = "pending: ..."]` (compiled, not run).

## Gotchas / do not
- The guard skip rule matches only a bare `#[ignore]`; the reasoned form passes. Consider tightening it.
- Acceptance tests need a Postgres role that can create databases; no Docker on the laptop, so they run in CI or a Codespace.
- Rust host locally is x86_64-pc-windows-msvc; CI is ubuntu.

## How to verify
`./verify --fast`; `./verify --full`; `DATABASE_URL=... cargo test --test acceptance -- --include-ignored` (fails until implemented).

## Open questions for human
- Spec open questions 1-5 accepted as recommended with the approval; revisit if the demo needs different defaults.
