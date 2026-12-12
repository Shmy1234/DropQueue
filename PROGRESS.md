# PROGRESS (rewrite each session; newest state only; under 60 lines)

## Current goal
v4 on `agent/v4-polish`: video-focused polish. One demo path, labeled fairness numbers, the lottery ticket replay as the "how it works" visual, and walkthrough notes in `docs/video-notes.md`.

## What works (verified)
- Dashboard: `npm test` (23 Vitest tests) and `tsc --noEmit` in `web/`.
- `node docs/design/browser-check.cjs`: Playwright Chrome + axe at 1440 and 375 px in both themes, 24 states, 0 violations, no page overflow, including keyboard retry recovery that keeps focus.
- QA extras in `docs/design/qa.md`: 320 px, 200% zoom and forced colors axe clean; keyboard focus order at 320 px.
- Fairness report reproduced: `dropqueue-harness fairness --seeds 1-30 --customers 2000 --units 200` gives the same shares as `web/public/data/fairness.json` (FIFO 10 ms group 91.3%, lottery 33.3% vs 33.4% population share; simulated).
- Lottery ticket replay with play, pause, step and reset (`web/src/TicketOrder.tsx`, choreography in `docs/design/motion.md`).
- Mobile decision: responsive web only (`.plans/mobile-decision.md`). Queue shows status before secondary columns at 375 px.

## Not run locally (PostgreSQL required)
- Fault and load harness reports (`scripts/demo.ps1 -Seeds 200`); the README and app show "not yet run" and "Requires PostgreSQL".
- `crates/db` integration and `tests/workflow.rs` run in GitHub CI against PostgreSQL 16. Acceptance suite (31 tests, `#[ignore]`) pending owner activation.

## Decisions made
- Responsive web only for mobile; a customer companion waits for the Milestone 2 waiting room and SDK.
- The ticket replay is a conceptual illustration with fixed inputs, labeled as such.
- Error views stay mounted during retry so keyboard focus is never lost.

## Gotchas / do not
- `./verify` checks root Cargo targets only; run `npm test` in `web/` and `browser-check.cjs` (needs Vite on port 5188) as well.
- No code comments, docstrings, em dashes in UI copy, or AI attribution (`scripts/guard.py`).

## Known gaps
Customer waiting room, TypeScript SDK, real payments and hosting remain Milestones 2 and 3. No screen reader or real device test yet.
