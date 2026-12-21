# Payment safety across process restarts

The Windows x86-64 host ran the debug service, harness and PostgreSQL 18.7 together on 21 December 2026. It had 16 logical CPUs, Rust 1.100.1 and Python 3.11.9. The disposable cluster listened only on 127.0.0.1 with SCRAM authentication, fsync and synchronous commit enabled. The service used a manual clock.

The binaries came from `c098f51314da615bcb63b33d5e189378fdff1396`. The site fix and stricter Python parser landed during the campaign. The harness reads Git HEAD when writing each report. The executables stayed the same throughout. The final audit used the parser at `6f1a1c6`. [Earlier measurements](../45/README.md) remain available with the original scripts at `3b60ff9`.

## Fault campaign

All 200 seeds (1-200) were valid. No violations were observed. All 595 planned process kills recovered, including 200 restarts immediately before a duplicate webhook. Of 11,356 delayed deliveries, 6,806 were duplicates and 1,137 were late. PostgreSQL stored 4,550 distinct events. All 2,895 confirmed holds matched confirmation rows and accounted for 4,107 confirmed units out of 4,386. No units remained held.

Across the 200 per-seed recovery maxima, p50 was 4,575 ms and p95 was 8,288 ms. Under independent representative sampling the rule of three would give an approximate 95% upper bound of 1.5% per run. These seeds exercise one synthetic workload and cannot establish production risk.

[One row per seed](faults.csv) records coverage, all seven violation counters, recovery measurements and independent SQL totals. Eight workers each ran one seed at a time in a fresh database. Each plan drew 40-120 customers and 5-40 units. The harness scheduled a request before killing the process at the first hold attempt and at up to two joins. Scheduling gives no evidence that a request reached the service or was in flight at termination. A separate kill immediately before the first duplicate delivery exercised stored webhook responses across a restart.

The first on-time terminal event determines whether the hold should confirm. A payment at or after the 180-second deadline cannot confirm a pending hold. Failed, expired and silent holds must remain unconfirmed. The harness checks every observed hold against PostgreSQL and checks each HTTP 200 webhook reply for the correct event ID and outcome. A retry must return the original event outcome even after expiry or an intervening event. Non-200 responses abort the seed.

The exact counters are `oversell`, `double_confirmation`, `inventory_mismatch`, `idempotency_mismatch`, `lost_confirmation`, `unexpected_confirmation` and `webhook_mismatch`. Each must be a nonnegative integer. Missing, repeated, unknown or malformed counters invalidate the seed. Incomplete restart or duplicate coverage also invalidates it. The independent SQL check compares stored events with deliveries minus duplicates, confirmed holds with confirmation rows, claimed quantities with confirmed units and inventory with planned units. No units may remain held. A completed run with a failed comparison or a nonzero counter counts as a violation.

Recovery includes process launch, health checks and clock restoration. With two to four kills per seed, nearest-rank p95 is the slowest recovery in that seed. Parallel database activity and local test runs competed for CPU and disk. Recovery measurements include that contention.

## Load

One sequential debug sweep ran before the fault campaign. Each level used a fresh database, 128 customers and 128 units. All 128 holds confirmed at each level with zero errors or reported violations.

| Concurrent customers | Hold p50 ms | p95 ms | p99 ms | Confirmed units/s |
| ---: | ---: | ---: | ---: | ---: |
| [1](load-1.json) | 6.704 | 9.021 | 11.794 | 32.76 |
| [8](load-8.json) | 12.914 | 41.267 | 51.350 | 34.09 |
| [32](load-32.json) | 123.538 | 220.321 | 226.350 | 50.90 |

Each report contains one `hold_latency_us` sample per successful initial hold request. Sort the samples, take one-based rank `ceil(128 * percentile / 100)` and divide microseconds by 1,000. Goodput divides confirmed units by wall time from customer scheduling through payment completion, including entry, polling and hold replay. One sweep on one host cannot establish production capacity.

Run `python scripts/test_measurements.py` from the repository root to check the exported rows and recompute all nine percentiles and three goodput values without a database.

## Reproduce in PowerShell

Use a clean checkout of the evidence branch with PostgreSQL 18 and Git for Windows installed. Use an unused loopback port and new target paths. The campaign refuses to reuse its output directory. Keep the generated credentials in the ignored target directory and stop the cluster after verification.

```powershell
$ErrorActionPreference = 'Stop'
$env:Path = "C:\Program Files\PostgreSQL\18\bin;$env:Path"
if (Get-NetTCPConnection -LocalPort 58472 -ErrorAction SilentlyContinue) { throw 'Port in use' }
if ((Test-Path target/pg47) -or (Test-Path target/dq47.key) -or (Test-Path target/runs47)) { throw 'Use a fresh checkout' }
cargo build --locked --bins
if ($LASTEXITCODE) { throw 'Build failed' }
[guid]::NewGuid().ToString('N') | Set-Content target/dq47.key -Encoding ascii
initdb -D target/pg47 -U dq47 -A scram-sha-256 --pwfile=target/dq47.key -E UTF8 --locale=C
if ($LASTEXITCODE) { throw 'Initialization failed' }
pg_ctl -D target/pg47 -l target/pg47.log -o "-h 127.0.0.1 -p 58472" start
if ($LASTEXITCODE) { throw 'Startup failed' }
try {
    $env:DATABASE_URL = "postgresql://dq47:$(Get-Content target/dq47.key)@127.0.0.1:58472/postgres"
    foreach ($c in 1,8,32) {
        target/debug/dropqueue-harness.exe load --customers 128 --units 128 --concurrency $c --database-url $env:DATABASE_URL --service-bin target/debug/dropqueue.exe --report "results/47/load-$c.json"
        if ($LASTEXITCODE) { throw "Load failed at $c" }
    }
    python scripts/measure_faults.py
    if ($LASTEXITCODE) { throw 'Launcher failed' }
    python scripts/fault_summary.py
    if ($LASTEXITCODE) { throw 'Check faults.csv and target/runs47' }
    python scripts/test_measurements.py
    if ($LASTEXITCODE) { throw 'Evidence checks failed' }
    python scripts/test_fault_summary.py
    if ($LASTEXITCODE) { throw 'Summary tests failed' }
    & 'C:\Program Files\Git\bin\bash.exe' ./verify --full
    if ($LASTEXITCODE) { throw 'Verification failed' }
} finally {
    pg_ctl -D target/pg47 -m fast stop
    if (!$LASTEXITCODE) { Remove-Item -LiteralPath target/dq47.key }
    Remove-Item Env:DATABASE_URL
}
```
