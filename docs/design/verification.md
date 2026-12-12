# DropQueue v5 Verification Record

## Automated checks
- `web/`: `npm test` (Vitest across `App.test.tsx`, `Results.test.tsx`, `demo.test.tsx`, `format.test.ts`, `tabs.test.ts`) and `npm run build` (`tsc --noEmit && vite build`).
- Real browser check (`node docs/design/browser-check.cjs`): Playwright Chromium (`channel: "chrome"`) with `axe-core` at 1440x900 and 390x844 in the single fixed palette.

## Browser scenarios verified (axe + overflow passes at both widths)
1. Harness results: 6 accessible meters, simulated provenance badge, error recovery preserving prior results and keyboard focus on Reload reports.
2. Simulated demo drop (`?demo=1`): queue ledger, event stream and inventory; the lottery proof side sheet opens from `Open lottery proof`, shows a passing SHA-256 check, closes on Escape and returns focus to the trigger.
3. Live drop with a service fixture: skip link focus to `<main>`, tablist keyboard navigation (`End`, `ArrowLeft`), queue filter empty-state recovery restoring focus to `all`, lottery proof table and ticket-order illustration inside the sheet.
4. Stale board and audit notice: transient HTTP 503 after load keeps the previous snapshot and shows `Connection lost, retrying`, `Stale, retrying` and `Audit refresh failed. Last available audit shown.`
5. Sealed seed and empty queue under `prefers-reduced-motion: reduce`: no ticket animations, the drop switch clears the previous heading and audit chip, sealed state and empty queue copy.
6. Commitment mismatch, loading skeleton, empty drop list, unreachable service falling back to the labeled demo, and refused operator key recovery via keyboard (`Try again`).

## README screenshots
Refreshed via `node docs/design/browser-check.cjs --update-readme-shots`:
- `docs/images/results-dark.png` (live drop, simulated demo, 1440 px)
- `docs/images/results-light.png` (harness results, 1440 px)
- `docs/images/proof-sheet.png` (lottery proof sheet, 1440 px)
- `docs/images/live-mobile.png`, `docs/images/results-mobile.png`, `docs/images/proof-sheet-mobile.png` (390 px)
