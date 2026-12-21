# DropQueue progress

## 21 December 2026

Issue #47 extends #45 on PR #46. The harness checks each webhook outcome and audits both missing and unexpected confirmations. Reports with missing, unknown, repeated or malformed counters are invalid. The loading status stays opaque in both themes, with Playwright and axe checks at 0, 400 and 800 ms.

The [debug rerun](results/47/README.md) on isolated PostgreSQL 18.7 produced 200 valid seeds, zero invalid seeds and zero observed violations. All 595 kills recovered, including 200 between a webhook and its first retry. The three load reports include 384 raw hold timings. The [original evidence](results/45/README.md) remains available.

Issue #48 hardens the offline checks on PR #46. The reader requires the published CSV header, 200 rows of the declared width and four integer zero load violation counters. Temporary file tests cover hidden oversell and inventory mismatch values, malformed rows, invalid counters and duplicate JSON keys. The existing 200 seeds and 384 timings passed unchanged.

## Next

Review PR #46 and its CI results. The measurements cover a synthetic workload on one Windows host.
