# DropQueue | Fair Admission. Transactional Reservations. Auditable Outcomes.

A limited drop must survive simultaneous buyers, expiring holds, duplicate payments and process restarts without confusing admission fairness with inventory correctness.
DropQueue separates SHA-256 commit-reveal admission from a Rust/PostgreSQL reservation engine, with database invariants and a fault harness designed to make both inspectable.

**Rust / Axum / PostgreSQL 16 / React + TypeScript + Vite / local operator showcase**
**Sahil Regonda ([Shmy1234](https://github.com/Shmy1234))** ? [Architecture](docs/architecture.md) · [Design decisions](docs/adr/) · [Walkthrough](docs/video-notes.md)

![DropQueue operator dashboard: queue ledger, event stream and inventory for a simulated drop](docs/images/results-dark.png)

## In short

*High-demand ticket reservation.* I built DropQueue to handle high-demand ticket sales without overselling inventory. I implemented inventory holds and a verifiable lottery to reduce the advantage of faster internet connections. In simulations with two thousand buyers competing for two hundred items, the fastest third of buyers received ninety-one percent of the inventory under first-come, first-served, compared to thirty-three percent with my lottery.

**Walkthrough video:** [watch the two-minute demo](docs/media/walkthrough.mp4). It walks through the real app, the key code and the measured results, with music, sound effects and burned-in captions. An [SRT copy](docs/media/walkthrough.srt) and the [image credits](docs/media/walkthrough-credits.md) are alongside.

## Headline Performance & Verification Metrics

**Fairness is simulated. Fault and load results below were measured locally with debug builds on PostgreSQL 18.7.** Output path (gitignored; generate locally with the command below): `web/public/data/fairness.json`. The simulation uses 30 seeds (`1-30`), 2,000 customers and 200 units per seed; one-way latency groups are 10, 60 and 250 ms, with reaction delay uniform in 0-200 ms.

| Latency group | Population share | FIFO unit win share | Lottery unit win share | Provenance |
| --- | ---: | ---: | ---: | --- |
| Fast, 10 ms | 33.4% | 91.3% | 33.3% | simulated |
| Medium, 60 ms | 33.4% | 8.7% | 32.9% | simulated |
| Slow, 250 ms | 33.3% | 0.0% | 33.8% | simulated |

Percentages are rounded independently. Reproduce the committed fairness experiment without PostgreSQL after building the harness:

```sh
cargo build --bin dropqueue-harness
cargo run --bin dropqueue-harness -- fairness --seeds 1-30 --customers 2000 --units 200 --report web/public/data/fairness.json
```

| Evidence boundary | Result | Reproduction / source |
| --- | --- | --- |
| Reservation safety under process kills and webhook retries | **0 violations in 200 valid seeds**, 0 invalid. All 595 restarts recovered, including 200 before a duplicate webhook. 2,895 confirmations matched 4,107 inventory units. | [Measured campaign and per-seed evidence](results/47/README.md) |
| Hold latency p50 / p95 / p99 and goodput | At concurrency 32, **123.538 / 220.321 / 226.350 ms** and **50.90 confirmed units/s** on one Windows host | [Local measurements at concurrency 1, 8 and 32](results/47/README.md#load) |
| Zero-Postgres live-drop walkthrough | 8 customers, 10 inventory units, paused deadlines and simulated audit receipt | **simulated demo data**; [demo.ts](web/src/demo.ts) |
| Web verification | 25 Vitest tests passed; production build passed | Recorded local run; `npm --prefix web test`, `npm --prefix web run build` |
| Browser walkthrough | 0 axe violations, no horizontal overflow at 1440px | Recorded headless Chrome run; [PROGRESS.md](PROGRESS.md) |

The fixture uses real SHA-256 commitment and customer ticket hashes, verified in the browser. Its audit receipt and inventory are simulated. Harness panels remain tied exclusively to report files and show **Requires PostgreSQL** until fault/load reports exist.

## Key Engineering Highlights & Tradeoffs

- **Fairness with a verifiable commitment.** Publish `SHA-256(seed)` before admission; rank lottery-window entrants by `SHA-256(seed || customer reference)`; reveal the seed after closing so the order can be recomputed. Later arrivals queue FIFO. This removes the modeled latency advantage inside the window without solving identity/Sybil abuse.
- **Correctness at the transaction boundary.** One row per unit, check/foreign-key constraints, confirmations keyed by hold, and idempotency responses committed with their state changes keep retries tied to durable outcomes.
- **Deliberate per-drop serialization.** A PostgreSQL row lock serializes operations on one drop, simplifying invariant reasoning while bounding throughput by transaction latency. See [ADR 0005](docs/adr/0005-per-drop-row-lock.md).
- **Time is an injected dependency.** Hold and payment deadlines take effect when due on the injected clock. Domain rules stay pure and synchronous; SQL does not choose business time using `now()`.
- **Fault coverage.** The harness schedules a request before each join or hold kill. Scheduling alone cannot prove the request reached the service. A separate restart between a webhook and its first duplicate tests whether the stored response survives. See the [earlier campaign](results/45/README.md) for the original workload.

## Website

The `site/` folder holds the public Next.js site: an animated queue scene on the homepage, simulated scenarios from seeded harness runs, and a signed-in workspace with a dashboard, library, tool pages and an AI copilot.

| Home | Dashboard | Dashboard (dark) |
| --- | --- | --- |
| ![DropQueue site homepage with animated queue scene](docs/images/site-home.png) | ![DropQueue site dashboard](docs/images/site-dashboard.png) | ![DropQueue site dashboard in dark mode](docs/images/site-dashboard-dark.png) |

**Look and motion.** Warm paper palette with a fine grain texture, Fraunces display type and an accent rule drawn under each heading. Workspace sections rise in with a short stagger on every page change, headline dashboard counts tick up to their real values, homepage scenarios reveal as they scroll into view, and cards and primary buttons lift or glow on hover. The sidebar stays pinned to the viewport. All motion is off under `prefers-reduced-motion`.

Setup (PostgreSQL, `site/.env`, seed and dev server) is in [site/README.md](site/README.md). Sign-in only works on the origin set in `BETTER_AUTH_URL`.

## Standalone release

Run `bash scripts/package.sh release` or `./scripts/package.ps1 -Profile release`
with Rust, Node.js and Python 3.9+ installed. Extract
`artifacts/release/dropqueue-release.zip` and follow [RUN.md](docs/RUN.md).
The operator workspace at `/` uses an in-memory bearer key. Share only the
customer link at `/?drop=DROP_ID`. Development mode supports simulated payments.
The archive deliberately excludes local reports and secrets.

## System Architecture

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

| Module | Responsibility |
| --- | --- |
| [crates/domain](crates/domain) | Pure lottery/frontier rules and state machines |
| [crates/app](crates/app) | Ports, use cases and application models |
| [crates/db](crates/db) | PostgreSQL adapter, constraints and migrations |
| [crates/http](crates/http) | Axum routes, authentication and idempotency envelope |
| [src](src) | Service composition and fault/load/fairness harness binaries |
| [web](web) | Operator dashboard, proof verification and labeled demo fixture |
| [acceptance](acceptance), [tests/workflow.rs](tests/workflow.rs) | Owner's black-box suite and database workflow checks |

## 60-Second Interactive Demo

**Zero PostgreSQL, Rust or running service required.** Node 20+ and web dependencies are required; install once with `npm --prefix web install`. From the repository root, start with one command:

```sh
npm --prefix web run dev -- --open "/?demo=1&tab=results"
```

The dashboard runs at `http://localhost:5173/?demo=1&tab=results`. In restricted PowerShell, use `npm.cmd`.

1. In **Harness results**, compare FIFO and lottery bars against each latency group's population marker. Check the **simulated** label and unavailable fault/load panels.
2. Open **Live drop** and inspect the eight-customer snapshot, inventory ledger, simulated audit receipt and **holding** queue filter.
3. Select **Open lottery proof**: the side sheet shows the commitment, revealed seed and passing in-browser SHA-256 check.
4. In the sheet, open **How lottery ranking works**; use **Play**, **Reset** and **Step** to explore the conceptual arrival-to-hash ordering illustration.

`demo=1` explicitly selects the fixture. Normal URLs use the service when available and fall back to clearly labeled simulated data on connection/server errors.

| Harness results | Lottery proof sheet |
| --- | --- |
| ![DropQueue harness results: FIFO versus lottery win share by latency group](docs/images/results-light.png) | ![DropQueue lottery proof side sheet](docs/images/proof-sheet.png) |

| Live drop, 390px | Harness results, 390px |
| --- | --- |
| ![DropQueue mobile live drop](docs/images/live-mobile.png) | ![DropQueue mobile harness results](docs/images/results-mobile.png) |

For the service-backed path, install Rust per [rust-toolchain.toml](rust-toolchain.toml), Node and PostgreSQL 16 with database-creation permission:

```powershell
$env:DATABASE_URL = "postgresql://postgres:postgres@localhost:5432/dropqueue"
scripts/demo.ps1
```

```sh
DATABASE_URL=postgresql://postgres:postgres@localhost:5432/dropqueue scripts/demo.sh
```

The scripts build binaries, write fairness/10-seed fault/load reports, start the service, seed a drop with simulated customers over about two minutes, and open the dashboard. The full fault experiment is `scripts/demo.ps1 -Seeds 200` or `SEEDS=200 scripts/demo.sh`. Exact underlying commands are in [demo.ps1](scripts/demo.ps1) and [demo.sh](scripts/demo.sh).

## Verification & Reproducibility

```sh
./verify --fast
python scripts/guard.py docs
python scripts/guard.py hygiene
npm --prefix web test
npm --prefix web run build
```

On Windows, use Git Bash: `bash ./verify --fast`. The verifier runs documentation/hygiene guards and Rust formatting, Clippy and tests. Database tests and [tests/workflow.rs](tests/workflow.rs) require `DATABASE_URL`; without it, a green command does not establish database behavior. Web checks run separately. The recorded web count is **25 passed**. The **31 ignored acceptance tests** remain pending owner activation; no acceptance pass is claimed. To run them with PostgreSQL when activated:

```sh
cargo test --test acceptance -- --include-ignored
```

No dedicated README-string parity test or Prettier check is configured. Current verification history and environment limits are recorded in [PROGRESS.md](PROGRESS.md).

## Scope & Limitations
- Payments are simulated; nothing here validates a live payment provider.
- Virtual customers and one machine running service, harness and PostgreSQL are not independent users or machines.
- Operations on one drop are serialized by a row lock ([ADR 0005](docs/adr/0005-per-drop-row-lock.md)), so one drop's throughput is bounded by transaction latency.
- No identity verification: one person can join under several references.
- Zero violations in N seeded runs is not a proof; the report states the 95% upper bound on the per-run violation rate.
- The waiting room uses a tab-scoped entry token and estimates wait from admission batches. A standalone TypeScript SDK and hosting remain outside this local release.
