# DropQueue progress

## 21 December 2026

Issue #49 adds a [local Release workflow](results/49/README.md). The [protocol](results/49/protocol.md) landed at f30cbb6 before measurement. A clean clone of f84a2cc built in 7m 14s with two Cargo jobs. The smoke test confirmed one unit, killed the service and replayed the same signed event after restart. The buyer still saw one purchase. Injected failure testing verified cluster cleanup.

One warmup and nine balanced runs completed on private PostgreSQL 18.7. All 1,152 scored holds confirmed with zero invalid runs, errors or observed violations. At concurrency 32 median p95 was 120.779 ms and median goodput was 70.109 units/s. The [raw observations](results/49/load.jsonl) include process time, measured intervals and SQL counts. CPU and disk contention were uncontrolled. No debug speed comparison was made.

The database-backed workspace suite passed 148 tests and the acceptance suite passed 31. Run `python scripts/check_release.py` and `python scripts/test_release.py` offline. The [200-seed debug campaign](results/47/README.md) and [original results](results/45/README.md) remain unchanged.

## Private library persistence (#51)

Holding the rename POST in a disposable Playwright run reproduced the missing link from Site job 157173070129. React displayed My reports while a separate PostgreSQL connection still read Reports with the star saved. Reloading at that point lost the optimistic name.

The test waits for the star and rename controls to become enabled, then checks the signed-in owner's committed folder ID and star under the new name before reload. It checks the name and star again after reload and retains the sign-in flow. Production code and Release evidence are unchanged.

## Next

Review the measured evidence and CI for #49 and #51 on PR #50. The local exercise covers service restarts with persistent PostgreSQL and synthetic payments. Database failure and live providers are outside its scope.
