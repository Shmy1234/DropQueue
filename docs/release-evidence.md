# Release evidence design

Source review against the cached active revisions, with dates of last push. No code imported or runtime dependencies added.

- [TigerBeetle](https://github.com/tigerbeetle/tigerbeetle/blob/700761beba6448ca0685f5ab112a6edc95696a83/src/state_machine.zig), Apache-2.0, Dec 11 2026. State machine expires_at and ExpirePendingTransfersScanBuilderType separate deadline calculation and scanning. Adopt exact deadline tests. Defer the Zig replicated ledger and its disk and cluster requirements.
- [Jepsen](https://github.com/jepsen-io/jepsen/blob/838503a4d1b33dbbb3f81132af3a4dad941b2899/jepsen/src/jepsen/checker.clj), Dec 10 2026. Core jepsen/project.clj declares Eclipse Public License, repository metadata unspecified. Adopt independent outcome checks inspired by compose and linearizable. Defer Clojure/JVM, Knossos and distributed nodes. A bounded race cannot prove general linearizability.
- [k6](https://github.com/grafana/k6/blob/094443d6e3d39b681c48f9695bd529963a2d975f/lib/executor/constant_arrival_rate.go), AGPL-3.0, Dec 12 2026. ConstantArrivalRate.Run tracks dropped iterations. Benchmark separately if open arrival rates matter. The Go worker pool consumes extra CPU. Keep bounded Tokio clients and reject incomplete measured runs.

## Contracts and checks

Run one CPU build job and a disposable loopback PostgreSQL cluster. The harness starts a separate service, submits HTTP work and reads database audit views. Write measured JSON even on invariant failure, then return failure on errors, violations or fewer or more confirmations than min(customers, units). Reject empty runs. Test valid demand below and above supply plus each failure category.

Exercise the HTTP router with an injected clock and a fresh database per workflow. Compare concurrent same-key replies, changed-payload rejection and inventory at expiry. Recompute lottery hashes independently and compare admissions with sorted tickets. Keep simulated latency shares separate. Signed webhook timestamps must lie within 300 seconds inclusive across the full signed input range. Test extremes before parsing payments.

## Reproduce on a CPU runner

Use an isolated, disposable PostgreSQL service with database creation rights. Set DATABASE_URL to a loopback admin database without credentials in shell history. The harness takes this URL as an argument visible to local processes and recreates databases named for its process ID. Never use a shared cluster. Run from the repository root with the pinned Rust toolchain and Bash.

```bash
set -eu
: "${DATABASE_URL:?isolated PostgreSQL required}"
export CARGO_BUILD_JOBS=1
cargo test --locked --workspace
cargo build --locked --bins
mkdir -p artifacts
suffix=
if [ -f target/debug/dropqueue.exe ]; then suffix=.exe; fi
service="target/debug/dropqueue$suffix"
harness="target/debug/dropqueue-harness$suffix"
"$harness" load --service-bin "$service" --database-url "$DATABASE_URL" \
  --customers 12 --units 3 --concurrency 6 --report artifacts/load.json
"$harness" faults --service-bin "$service" --database-url "$DATABASE_URL" \
  --seeds 1 --report artifacts/faults.json
python -c 'import json,sys; r=json.load(open("artifacts/faults.json")); sys.exit(r["runs"] != 1 or any(r["violations"].values()))'
```

Tear down the disposable service after the run. Payment events are signed test fixtures. Report timing includes local HTTP and database work, with no live provider or external customer traffic. One fault seed is a smoke test only.
