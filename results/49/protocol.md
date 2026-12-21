# Release protocol for #49

Freeze this file in Git before scoring. One clean source revision, locked Release binaries, one disposable SCRAM cluster on 127.0.0.1 with fsync, full_page_writes and synchronous_commit on. Run sequentially on the shared Windows host without concurrent verification in this checkout. Keep all attempts, including failed exits and incomplete reports. No best-of selection or replacements. An invalid run blocks publication of aggregate scores for that campaign.

1. Smoke test a local signed payment and replay across service death in a separate database. Abort on failure.
2. Warm up once at concurrency 8 with 128 customers and 128 units. Exclude this process from scores. It warms host and cluster caches only.
3. Run three rounds in order (1, 8, 32), (8, 32, 1), (32, 1, 8). Each level occupies each position once. Every invocation including warmup gets a fresh database and service. Each uses 128 FIFO customers for 128 units, one unit each, manual business clock fixed at 2030-01-01 UTC and seed 1. No network payment provider, think time, injected failures or expiry during load.

Record harness process wall time separately. It includes database creation, service startup, setup, load, audit and teardown. Do not attribute the entire difference to startup. Rust Instant times scheduling through completion of entries, polling, initial holds, hold replays and signed webhooks. Score confirmed units divided by those elapsed seconds. For initial successful hold HTTP durations alone take sorted microseconds at one-based ranks 64, 122 and 127, then divide by 1000 for ms. For each metric report median and min to max of the three run values, without pooling.

Require successful exit, complete ordered reports, matching parameters and revision, 128 positive samples, 128 confirmed units, zero errors and zero in all four violation counters. Independently reconcile SQL counts after each process. Preserve raw timings and check derived values offline. Record contention as uncontrolled. No production estimate, debug speed ratio or statistical significance claim.
