# PROGRESS (rewrite each session; newest state only; under 60 lines)

## Current goal
v3 operator dashboard redesign on `agent/v3-design`: semantic dark/light tokens, clear inventory and audit status with receipt timestamps, visible lottery proof with explanatory ticket-order illustration, hardened stale-data and keyboard handling, axe-clean browser verification, and refreshed README screenshots.

## What works (verified)
- `./verify --full`: docs, hygiene, rust-format, rust-lint, rust-tests, guard diff, guard commits.
- Dashboard unit tests and build (`web/`): `npm test` (23 Vitest tests across 5 files) and `npm run build` (`tsc --noEmit && vite build`).
- Real browser verification (`node docs/design/browser-check.cjs`): Playwright Chrome + axe-core across 1440 px and 375 px in dark and light themes covering Harness results, populated Live board with revealed proof, stale board/audit error recovery, sealed seed + empty queue, commitment mismatch, empty drop list, unreachable service, reduced motion, and keyboard navigation (0 axe violations, 0 horizontal overflow).
- README screenshots refreshed in `docs/images/` (`results-light.png`, `results-dark.png`, `results-mobile.png`) from the redesigned UI.
- Fairness harness report (`web/public/data/fairness.json`): FIFO fast group 91.3%, lottery 33.3% vs 33.4% arrival share across 30 seeds, 2,000 customers, 200 units (simulated).

## Not run locally (PostgreSQL required)
- `crates/db` integration paths and `tests/workflow.rs` run in GitHub CI against PostgreSQL 16.
- Faults and load harness reports remain absent until run against PostgreSQL (`scripts/demo.ps1 -Seeds 200`); the dashboard displays explicit "Requires PostgreSQL" placeholders with reproduction commands.
- Acceptance suite (31 tests, `#[ignore]`): pending owner activation.

## Decisions made
- Indigo brand palette (`#4858bd` light, `#b0baff` dark, OKLCH with sRGB fallback) with separate semantic feedback colors and distinct chart series (`--chart-fifo`, `--chart-lottery`, `--chart-confirmed`, `--chart-held` with diagonal hatch pattern, `--chart-available`).
- Live view places drop KPIs, inventory ledger, stacked bar, receipt timestamps, and audit status up front before queue entries and lottery proof.
- Lottery proof keeps commitment, seed, and in-browser SHA-256 verification visible in three numbered steps, with a separate collapsible ticket-order illustration using real SHA-256 prefixes of example entries A, B, C under an all-zero seed.
- Polling (`usePolling`) keys state by resource key, blocks overlapping in-flight requests, records local receipt timestamps, and flags stale board/audit snapshots on transient refresh errors without leaking prior drop data across drop switches.

## Gotchas / do not
- `./verify` checks root Cargo targets only; keep `web` checks (`npm test`, `npm run build`) and `docs/design/browser-check.cjs` part of local verification.
- Never add code comments, docstrings, em dashes in UI copy, or AI attribution (`scripts/guard.py` enforces comment and attribution checks).
- Do not modify files in `scripts/protected-paths.txt` unless strictly required in a separate labeled commit.

## Known gaps
Customer-facing waiting room page, TypeScript SDK, real payment integration, and hosting remain Milestones 2 and 3 (not built).
