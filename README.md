# DropQueue

A buyer joins a limited ticket sale, holds a unit and pays. If the service restarts before the payment provider retries, the buyer should still see one purchase. DropQueue records the payment response and inventory change in one PostgreSQL transaction. The Rust service exposes the buyer flow over HTTP.

[Watch the walkthrough](docs/media/walkthrough.mp4) · [Captions](docs/media/walkthrough.srt) · [Credits](docs/media/walkthrough-credits.md) · [Architecture](docs/architecture.md) · [Public site setup](site/README.md)

![Operator dashboard showing admission, events and inventory](docs/images/results-dark.png)

## Try the recovery path

From a clean Windows checkout with Git, Python 3.11, Rust via rustup and PostgreSQL 18 command-line tools installed, run in PowerShell as a regular user.

```powershell
$env:Path = "C:\Program Files\PostgreSQL\18\bin;$env:Path"
python scripts/local_release.py
```

The command builds both locked Release binaries, starts private loopback PostgreSQL, admits a buyer and confirms a hold with a locally signed payment. It kills the service, starts a new process against the same database, resends the event and checks the buyer's status and SQL inventory. Success prints **one unit reconciled**. No configured database or provider account is needed. [Pinned setup, teardown and load commands](results/49/README.md)

For a browser-only simulation with Node 22, run `npm --prefix web ci` and `npm --prefix web run dev -- --open "/?demo=1&tab=results"`. The dashboard uses simulated inventory and payments. [Standalone package instructions](docs/RUN.md) cover the service-backed workspace.

## What happened in tests

- **Measured locally, Release.** All 1,152 one-unit purchases confirmed across nine runs. At concurrency 32, median hold p95 was 120.779 ms and median goodput was 70.109 units/s. [Three balanced rounds, raw timings and limitations](results/49/README.md). Check the export offline with `python scripts/check_release.py`.
- **Measured locally, debug.** All 595 planned service restarts recovered across 200 valid fault seeds with zero observed violations. The [debug campaign](results/47/README.md) and [earlier evidence](results/45/README.md) cover simulated failures on one host. No build speedup is inferred.
- **Simulated admission.** With 2,000 buyers competing for 200 units across 30 seeds, the fastest third won 91.3% of units under FIFO and 33.3% in the lottery. Reproduce with `cargo run --locked --bin dropqueue-harness -- fairness --seeds 1-30 --customers 2000 --units 200 --report target/fairness.json`.

## Design tradeoffs

[Cloudflare Waiting Room](https://developers.cloudflare.com/waiting-room/reference/queueing-methods/) illustrates FIFO and random admission. DropQueue [commits to a seed](docs/adr/0002-commit-reveal-lottery.md) before the lottery window and reveals it afterwards so buyers can recompute ranks. Late entrants queue FIFO. One person can still join under several identities.

[Stripe's webhook guidance](https://docs.stripe.com/webhooks#handle-duplicate-events) describes duplicate deliveries. DropQueue stores the response by event ID and enforces one confirmation per hold in the [schema](crates/db/migrations/0001_schema.sql). A [per-drop row lock](docs/adr/0005-per-drop-row-lock.md) orders admissions, expiry and inventory changes. Buyers can wait behind other transactions on the same drop.

Run `./verify --fast` in Git Bash for the repository checks. Database tests need a disposable PostgreSQL instance. See [progress](PROGRESS.md), the [specification](docs/spec.md) and [design decisions](docs/adr/).
