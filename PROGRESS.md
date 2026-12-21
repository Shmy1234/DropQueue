# DropQueue progress

## 21 December 2026

Issue #49 adds a [local Release workflow](results/49/README.md). The [protocol](results/49/protocol.md) landed at f30cbb6 before measurement. A clean clone of f84a2cc built in 7m 14s with two Cargo jobs. The smoke test confirmed one unit, killed the service and replayed the same signed event after restart. The buyer still saw one purchase. Injected failure testing verified cluster cleanup.

One warmup and nine balanced runs completed on private PostgreSQL 18.7. All 1,152 scored holds confirmed with zero invalid runs, errors or observed violations. At concurrency 32 median p95 was 120.779 ms and median goodput was 70.109 units/s. The [raw observations](results/49/load.jsonl) include process time, measured intervals and SQL counts. CPU and disk contention were uncontrolled. No debug speed comparison was made.

The database-backed workspace suite passed 148 tests and the acceptance suite passed 31. Run `python scripts/check_release.py` and `python scripts/test_release.py` offline. The [200-seed debug campaign](results/47/README.md) and [original results](results/45/README.md) remain unchanged.

## Private library persistence (#51)

Holding the rename POST in a disposable Playwright run reproduced the missing link from Site job 157173070129. React displayed My reports while a separate PostgreSQL connection still read Reports with the star saved. Reloading at that point lost the optimistic name.

The test waits for the star and rename controls to become enabled, then checks the signed-in owner's committed folder ID and star under the new name before reload. It checks the name and star again after reload and retains the sign-in flow. Production code and Release evidence are unchanged.

## Release validation and recovery (#52)

The reader now rejects impossible maximum and aggregate hold durations, nonstandard JSON constants, blank or missing machine identities, malformed UTC timestamps and unexpected smoke fields. Mutated copies exercise the full reader. The published export and protocol remain unchanged.

Reconciliation requires paid holds and successful payment events. After service restart the smoke test checks the buyer, order, stored receipt and inventory before replay and again afterward. Isolated database mutations exercise both checkpoints.

A separate reviewer campaign confirmed 1,152 units with zero observed violations. Median rates fell from 29.150 to 22.285 to 16.814 units/s at concurrency 1, 8 and 32. Shared-host contention was uncontrolled. Neither campaign establishes a scaling trend.

## Next

Fresh independent review and hosted checks for PR #50 covering #49, #51 and #52 remain with the coordinating reviewer. The local exercise covers service restarts with persistent PostgreSQL and synthetic payments. Database failure and live providers are outside its scope.
