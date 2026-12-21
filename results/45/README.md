# Reservation safety on local PostgreSQL

Measured on 21 December 2026 at `806ab2b6a3d19c7ac9a1241611a642de4d3434ea`. The Windows x86-64 host ran the debug service, harness and PostgreSQL 18.7 together with 16 logical CPUs. Rust 1.100.1, Python 3.11.9, default database durability, SCRAM authentication and a manual service clock. These are local observations. The simulated fairness results use a different workload.

## Fault campaign

All 200 distinct seeds (1-200) were valid. Zero runs showed oversell, double confirmation, idempotency mismatch, lost confirmation or inventory mismatch. All 395 planned process kills recovered. Of 11,356 delayed deliveries, 6,806 were duplicates and 1,137 arrived after expiry. PostgreSQL contained exactly 4,550 distinct webhook events. The 2,895 confirmed reservations matched 2,895 confirmation rows and claimed exactly 4,107 confirmed units out of 4,386. No units remained held.

Across the 200 per-seed maxima, recovery p50 was 3,528 ms and p95 was 8,858 ms. Each seed has one to three kills, so its nearest-rank p95 is its maximum. Parallel local contention affects these timings. With zero violations in 200 runs, the rule-of-three approximate 95% upper bound is 1.5% per run under independent representative sampling. This workload does not establish production risk.

[One row per seed](faults.csv) records planned and completed kills, webhook deliveries, invariant counters and an independent read of the final database. Each of eight workers runs one seed at a time in its own database. The planner draws 40-120 customers and 5-40 units. Every run targets the first hold attempt and up to two joins. Recovery includes launching the replacement on the same database, passing health checks and restoring business time. The harness dispatches a request before termination and retries after recovery. Scheduling does not guarantee that the first request reached a particular transaction boundary.

Every scheduled delivery has a positive offset. The delayed count includes retries, and late deliveries are the subset scheduled past the 180-second hold deadline. Duplicate IDs should produce just one stored event per distinct ID. A completed seed needs all planned restarts, at least one duplicate and at least one delayed delivery. Missing or failed runs and incomplete coverage are invalid. A completed audit with a mismatch counts as a violation. The summary exits unsuccessfully for either outcome.

The Rust audit checks each hold against its own units and confirmation record. The separate SQL read compares confirmed holds with confirmation rows, sums confirmed quantities against confirmed inventory, checks inventory size against the plan and checks for remaining held units. The CSV's violations column sums Rust counters. The status also checks the independent comparisons.

## Load

One sequential sweep before the campaign, with a fresh database per level, 128 customers and 128 units each. All 128 holds confirmed at each level with zero errors or reported violations. Each row links to the raw report.

| Concurrent customers | Hold p50 ms | p95 ms | p99 ms | Confirmed units/s |
| ---: | ---: | ---: | ---: | ---: |
| [1](load-1.json) | 7.165 | 9.849 | 12.276 | 29.18 |
| [8](load-8.json) | 57.296 | 99.019 | 119.900 | 27.20 |
| [32](load-32.json) | 110.957 | 234.968 | 268.565 | 47.63 |

Latency uses nearest ranks for successful initial hold requests. Goodput divides confirmed units by wall time from customer scheduling through payment completion, including entry, polling and hold replay. A single sweep cannot establish a capacity limit or replace a repeated CI benchmark.

## Reproduce in PowerShell

Use a clean checkout of the evidence branch with PostgreSQL 18 and Git for Windows installed. Use an unused loopback port and new target paths. The campaign refuses to reuse its output directory. Keep the generated credentials in the ignored target directory and stop the cluster after verification.

```powershell
$ErrorActionPreference = 'Stop'
$env:Path = "C:\Program Files\PostgreSQL\18\bin;$env:Path"
if (Get-NetTCPConnection -LocalPort 58452 -ErrorAction SilentlyContinue) { throw 'Port in use' }
if ((Test-Path target/pg45) -or (Test-Path target/dq45.key) -or (Test-Path target/runs45)) { throw 'Use a fresh checkout' }
cargo build --locked --bins
if ($LASTEXITCODE) { throw 'Build failed' }
[guid]::NewGuid().ToString('N') | Set-Content target/dq45.key -Encoding ascii
initdb -D target/pg45 -U dq45 -A scram-sha-256 --pwfile=target/dq45.key -E UTF8 --locale=C
if ($LASTEXITCODE) { throw 'Initialization failed' }
pg_ctl -D target/pg45 -l target/pg45.log -o "-h 127.0.0.1 -p 58452" start
if ($LASTEXITCODE) { throw 'Startup failed' }
try {
    $env:DATABASE_URL = "postgresql://dq45:$(Get-Content target/dq45.key)@127.0.0.1:58452/postgres"
    foreach ($c in 1,8,32) {
        target/debug/dropqueue-harness.exe load --customers 128 --units 128 --concurrency $c --database-url $env:DATABASE_URL --service-bin target/debug/dropqueue.exe --report "results/45/load-$c.json"
        if ($LASTEXITCODE) { throw "Load failed at $c" }
    }
    python scripts/measure_faults.py
    if ($LASTEXITCODE) { throw 'Launcher failed' }
    python scripts/fault_summary.py
    if ($LASTEXITCODE) { throw 'Check faults.csv and target/runs45' }
    python scripts/test_fault_summary.py
    if ($LASTEXITCODE) { throw 'Summary tests failed' }
    & 'C:\Program Files\Git\bin\bash.exe' ./verify --full
    if ($LASTEXITCODE) { throw 'Verification failed' }
} finally {
    pg_ctl -D target/pg45 -m fast stop
    Remove-Item Env:DATABASE_URL
}
```

The initial launcher used a relative executable path and failed before any seed started. The corrected launcher resolves the executable first. The baseline smoke run and regression fixtures are excluded from the campaign.
