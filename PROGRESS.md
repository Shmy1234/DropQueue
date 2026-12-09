# PROGRESS (rewrite each session; newest state only; under 60 lines)

## Current goal
v0.1 Milestone 1: reservation core and fault harness (`docs/spec.md`). Tickets are issues #5-#22 (M1-01..M1-18).

## Done (verified: `./verify --fast` green locally on each branch; CI green on #23-#27 and the database tests on #29)
Stacked PRs, merge in this order (each is based on the previous branch):
1. PR #28 `agent/ci-postgres` (protected-change): `postgres:16` service and `DATABASE_URL` in the verify workflow. Merge first.
2. PR #23 `agent/5-foundation` (issue #5): crates, approved dependencies, `Cargo.lock` (protected-change).
3. PR #24 (#6) lottery ranking, ADR 0002. 4. PR #25 (#7) state machines, ADR 0003. 5. PR #26 (#19) `faults --plan-only`. 6. PR #27 (#22) `fairness` + report writer (simulated: FIFO fast 0.913, lottery about 1/3).
7. PR #29 `agent/8-schema` (#8): migration 0001, migrator, audit views, 13 constraint tests; ADR 0001. Ran green against Postgres in CI. Its CI guard failure is only the inherited workflow change.
8. PR #30 `agent/9-service-skeleton` (#9): config, clocks, /healthz, error envelope, test clock; ADR 0004. CI result not yet read.

## In progress
Nothing. Stopped at about 70% context after #9.

## Next (ordered)
1. #10 create/read drops + idempotency envelope + operator auth (FR-1, 2, 17, 18): extend `ReservationStore` in `crates/app`, add queries in `crates/db`, routes in `crates/http`.
2. #11 join, #12 finalization and proof, #13 frontier and lapse, #14 holds, #15 expiry/release, #16 webhook, #17 audit endpoint, #18 hardening, #20 fault runs, #21 load.
3. After each merge wave the owner activates the acceptance tests (protected change).

## Decisions made
- `missing_errors_doc` and `missing_panics_doc` allowed workspace-wide (PR #23): rules forbid doc comments.
- Harness modules live in `src/harness/` and are included with `#[path]` from the bin; harness error types are hand-written (root package has no `thiserror`).
- Migrator is hand-written (sqlx `migrate!` needs a feature plus lockfile change); sqlx 0.9 needs `AssertSqlSafe` for dynamic SQL.
- Database tests early-return locally without `DATABASE_URL` but fail in CI (`CI` set) when it is missing; they run for real only in CI.
- Clocks live in `crates/app` (root package has no `time` dependency, avoiding a lockfile change); error types in the harness are hand-written.
- Fault plans use `StdRng` from `rand` 0.10; digests are tied to the locked version.

## Gotchas / do not
- Claude's Bash `gh` and `git push` use the wrong account; push and open PRs with `C:\dev\portfolio\.factory\scripts\open-dq-pr.ps1` in the terminal panel.
- Clippy denies `unwrap`/`expect` in tests too: tests return `Result`.
- `./verify --full` locally fails only the guard on `Cargo.lock` until the label is on the PR.
- Unused-dependency warnings are expected until later tickets use the dependencies.
- Waiting on CI: use `gh run watch <id>` in a terminal tab; `gh run view --log-failed` only works after the run completes.

## How to verify
`./verify --fast`; `./verify --full` (guard needs `protected-change` on #23).

## Open questions for human
- None open. Stacked PR guard failures disappear as the lower PRs merge.
