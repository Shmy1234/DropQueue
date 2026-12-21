# One purchase after a service restart

On 21 December 2026 a fresh local Windows clone built the locked Release binaries and completed the [smoke test](../../scripts/recovery.py). The buyer joined, received a one-unit hold and paid. After terminating the service, a new process returned the original confirmed outcome for the repeated signed event. The same entry token showed `purchased`. SQL found one each of entry, hold, webhook event, confirmation and unit, with one matching confirmed hold across all five tables.

## Reproduce

Use a regular Windows x86-64 account with Git for Windows, Python 3.11.9, rustup, MSVC build tools and PostgreSQL 18.7 binaries. The pinned Rust toolchain is 1.100.1. Cargo needs its locked dependencies cached or available to download. No running PostgreSQL service, Node installation, API keys or Python packages are required.

```powershell
git clone https://github.com/Shmy1234/DropQueue.git dq49
Set-Location dq49
git checkout --detach f84a2ccbca34d9c885434def6338a6145f7e94ba
$env:Path = "C:\Program Files\PostgreSQL\18\bin;$env:Path"
python scripts/local_release.py
python scripts/test_disposable.py
python scripts/local_release.py --measure target/repeat.jsonl
python scripts/check_release.py target/repeat.jsonl
python scripts/test_release.py
```

Run each command only after the previous succeeds. The pinned runner predates the published data. From the checkout containing this page, run `python scripts/check_release.py` to check the [committed export](load.jsonl) without Rust or PostgreSQL.

The [runner](../../scripts/local_release.py) checks for clean Git status and builds with `cargo build --release --locked --bins --jobs 2 --target-dir target/dq49`. Choose a new output filename for each attempt. The [cluster helper](../../scripts/disposable.py) ignores inherited PostgreSQL connection settings, generates a SCRAM password, binds 127.0.0.1 on a temporary port and checks the data directory, fsync, full-page writes and synchronous commit. The harness receives a short-lived database URL as a process argument. Use a trusted machine. Normal exits and exceptions stop the private cluster and delete its temporary directory. The failure test raises inside that context and checks the port and directory. Forced termination of the runner or host can bypass cleanup.

## Measured Release runs

The [protocol](protocol.md) was committed at `f30cbb65b87eda44b655dcdf932fec0e1583ba24` before measurement. All nine scored runs completed, with **1,152 confirmed units, 0 invalid runs, 0 errors and 0 observed violations**. One additional warmup succeeded and was excluded. No runs were replaced. Each cell shows the median of three runs followed by the minimum and maximum.

| Concurrent buyers | Hold p50 ms | Hold p95 ms | Hold p99 ms | Confirmed units/s |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 4.110 (4.096-4.524) | 5.876 (4.957-6.681) | 8.168 (7.417-9.625) | 49.126 (43.256-56.136) |
| 8 | 24.005 (17.231-28.331) | 48.794 (36.133-51.970) | 65.977 (63.402-106.934) | 59.183 (48.482-69.006) |
| 32 | 70.097 (69.501-84.240) | 120.779 (108.996-156.526) | 132.095 (112.377-165.987) | 70.109 (61.851-83.669) |

More simultaneous buyers coincided with higher median goodput and longer waits to secure a hold. Goodput ranges at 8 and 32 overlapped. The scored intervals lasted only 1.530 to 2.959 seconds, while whole scored processes took 5.523 to 10.367 seconds. In the separate campaign smoke test, initial startup took 0.853 seconds and restart took 1.359 seconds. These two observations do not estimate typical recovery time.

### Independent reviewer observation

A second campaign on a shared host also confirmed 1,152 scored units with zero observed violations. Median goodput declined from 29.150 to 22.285 to 16.814 units/s at concurrency 1, 8 and 32 respectively. These reviewer observations are separate from the stored export. Host contention was uncontrolled in both campaigns. The opposite trends preclude a general scaling claim.

## Evidence checks

The first JSON line records the build revision, tool versions, SHA-256 digests of the service, harness and Cargo.lock, cluster settings and smoke evidence. Startup and restart seconds cover process launch through health and manual clock setup. Each subsequent line records exit status, whole process seconds, the [harness report](../../src/harness/load.rs) and six SQL counts in the order above. Index 0 is warmup. Indices 1-9 follow the frozen order. The [offline reader](../../scripts/check_release.py) checks internal consistency and recomputes metrics. It cannot authenticate the host or prove which executable ran.

A semaphore limits simultaneous customer flows, including entry, polling, hold, replay and payment. Only the initial successful hold request contributes to latency. Goodput includes the entire customer flow. Database creation, service launch, clock setup, drop creation, final SQL checks and shutdown are outside the scored interval. Each process starts cold even after the excluded warmup. Manual business time stays fixed while elapsed time uses a monotonic clock.

The generator, service and database shared a Windows host with 16 logical CPUs. Other users of CPU and disk were uncontrolled. Three observations per level give a range, with p99 based on the second slowest hold per run. This synthetic FIFO workload has exactly enough inventory and no expiry, remote payments or network distance. It cannot establish production capacity, isolate a bottleneck or show a speedup over the [earlier debug sweep](../47/README.md).

The current reader checks warmup and scored runs alike. Each hold must fit inside the elapsed interval and their sum must fit inside concurrency times that interval. Rust truncates individual durations to whole microseconds, so no per-sample allowance is necessary. The reader allows two units in the last place of the elapsed microseconds for conversion to floating-point seconds and multiplication by one million. The concurrency levels are powers of two, so scaling this budget introduces no additional rounding.

On the current branch, run `python scripts/local_release.py` followed by `python scripts/test_recovery.py` with the PostgreSQL tools on PATH. The strengthened smoke test checks the buyer, paid hold, successful event, stored response, confirmation and unit after restart both before and after duplicate delivery. The regression tests corrupt private databases and verify where delivery stops. The historical export contains the original six counts and cannot demonstrate these additional checks retroactively.
