# DropQueue release progress

## Local evidence, 2026-12-12

Responsive operator tool remains the entry point. The demo and population fairness shares are simulated. See [release evidence](docs/release-evidence.md) for the source audit, CPU commands and checks.

- Fixed signed webhook timestamp overflow with unsigned distance. Signed HTTP cases accept both 300-second limits and reject 301 seconds and both i64 extremes.
- Measured load rejects zero parameters and fails after writing the report for incorrect confirmation counts, errors or violations. Zero concurrency exited 1. Focused tests cover both supply and demand limits and all five failure counters.
- Windows, Rust 1.100.1, CARGO_BUILD_JOBS=1, isolated loopback PostgreSQL 18.7 with a fresh database per workflow. Default Bash missed Cargo. Git Bash ./verify --fast passed. cargo test --workspace --locked passed 127 tests. Cargo warns about an existing unused serde_json dependency in dropqueue-db.
- Ran the compiled acceptance suite separately with --ignored --test-threads=1. All 31 passed. HTTP workflows checked 8 competing holds for 3 units, same-key concurrent replay, changed quantity rejection, exact expiry and next admission, plus independently hashed lottery order.
- Separate service process, 12 customers, 3 units, concurrency 6. All 3 confirmed with zero errors and zero reported violations. Fault seed 1 injected 1 kill, 50 duplicate deliveries, 88 delayed and 10 late webhooks with zero reported violations. Signed fixtures only. Local reports in ignored artifacts/load.json and artifacts/faults.json.
- Web npm ci --ignore-scripts, npm test -- --maxWorkers=1 (25 passed) and npm run build passed.

## Next gate

Repeat on a permitted online CPU runner with disposable PostgreSQL, package and smoke-test a clean release install, and recheck responsive accessibility in a browser. No deployment or external changes. Local smoke runs establish neither production throughput nor population fairness.
