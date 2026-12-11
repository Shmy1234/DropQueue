# DropQueue v3 Verification Record

## Automated checks
- `web/`: `npm test` (23 Vitest tests across `App.test.tsx`, `Results.test.tsx`, `format.test.ts`, `tabs.test.ts`, `theme.test.ts`) and `npm run build` (`tsc --noEmit && vite build`).
- Real browser check (`node docs/design/browser-check.cjs`): Playwright Chromium (`channel: "chrome"`) with `axe-core` at 1440 px and 375 px in both dark and light themes.

## Browser scenarios verified (24 axe + overflow passes)
1. Harness results view: 6 accessible meters, simulated provenance badge, error recovery preserving prior results and keyboard focus on Reload reports, theme toggle persistence across reload.
2. Live drop view (populated fixture): drop KPIs, inventory ledger and audit chip, board and audit receipt `<time>` elements, skip link focus to `<main>`, tablist keyboard navigation (`End`, `ArrowLeft`), queue filter empty-state recovery restoring focus to `all`, keyboard horizontal scroll on narrow table (`ArrowRight`, `ArrowLeft`), lottery proof table, and collapsible ticket-order illustration.
3. Stale board and audit notice: transient HTTP 503 after load preserves previous snapshot, surfaces `Connection lost, retrying`, `Stale, retrying`, and `Audit refresh failed. Last available audit shown.`, and stays axe-clean.
4. Sealed seed and empty queue under `prefers-reduced-motion: reduce`: verifies `0s` transition duration on tickets, verifies drop switch drops previous drop heading and audit chip (`Audit unavailable.`), verifies sealed state and empty queue copy.
5. Commitment mismatch, loading skeleton, empty drop list, and unreachable service recovery via keyboard (`Try again`).

## README screenshots
Refreshed via `node docs/design/browser-check.cjs --update-readme-shots`:
- `docs/images/results-light.png` (1440 px light)
- `docs/images/results-dark.png` (1440 px dark)
- `docs/images/results-mobile.png` (375 px dark)
