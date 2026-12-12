# DropQueue release progress

## Local evidence, 2026-12-12

Responsive operator tool remains the entry point. The demo and population fairness shares are simulated. See [release evidence](docs/release-evidence.md) for the source audit, CPU commands and checks.

- Fixed signed webhook timestamp overflow with unsigned distance. Signed HTTP cases accept both 300-second limits and reject 301 seconds and both i64 extremes.
- Measured load rejects zero parameters and fails after writing the report for incorrect confirmation counts, errors or violations. Zero concurrency exited 1. Focused tests cover both supply and demand limits and all five failure counters.
- Windows, Rust 1.100.1, CARGO_BUILD_JOBS=1, isolated loopback PostgreSQL 18.7 with a fresh database per workflow. Default Bash missed Cargo. Git Bash ./verify --fast passed. cargo test --workspace --locked passed 127 tests. Cargo warns about an existing unused serde_json dependency in dropqueue-db.
- Ran the compiled acceptance suite separately with --ignored --test-threads=1. All 31 passed. HTTP workflows checked 8 competing holds for 3 units, same-key concurrent replay, changed quantity rejection, exact expiry and next admission, plus independently hashed lottery order.
- Separate service process, 12 customers, 3 units, concurrency 6. All 3 confirmed with zero errors and zero reported violations. Fault seed 1 injected 1 kill, 50 duplicate deliveries, 88 delayed and 10 late webhooks with zero reported violations. Signed fixtures only. Local reports in ignored artifacts/load.json and artifacts/faults.json.
- Web npm ci --ignore-scripts, npm test -- --maxWorkers=1 (25 passed) and npm run build passed.
- Added optional `STATIC_DIR` static workspace serving (`crates/http/src/static_files.rs`, `router_with_static`) with path-traversal protection and `X-Content-Type-Options: nosniff`; verified in `static_workspace_serves_assets_and_blocks_traversal`.
- Added release packaging scripts (`scripts/package.ps1`, `scripts/package.sh`) restricted to `artifacts/release` or `artifacts/portable`, rejecting `..` and symlink/junction paths, avoiding destructive cleanup of caller-supplied directories, including `LICENSE` and standalone `RUN.md`, and emitting a ZIP archive (`artifacts/release/dropqueue-<profile>.zip`). Verified with disposable sentinels (escape/other/junction rejected, unrelated sentinel preserved), clean ZIP extraction, and standalone harness smoke check.
- Smoke-tested the packaged `artifacts/release/` bundle against isolated PostgreSQL 18.7 (`load`, `faults`, `fairness` all exited 0; `/healthz`, `/`, and `/data/load.json` returned 200).
- Verified responsive accessible browser flows on the live packaged server at `1280x800` and `390x844` (zero horizontal overflow, `<main>` and `<h1>` landmarks, interactive tab switching to `Harness results`, all 3 report cards and 6 `role="meter"` bars rendered).
- Fixed broken `README.md` link to gitignored `web/public/data/fairness.json`, updated `FairnessCard` empty-state command for clean checkouts, and replaced fixed demo credentials in `scripts/demo.ps1` and `scripts/demo.sh` with per-run ephemeral secrets.
- Built and packaged optimized release candidate (`scripts/package.ps1 -Profile release -OutDir artifacts/release`, `CARGO_BUILD_JOBS=1`): `dropqueue-release.zip` (3,345,235 bytes), `dropqueue.exe` (4,561,408 bytes), `dropqueue-harness.exe` (3,910,144 bytes).
- Verified unpacked release candidate in a clean temp directory against isolated PostgreSQL 18.7 (`APP_ENV=production`): `load`, `faults`, and `fairness` all exited 0; HTTP happy paths (`GET /healthz`, `/`, `/data/load.json` -> 200) and failure paths (`GET /data/missing.json`, `/../.env.example`, `POST /v1/test/clock` -> 404; unauthenticated `GET /v1/drops` -> 401) passed; responsive UI verified at `1280x800` and `390x844` with zero horizontal overflow and all 3 report cards rendered.

## Next gate

Repeat on a permitted online CPU runner (e.g. GitHub Actions with PostgreSQL service) and verify clean release install there. No deployment or external changes. Local smoke runs establish neither production throughput nor population fairness.
