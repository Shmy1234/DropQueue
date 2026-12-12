# PROGRESS

## Current goal
Video-ready local demo on `agent/v5-video-ready`, usable without PostgreSQL.

## What works (verified)
- `cd web; npm run dev`, then open the dashboard with `?demo=1&tab=results` for all five walkthrough steps.
- Live drop automatically uses clearly labeled simulated demo data when the service is unreachable or returns a server error.
- Paused eight-customer snapshot includes balanced inventory, simulated audit receipt, holding deadlines and real SHA-256 commitment and customer ticket hashes.
- Web build passes; all 25 Vitest tests pass.
- Headless Chrome at 1440 px passes tab navigation, all/holding filters, browser commitment check, Play/Reset/Step and automatic fallback. Axe reports no violations; no horizontal overflow.
- `git diff --check`, docs and hygiene checks pass.

## Verification limits
- `bash ./verify --fast` cannot find Cargo for Rust format, lint or tests, both before and after this change. Rust is unchanged.
- PostgreSQL-backed service, fault/load reports and database integration tests were not run.

## Decisions
- Demo hold deadlines use a paused snapshot so the walkthrough remains repeatable.
- Demo audit values are simulated; Harness results remain tied to report files, including `web/public/data/fairness.json`.
- Normal URLs continue to use the running service when it is available; `demo=1` bypasses it for filming.
