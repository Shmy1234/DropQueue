# DropQueue progress

## 21 December 2026

Issue #45 measured the debug service on a disposable loopback PostgreSQL 18.7 cluster. All 200 seeds were valid. All 395 process kills recovered, 6,806 duplicate deliveries produced no observed violations and 2,895 confirmed reservations reconciled to 4,107 units. The load sweep covered concurrency 1, 8 and 32. See [commands, limits and raw results](results/45/README.md).

The harness now schedules reachable kills, checks termination and rejects malformed board responses and unexpected hold statuses. Its audit matches inventory to each hold. The campaign checks PostgreSQL independently and distinguishes incomplete runs from violations. No dependencies, service behavior, acceptance settings or verification rules changed.

## Next

Review the campaign and its local timing limits before merging. Existing site and release history remains in Git.
