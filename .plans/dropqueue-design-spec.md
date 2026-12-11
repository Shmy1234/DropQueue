# DropQueue v3 Operator Dashboard Design Spec

## Scope and baseline
DropQueue is a Rust/Axum/PostgreSQL reservation engine with commit-reveal lottery admission, timed holds, simulated signed payment webhooks, and a React/Vite/TypeScript operator dashboard (`web/`). The fairness harness result (`web/public/data/fairness.json`) is simulated (30 seeds, 2,000 customers, 200 units per seed: 91.3% FIFO vs 33.3% lottery win share for the 10 ms group against 33.4% arrival share). Fault and load reports require a live PostgreSQL instance and are not fabricated in the UI.

## Functionality matrix
| Capability | Classification | Notes |
|---|---|---|
| Live drop selector, KPIs, and phase status | Existing, redesigned | Polls `/api/v1/drops` and `/api/v1/drops/:id/board` |
| Inventory ledger, stacked bar, and audit status | Existing, enhanced | Moved up front; shows board and audit receipt timestamps and stale notices |
| Queue status filters, countdowns, and scrollable table | Existing, enhanced | Focus restored to "all" on empty-filter reset; keyboard-scrollable table region |
| Lottery commitment, seed, browser SHA-256 check, and proof table | Existing, redesigned | Three numbered steps kept visible; mismatch and unavailable states preserved |
| Ticket-order hash illustration | Presentation-only | Collapsible conceptual illustration with real SHA-256 prefixes for entries A, B, C under an all-zero seed; reduced-motion instant |
| Harness fairness comparison and fault/load placeholders | Existing, redesigned | Equal 0-100% scale, arrival share markers, explicit simulated/measured labels, error preservation |
| Customer waiting room, real payments, TypeScript SDK | Future concept (not built) | Not rendered as interactive controls |

## Visual direction and tokens
- Direction: Fair commerce instrument using paper-white light surfaces (`#f6f5f1` canvas, `#fffefa` surface) and deep slate dark surfaces (`#10131d` canvas, `#171c2a` surface).
- Brand identity: Indigo (`#4858bd` light, `#b0baff` dark) defined with semantic OKLCH tokens and sRGB hex fallbacks in `web/src/styles.css`.
- Semantic feedback separated from chart series: `--success`, `--warning`, `--danger`, `--info` vs `--chart-fifo`, `--chart-lottery`, `--chart-confirmed`, `--chart-held` (plus diagonal hatch pattern), and `--chart-available`.
- Typography: Grotesk UI sans (`Inter`, system fallback), tabular numerals for all counts/tables/metrics, monospace (`Geist Mono` fallback) for IDs, hashes, and CLI commands, tight display headlines (`-0.035em`).
- Controls: 44 px minimum target height, explicit `:focus-visible` outline, forced-colors rules, and `prefers-reduced-motion: reduce` disabling transitions.

## State and resilience contracts
- Polling (`web/src/hooks.ts`) prevents overlapping requests, resets immediately when the selected drop changes (preventing stale cross-drop flashes), and captures ISO receipt timestamps displayed in local time.
- Transient board or audit refresh errors retain the last known snapshot while flagging stale state clearly (`Connection lost, retrying`, `Stale, retrying`, `Audit refresh failed. Last available audit shown.`).
- Harness report reload (`web/src/Results.tsx`) guards against out-of-order responses, preserves previously loaded reports on partial failure, and keeps keyboard focus on the reload button via `aria-disabled`.
