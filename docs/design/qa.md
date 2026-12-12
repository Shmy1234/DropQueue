# DropQueue v4 QA record

Environment: Windows 11, Chrome via Playwright (`channel: "chrome"`), axe-core, Vite dev server at `http://127.0.0.1:5188` with mocked `/api/v1/drops` routes. No PostgreSQL on this machine.

## Findings and fixes

| Severity | Finding | Fix | Retest |
|---|---|---|---|
| Medium | `Try again` on the unreachable-service and board-error views unmounted during the retry, so keyboard focus fell to `body`, and a failed drop list behind a loaded board gave no notice. | The error view stays mounted with `Retrying...` and `aria-disabled` while the request runs; focus moves to the drop picker when data returns. A stale drop list shows `Drop list is stale. Retrying automatically.` | `browser-check.cjs` asserts focus on `Retrying...` then on the drop picker, all 4 width and theme combinations. Vitest covers the retrying markup. |
| Medium | At 375 px the queue table showed Position, Customer and Arrival; Status, hold expiry and hold state needed a horizontal scroll. | Columns now run Position, Customer, Status, Expires in, Units, Hold, Arrival, with 8 px cell padding under 520 px. Status is visible at 375 px; at 320 px it needs a short scroll. | Column bounding boxes measured at 375 and 320 px. |

## Checks that passed without changes

- axe-core: 0 violations and no page overflow for Harness results and Live drop at 320 px light, 720 CSS px at device scale 2 (200% zoom of 1440 px), and 1440 px with `forced-colors: active`; plus the 24 states in `browser-check.cjs` at 1440 and 375 px in both themes.
- Keyboard at 320 px: skip link, tabs, theme toggle, tab panel, drop picker, seven queue filters, scrollable queue region and the lottery disclosure are reachable in order; each shows a focus outline and is at least 44 px tall.
- Reduced motion: covered by `browser-check.cjs` (ticket transition `0s`, static Step and Reset frames).
- Empty, error and slow states: empty drop list, unreachable service, 300 ms loading skeleton, stale board and audit, commitment mismatch, results reload failure.
- Theme switching persists across reload. The dashboard has no import or export.
- Numbers: README fairness rows (91.3% FIFO, 33.3% lottery vs 33.4% population share, 30 seeds, 2,000 customers, 200 units, simulated) match `web/public/data/fairness.json`, and a fresh run of `dropqueue-harness fairness --seeds 1-30 --customers 2000 --units 200` reproduces the same shares. Fault and load rows read "not yet run" in the README and the app.
- README screenshots show the Harness results view, which this release does not change.
- No secrets: `git grep` for key, token and password assignments finds only the local demo placeholders in `scripts/demo.ps1` (`demo-operator-key` and similar).

## Not verified

- Fault and load harness reports (need PostgreSQL; CI runs the database tests but not the harness).
- Screen readers (NVDA, VoiceOver) were not run; checks used axe and Playwright role and name locators only.
- Real phones and touch input.
