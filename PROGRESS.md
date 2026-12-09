# PROGRESS (rewrite each session; newest state only; under 60 lines)

## Current goal
v0.1 Milestone 1: reservation core and fault harness (`docs/spec.md`). Tickets are issues #5-#22 (M1-01..M1-18).

## Done (verified: `./verify --fast` green on each branch; database code none yet)
Stacked PRs, merge in this order (each is based on the previous branch):
1. PR #23 `agent/5-foundation` (issue #5): crates domain/app/db/http, all approved dependencies, `Cargo.lock` (label `protected-change`). CI Postgres service NOT included (see below).
2. PR #24 `agent/6-domain-lottery` (#6): seed, commitment, ticket, ranking; ADR 0002.
3. PR #25 `agent/7-domain-state-machines` (#7): unit/hold/entry transitions, frontier, due ordering, payment decisions; ADR 0003.
4. PR #26 `agent/19-harness-plans` (#19): `faults --plan-only`.
5. PR #27 `agent/22-harness-fairness` (#22): `fairness` command and report writer. Simulated result: FIFO fast share 0.913, lottery about 1/3 each.

## In progress
Nothing. Tickets #8 (schema) onward are blocked.

## Next (ordered)
1. Owner decision: add the PostgreSQL 16 service container (`services: postgres: image: postgres:16`, `pg_isready` health check) and `DATABASE_URL: postgresql://postgres:postgres@localhost:5432/postgres` to the Verify step in `.github/workflows/verify.yml` (protected; auto mode refused my edit). No Postgres or Docker on the laptop, so no database test can run anywhere without it.
2. Then #8 schema and migrations (ADR 0001), #9 service skeleton, #10 drops and idempotency, #11 join, #12 finalization and proof, #13 frontier, #14 holds, #15 expiry/release, #16 webhook, #17 audit, #18 hardening, #20 fault runs, #21 load.
3. Database tests: plan is `DATABASE_URL`-driven integration tests in `crates/db/tests`; they must fail loudly when the variable is missing in CI.

## Decisions made
- `missing_errors_doc` and `missing_panics_doc` allowed workspace-wide (PR #23): rules forbid doc comments.
- Harness modules live in `src/harness/` and are included with `#[path]` from the bin; harness error types are hand-written (root package has no `thiserror`).
- Fault plans use `StdRng` from `rand` 0.10; digests are tied to the locked version.

## Gotchas / do not
- Claude's Bash `gh` and `git push` use the wrong account; push and open PRs with `C:\dev\portfolio\.factory\scripts\open-dq-pr.ps1` in the terminal panel.
- Clippy denies `unwrap`/`expect` in tests too: tests return `Result`.
- `./verify --full` locally fails only the guard on `Cargo.lock` until the label is on the PR.
- Unused-dependency warnings are expected until later tickets use the dependencies.

## How to verify
`./verify --fast`; `./verify --full` (guard needs `protected-change` on #23).

## Open questions for human
- CI Postgres service container (see Next 1): edit it yourself or have me open it as a `protected-change` PR?
