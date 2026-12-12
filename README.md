# DropQueue

Fault-tolerant reservation infrastructure for limited drops: a fair admission queue and a transactional reservation engine (Rust, Axum, PostgreSQL) that cannot oversell, even through retries, duplicate and late payment webhooks, and process kills.

![Harness results view in light theme: FIFO vs lottery win share by latency group](docs/images/results-light.png)

<p>
  <img src="docs/images/results-dark.png" alt="Harness results view in dark theme" width="68%">
  <img src="docs/images/results-mobile.png" alt="Harness results view at 375 px width" width="24%">
</p>

## Problem
When a limited drop opens, thousands of customers press "buy" in the same second. Typical systems sell more units than exist, confirm one payment twice, lose a paid order after a crash, or rank customers by network latency. Organizers cannot prove afterwards that the sale was correct or fair.

## What it does
- **Provably fair admission.** The operator commits to a seed (`SHA-256(seed)`) before the sale. Entries that join during the lottery window are ranked by `SHA-256(seed || customer reference)`; later arrivals queue first come, first served. After the window closes the seed is revealed and anyone can recompute the order.
- **Holds with deadlines.** Admitted customers hold units for a limited time. A signed payment webhook confirms the hold, or the hold expires and the units return. Due transitions take effect at the moment they become due on the injected clock, so a restart changes nothing.
- **Invariants live in the database.** One row per unit, check and foreign-key constraints, a confirmation table keyed by hold, idempotency responses written in the same transaction as the change they describe.
- **Fault harness.** Seeded plans kill and restart the real service process, duplicate and delay webhooks past hold deadlines, then audit the database directly.
- **Operator dashboard** (React, Vite, TypeScript): live inventory, queue, lottery proof check in the browser, audit status and harness results, every number labelled measured or simulated.

## Architecture
```mermaid
flowchart LR
  C[Customers] -->|HTTP + entry token| H
  P[Payment provider, simulated] -->|signed webhook| H
  O[Operator dashboard] -->|HTTP + operator key| H
  subgraph S[dropqueue service]
    H[http: routes, auth, idempotency envelope] --> A[app: ports and use cases]
    A --> D[domain: lottery, frontier, state machines, pure]
    DB[db: PostgreSQL adapter] --> A
  end
  DB -->|one transaction per state change| PG[(PostgreSQL 16)]
  HR[dropqueue-harness: faults, load, fairness, demo] -->|spawns, kills, restarts| S
  HR -->|audit views| PG
```
Design records: [docs/spec.md](docs/spec.md), [docs/architecture.md](docs/architecture.md), [docs/adr/](docs/adr/).

## Quick start
Needs Rust (see `rust-toolchain.toml`), Node 20+, and a PostgreSQL 16 server you can create databases on.

```powershell
$env:DATABASE_URL = "postgresql://postgres:postgres@localhost:5432/dropqueue"
scripts/demo.ps1
```
```bash
DATABASE_URL=postgresql://postgres:postgres@localhost:5432/dropqueue scripts/demo.sh
```
The script builds the binaries, produces the three harness reports (fairness, 10 fault seeds, a load run), starts the service, seeds a live drop with simulated customers (real time, about two minutes) and opens the dashboard at http://localhost:5173.

Tests: `./verify --fast`. Database tests and `tests/workflow.rs` run against `DATABASE_URL` (CI provides PostgreSQL). Acceptance tests: `cargo test --test acceptance -- --include-ignored`.

## Results
Every number below is produced by a script in this repository. Rows marked "not yet run" need a PostgreSQL server and are produced by `scripts/demo.ps1 -Seeds 200` (or `SEEDS=200 scripts/demo.sh`); they are not estimated here.

| Result | Label | Value | Produced by |
|---|---|---|---|
| Share of units won by the fast latency group (10 ms) under first come first served | simulated | 91.3% (30 seeds, 2000 customers, 200 units) | `dropqueue-harness fairness --seeds 1-30 --customers 2000 --units 200` |
| Same, with the lottery window | simulated | 33.3% (population share 33.4%) | same command |
| Oversell, double confirmation, idempotency mismatch, lost confirmation under injected faults | measured | not yet run | `dropqueue-harness faults --seeds 1-200 ...` |
| Hold latency p50 / p95 / p99 and goodput | measured | not yet run | `dropqueue-harness load --customers 300 --units 30 --concurrency 32 ...` |

The fairness model assumes latency groups of 10, 60 and 250 ms one way with reaction delay uniform in 0-200 ms; it is a simulation of the ranking logic, not a measurement of real customers.

## Limitations
- Payments are simulated; nothing here validates a live payment provider.
- Virtual customers and one machine running service, harness and PostgreSQL are not independent users or machines.
- Operations on one drop are serialized by a row lock ([ADR 0005](docs/adr/0005-per-drop-row-lock.md)), so one drop's throughput is bounded by transaction latency.
- No identity verification: one person can join under several references.
- Zero violations in N seeded runs is not a proof; the report states the 95% upper bound on the per-run violation rate.
- The customer-facing page, the TypeScript SDK and hosting are Milestones 2 and 3 of the spec and are not built.

## Layout
`crates/domain` pure rules, `crates/app` ports and models, `crates/db` PostgreSQL adapter and migrations, `crates/http` Axum API, `src/` service and harness binaries, `web/` dashboard, `acceptance/` owner's black-box tests, `docs/` spec, architecture, ADRs.
