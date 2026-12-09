# DropQueue specification

Status: approved 2026-12-08. Scope of this version: the whole v0.1 frame plus a detailed Milestone 1 (reservation core and fault harness). Milestones 2 and 3 get their detailed requirements and acceptance tests in a later spec revision.

## Problem
When a limited drop opens, thousands of customers press "buy" in the same second. Typical systems then sell more units than exist, confirm one payment twice, lose a paid order after a crash, or rank customers by network latency rather than by any rule they can check. Organizers cannot prove afterwards that the sale was correct or fair.

## Users and workflow
- **Operator** (event organizer or merchant) creates a drop: how many units, the price, when it opens, how long the lottery window lasts, how long a hold lasts and how many units one customer may buy. During the sale they watch inventory, queue depth and an audit that shows zero oversell.
- **Customer** joins the drop's waiting room. Everyone who joins during the opening window gets a random position drawn from a seed the operator committed to in advance; later arrivals queue first come, first served. When their position is admitted they hold units for a limited time and pay. The payment confirms the hold, or the hold expires and the units return to the pool.
- **Payment provider** (simulated in v0.1) reports payment results through signed webhooks that may arrive late, twice or out of order.
- **Developer** integrates through the HTTP API (Milestone 1) and the typed TypeScript SDK (Milestone 2).

Journey: operator creates a drop with seed commitment -> customers join -> window closes, seed revealed, lottery positions fixed -> admitted customers hold units -> webhook confirms or hold expires -> next position admitted -> operator audit shows confirmed <= units and no unit confirmed twice.

## Scope
- **Milestone 1, required core (this version's detailed scope):** Rust (Tokio + Axum) reservation service on PostgreSQL 16: drops, admission (lottery window then FIFO), holds with TTL, webhook confirmation, idempotency, authentication, input validation, operator audit; a harness binary for seeded faults, a real-process load smoke test and a fairness simulation.
- **v0.1 release:** Milestone 1, plus Milestone 2 (typed TypeScript SDK and the Next.js customer drop page with waiting room, hold countdown and confirmation) and Milestone 3 (operator dashboard with inventory, queue depth, audit and fairness statistics, a load-results view, hosting on Neon free Postgres and Vercel Hobby, demo).
- **Later:** Stripe test mode, larger virtual workloads, a lightweight event broker if measurements justify one, a reference ticketing application.

## Non-goals
- Replacing real PostgreSQL with an in-memory store for any correctness claim.
- Presenting virtual customers as real users, or one machine's processes as independent machines.
- Kafka, clusters or any paid infrastructure.
- Treating the simulated provider or Stripe test mode as validation of live payments.
- Identity verification and Sybil resistance (one person joining under many references) in v0.1.

## Vocabulary
| Term | Meaning |
|---|---|
| Drop | A sale of a fixed number of identical units at one price, opening at a set time. |
| Unit | One sellable item; stored as one row. States: available, held, confirmed. |
| Entry | One customer reference's place in one drop's queue. |
| Lottery window | The first `lottery_window_seconds` after opening; entries joining inside it are ranked by the seeded lottery. |
| Position | 1-based rank of an entry in the drop's admission order. |
| Admission frontier | Highest position currently admitted. |
| Hold | Units reserved for one entry until a deadline. States: held, confirmed, expired, released, failed. |
| Webhook event | A signed payment result with a unique event id. |

## Milestone 1 functional requirements

### Drops
- **FR-1 Create drop.** An operator creates a drop with: `name` (1-80 characters), `units` (1-10 000), `unit_price_minor` (integer 0-10 000 000), `currency` (three uppercase letters), `opens_at` (RFC 3339), `lottery_window_seconds` (0-3600, default 120; 0 means pure FIFO), `hold_ttl_seconds` (30-1800, default 180), `admission_ttl_seconds` (30-3600, default 120), `max_units_per_customer` (1-10, default 2), `admission_batch` (1-10 000, default equal to `units`) and an optional `seed` (64 hex characters; otherwise drawn from the injected random source). One unit row is created per unit. The response carries the drop id, every effective setting, `window_closes_at` and `seed_commitment`.
- **FR-2 Drop status.** Anyone can read a drop's counts (`units_total`, `units_available`, `units_held`, `units_confirmed`, `entries`), `admission_frontier`, `phase` (`scheduled`, `lottery`, `fifo`, `sold_out`), `opens_at`, `window_closes_at`, `seed_commitment`, and `seed`, which is null until the window has closed.

### Admission
- **FR-3 Join.** A customer joins with a `customer_ref` (1-64 characters from `A-Z a-z 0-9 . _ -`). Joining before `opens_at` is refused with `drop_not_open`. Each reference has at most one entry per drop; a second join under a different idempotency key is refused with `already_joined`. The response carries the entry id, a secret entry token and the arrival class (`lottery` or `fifo`).
- **FR-4 Lottery ranking.** Entries that join at a time `t` with `opens_at <= t < window_closes_at` are lottery entries. Their positions are 1..k in ascending order of `ticket = SHA-256(seed bytes || UTF-8 bytes of customer_ref)`, compared as bytes. Before the window closes their position is reported as null. The order depends only on the seed and the set of references, never on arrival order or timing within the window.
- **FR-5 FIFO after the window.** Entries joining at or after `window_closes_at` get positions k+1, k+2, ... in the commit order of their joins.
- **FR-6 Commitment and proof.** `seed_commitment` is `SHA-256(seed bytes)` and is published at creation. After the window closes, a public proof lists the seed and, for each lottery position, the entry id and ticket; it contains no customer references. Before the close the proof is refused with `window_open`. A customer can recompute their own ticket and check their rank.
- **FR-7 Admission frontier.** Entries with position <= frontier are admitted. The frontier starts at `admission_batch` and advances by one each time an admitted entry ends: its hold is confirmed, released, failed or expired, or it stays admitted for `admission_ttl_seconds` without placing a hold (lapse). An entry has one hold attempt; when it ends, the entry has ended. Lapsed entries cannot hold.
- **FR-8 Event-time semantics.** Every time-based transition (window close, hold expiry, lapse, the admissions they trigger) takes effect at the moment it becomes due on the service clock, whenever the service notices it. Results are therefore the same whether or not the service restarted in between. An entry's status is one of `waiting`, `admitted`, `holding`, `purchased`, `ended`, `sold_out`.

### Holds
- **FR-9 Hold.** An admitted entry without a previous hold may hold `quantity` units (1 to `max_units_per_customer`). The hold is all or nothing and claims available units in one transaction. The response carries the hold id, the unit ids, `amount_minor = quantity * unit_price_minor`, the currency and `expires_at = now + hold_ttl_seconds`. Refusals: `not_admitted`, `hold_exists`, `insufficient_units` (fewer available than requested), `sold_out` (none available and none held), `validation_failed` (quantity out of range).
- **FR-10 Expiry.** A hold still `held` at `expires_at` becomes `expired` at that moment; its units become available and its entry ends.
- **FR-11 Release.** An entry may release its `held` hold; its units become available and the entry ends. Releasing a hold that is not `held` is refused with `hold_not_active`.
- **FR-12 Hold status.** The owning entry can read its hold: status, quantity, amount, `expires_at` and `payment` (`none`, `paid`, `late_refund_due`, `failed`).

### Payments
- **FR-13 Webhook authentication.** A webhook carries `DropQueue-Signature: t=<unix seconds>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>`. A missing or wrong signature, or `t` more than 300 seconds from the service clock, is refused with 401 and changes nothing.
- **FR-14 Event deduplication.** Each `event_id` is processed at most once. A repeated event returns the original outcome and changes nothing.
- **FR-15 Success.** `payment.succeeded` for a `held` hold before `expires_at`, with matching amount and currency, confirms the hold, its units and its entry in one transaction (outcome `confirmed`). For an already confirmed hold the outcome is `already_confirmed`. For an expired, released or failed hold the outcome is `late_payment` and the hold's payment becomes `late_refund_due` with no unit change. A wrong amount or currency gives `amount_mismatch` with no change. An unknown hold gives `unknown_hold`.
- **FR-16 Failure.** `payment.failed` for a `held` hold marks it `failed`, returns its units and ends the entry (outcome `failed`); for any other hold state the outcome is `ignored`.

### Idempotency
- **FR-17 Idempotency keys.** Creating a drop, joining, holding and releasing require an `Idempotency-Key` header (8-128 characters from `A-Z a-z 0-9 _ -`); a missing key is refused with `idempotency_key_required` and a malformed one with `validation_failed`. Keys are scoped to the caller (operator, drop for joins, entry for holds and releases) and the operation. A retry with the same key and body returns the original status and a byte-identical body, refusals included. The same key with a different body is refused with `idempotency_key_reused`. Concurrent requests with one key execute once. The stored response is written in the same transaction as the change it describes.

### Security and validation
- **FR-18 Operator authentication.** Drop creation, the audit and the test clock require `Authorization: Bearer <OPERATOR_API_KEY>`, compared in constant time; otherwise 401.
- **FR-19 Entry tokens.** Entry tokens are signed with `SESSION_SECRET`, bound to one drop and entry and valid 24 hours. A tampered or expired token gets 401; a hold belonging to another entry is reported as `not_found`.
- **FR-20 Input validation.** Request bodies are JSON of at most 16 KiB (413 `payload_too_large` above). Unknown fields and malformed JSON get 400 `invalid_request`; values outside the ranges above get 422 `validation_failed`. Every error body is `{"error": {"code", "message"}}` with no stack traces, SQL or internal identifiers.
- **FR-21 Join rate limit.** Joins are limited per client address to `JOIN_RATE_LIMIT_PER_MINUTE` per clock minute (429 `rate_limited`).

### Operations
- **FR-22 Configuration.** All settings come from the documented environment variables, validated at startup into one typed configuration. A missing or invalid variable stops the process with a non-zero exit and a message naming the variable, never its value.
- **FR-23 Manual clock.** With `CLOCK_MODE=manual`, allowed only when `APP_ENV=test` (startup refuses otherwise), the service clock starts at 2030-01-01T00:00:00Z and moves only through the operator-authenticated test clock endpoint, never backwards (`clock_backwards`). With `CLOCK_MODE=system` that endpoint does not exist (404).
- **FR-24 Startup and health.** Migrations apply at startup (forward only). Once listening, the service writes one JSON log line to stdout with `"msg": "listening"` and `"addr"`. `GET /healthz` returns 200 when the database is reachable.
- **FR-25 Crash safety.** Every state change is one database transaction. After the process is killed at any point and restarted, no partial state is visible, and retries with the same idempotency keys either return the committed response or execute afresh.
- **FR-26 Operator audit.** The audit endpoint reports unit counts by state, late payments and a list of violations, recomputed from the database. The database exposes read-only audit views of units and holds with the columns listed under Testing decisions.

### Harness
- **FR-27 Fault runs.** `dropqueue-harness faults` takes a seed range. For each seed it generates a plan (customers, join times, hold quantities, webhook deliveries with duplicates, delays including ones past the hold deadline, reordering and process kill points), runs it against a fresh database and the real service process on the manual clock, kills and restarts the service at the planned points, retries with the same idempotency keys, then audits the database directly. `--plan-only` needs no database: it prints one JSON line per seed, `{seed, digest, plan}`, where the plan holds only integers, strings, arrays and objects and `digest` is the hex SHA-256 of the plan's compact JSON with object keys sorted.
- **FR-28 Load smoke test.** `dropqueue-harness load` runs a given number of virtual customers at a given concurrency against the real service process; every holder pays. It reports measured latency percentiles, goodput (confirmed units per second), error counts and the same violation counts.
- **FR-29 Fairness simulation.** `dropqueue-harness fairness` simulates arrivals from three equally sized latency groups (one-way latency 10, 60 and 250 ms; reaction delay uniform in 0-200 ms after opening) and compares the share of units won per group under pure FIFO and under the lottery window, using the service's own ranking logic.
- **FR-30 Reports.** Every harness run writes a JSON report with `kind`, `label` (`measured` or `simulated`), seeds, parameters, the git commit and a machine description.

### Harness command line (decision)
```
dropqueue-harness faults   --seeds A-B [--plan-only] --service-bin PATH --database-url URL --report PATH
dropqueue-harness load     --customers N --units U --concurrency C --service-bin PATH --database-url URL --report PATH
dropqueue-harness fairness --seeds A-B --customers N --units U --report PATH
```
With `--plan-only`, `--service-bin`, `--database-url` and `--report` are omitted. The harness creates its own databases on the server named by `--database-url`; it exits non-zero when a run cannot complete.

### Harness report shapes (decision)
```
faults:   {kind, label: "measured", seeds, runs,
           injected: {kills, duplicate_deliveries, delayed_webhooks, late_webhooks},
           violations: {oversell, double_confirmation, idempotency_mismatch, lost_confirmation},
           recovery_ms: {p50, p95}}
load:     {kind, label: "measured", customers, units, concurrency, confirmed_units,
           goodput_units_per_second, latency_ms: {hold: {p50, p95, p99}}, errors, violations}
fairness: {kind, label: "simulated", seeds, customers, units,
           population_share: {fast, medium, slow},
           win_share: {fifo: {fast, medium, slow}, lottery: {fast, medium, slow}}}
```

### HTTP API (decision, version 1)
| Method and path | Caller | Purpose |
|---|---|---|
| `POST /v1/drops` | operator, idempotency key | FR-1 |
| `GET /v1/drops/{drop_id}` | public | FR-2 |
| `GET /v1/drops/{drop_id}/proof` | public | FR-6 |
| `GET /v1/drops/{drop_id}/audit` | operator | FR-26 |
| `POST /v1/drops/{drop_id}/entries` | public, rate limited, idempotency key | FR-3 |
| `GET /v1/entries/me` | entry token | position, arrival, status, `hold_id` |
| `POST /v1/holds` | entry token, idempotency key | FR-9 |
| `GET /v1/holds/{hold_id}` | entry token | FR-12 |
| `POST /v1/holds/{hold_id}/release` | entry token, idempotency key | FR-11 |
| `POST /v1/payments/webhook` | signature | FR-13 to FR-16 |
| `POST /v1/test/clock` | operator, manual mode only | FR-23 |
| `GET /healthz` | public | FR-24 |

Response fields (decision): create drop: `drop_id`, every setting, `window_closes_at`, `seed_commitment`. Join: `entry_id`, `entry_token`, `arrival`. Entry: `entry_id`, `drop_id`, `arrival`, `position`, `status`, `admitted_at`, `hold_id`. Hold (creation, read and release): `hold_id`, `unit_ids`, `quantity`, `amount_minor`, `currency`, `expires_at`, `status`, `payment`. Proof: `drop_id`, `seed`, `seed_commitment`, `lottery: [{position, entry_id, ticket}]`. Audit: `drop_id`, `units_total`, `available`, `held`, `confirmed`, `late_payments`, `violations`. Webhook: `event_id`, `outcome`. Test clock request: `{"now": RFC 3339}`.

Status codes: 200 reads and webhooks, 201 creations, 400 `invalid_request` and `idempotency_key_required`, 401 `unauthenticated`, 404 `not_found`, 409 for state conflicts (`drop_not_open`, `already_joined`, `not_admitted`, `hold_exists`, `insufficient_units`, `sold_out`, `hold_not_active`, `window_open`, `clock_backwards`), 413, 422 `validation_failed` and `idempotency_key_reused`, 429, 503 `unavailable`.

## Milestones 2 and 3 (frame; detailed in a later revision)
- **FR-31 TypeScript SDK.** A typed client for every version-1 endpoint that generates and reuses idempotency keys on retry and maps error codes to typed errors.
- **FR-32 Customer drop page.** Join, waiting room with position and estimated wait, hold with countdown, payment step against the simulated provider, confirmation; empty, loading, error and populated states; WCAG 2.2 AA.
- **FR-33 Operator dashboard.** Live inventory, queue depth, audit status (oversell = 0), fairness statistics and the load-results view; every number labelled measured, simulated, modeled or estimated.
- **FR-34 Simulated payment provider.** A demo provider that sends signed webhooks with configurable delays and duplicates.
- **FR-35 Hosting.** Neon free Postgres, Vercel Hobby for the web app, the service on Codespaces or a free container host once one is verified.

## Nonfunctional requirements
- **Envelope:** 2 vCPU, 4 GB RAM, 10 GB disk, CPU only. The service's resident memory stays under 256 MiB during the load smoke test (measured and reported).
- **Correctness first:** units, holds, confirmations and idempotency records are constrained in the database (unique, check and foreign-key constraints), so a bug in application code cannot produce oversell or a double confirmation without a constraint error. When the database cannot be reached, state-changing endpoints return 503; nothing is answered from memory.
- **Performance targets** (measured and reported with repeats, not gated in Milestone 1): hold p95 at most 100 ms with 64 concurrent clients on the CI runner; goodput reported as the median of 5 runs with its range.
- **Determinism:** the clock and the random source are injected; harness plans are byte-identical for a seed; the domain logic is pure.
- **Observability:** JSON logs with a request id; logs never contain tokens, secrets, signatures or customer references.
- **Runtime budget:** the Milestone 1 acceptance suite finishes in under 5 minutes on the CI runner.
- **Supply chain:** pinned toolchain and lockfile; dependency audit in `./verify --full` once the service has runtime dependencies.

## Success criteria (Milestone 1 acceptance tests)
All tests live in the `acceptance` test target and are pending (compiled, not run) until the owner activates them.

| Criterion | FR | Test |
|---|---|---|
| Lottery positions match the seeded ranking, FIFO after the window | FR-4, FR-5 | `admission::lottery_positions_follow_seeded_ranking_then_fifo` |
| Lottery order ignores join order within the window | FR-4 | `admission::lottery_order_is_independent_of_join_order` |
| Seed committed before, revealed after; proof checks out | FR-2, FR-6 | `admission::seed_is_committed_then_revealed_with_proof` |
| Joining before opening is refused | FR-3 | `admission::join_before_opening_is_refused` |
| One entry per customer reference | FR-3 | `admission::second_join_for_same_customer_is_refused` |
| Frontier admits the next position when a slot ends | FR-7 | `admission::frontier_admits_next_position_when_a_slot_ends` |
| Idle admission lapses and frees its slot | FR-7, FR-8 | `admission::idle_admission_lapses_and_frees_the_slot` |
| Concurrent holds never exceed units | FR-9 | `holds::concurrent_holds_never_exceed_units` |
| Quantity bounded by the per-customer limit, one hold per entry | FR-9 | `holds::hold_quantity_is_bounded_and_single` |
| Expired hold returns units; late payment is not confirmed | FR-10, FR-15 | `holds::expired_hold_returns_units_and_late_payment_is_refunded` |
| Released hold returns units | FR-11 | `holds::released_hold_returns_units` |
| Same key returns the original response | FR-17 | `idempotency::retried_hold_returns_original_response` |
| Same key with a different body is refused | FR-17 | `idempotency::reused_key_with_different_body_is_refused` |
| Concurrent requests with one key execute once | FR-17 | `idempotency::concurrent_requests_with_one_key_execute_once` |
| State changes require a key | FR-17 | `idempotency::state_changes_require_a_key` |
| Duplicate and concurrent webhooks confirm once | FR-14, FR-15 | `payments::duplicate_webhooks_confirm_once` |
| Signature and freshness enforced | FR-13 | `payments::webhook_signature_and_freshness_are_enforced` |
| Amount mismatch does not confirm | FR-15 | `payments::amount_mismatch_does_not_confirm` |
| Failed payment returns units | FR-16 | `payments::failed_payment_returns_units` |
| Operator endpoints need the API key | FR-18 | `security::operator_endpoints_require_api_key` |
| Entry tokens are scoped and tamper-evident | FR-19 | `security::entry_token_is_scoped_and_tamper_evident` |
| Invalid input refused without internals | FR-20 | `security::invalid_input_is_refused_without_internals` |
| Join rate limit per client | FR-21 | `security::join_rate_limit_applies_per_client` |
| Startup refuses bad configuration | FR-22, FR-23 | `operations::startup_refuses_invalid_configuration` |
| Manual clock: forward only, absent in system mode | FR-23 | `operations::test_clock_is_forward_only_and_absent_in_system_mode` |
| Audit API agrees with the database audit | FR-26 | `operations::operator_audit_matches_database_audit` |
| Killed service recovers with no violation | FR-25 | `faults::killed_service_recovers_without_violations` |
| Seeded fault runs inject faults and report zero violations | FR-27, FR-30 | `faults::fault_runs_inject_faults_and_report_zero_violations` |
| Fault plan reproducible from the seed | FR-27 | `faults::fault_plan_is_reproducible_from_seed` |
| Load smoke test confirms every unit with no violation | FR-28 | `harness::load_smoke_confirms_every_unit` |
| Lottery removes the latency advantage in simulation | FR-29 | `harness::fairness_simulation_removes_latency_advantage` |

Milestone 1 is done when these tests are activated and green in CI against the Postgres service container, and `./verify --full` passes.

## Evaluation protocol

### Correctness under faults (measured)
- **Claim:** zero oversell, zero double confirmation, zero idempotency mismatch and zero lost confirmation (a success webhook delivered before the deadline that did not confirm) across seeded fault runs.
- **Runs:** 200 seeds for the README result (the acceptance test runs 5). Each run: 40-120 customers, 5-40 units, 1-3 process kills, every webhook delivered 1-4 times, 10% of deliveries delayed past the hold deadline, reordering of success and failure events.
- **Reporting:** violation counts per kind; injected fault counts, so a run without faults cannot pass silently; recovery time after kill as p50 and p95. Zero failures in N runs is not a proof: the report states the 95% upper bound on the per-run violation rate (about 3/N).

### Fairness (simulated)
- **Hypothesis:** under FIFO, the fastest latency group wins most units; with the lottery window, each group's share of won units matches its share of arrivals within the window.
- **Setup:** three latency groups of equal size, 2000 customers, 200 units, 30 seeds, all arrivals inside the window.
- **Metrics:** win share per group per policy, mean and 95% confidence interval over seeds; acceptance bounds: lottery shares within 0.05 of 1/3, FIFO fast-group share above 0.6.
- **Load (measured):** goodput and hold latency percentiles from the load smoke test, 5 repeats on the named CI runner, reported with range; labelled as one machine running service, harness and Postgres.

## Testing decisions
- **Seam (agreed 2026-12-08):** the HTTP API of the real service binary, started as a child process per test on a fresh PostgreSQL database. Tests import nothing from the service. They act as the payment provider by sending signed webhooks. A kill terminates the process; a restart starts a new one on the same database.
- **Clock (agreed):** manual test clock (FR-23); no sleeps in tests.
- **Audit (agreed):** tests read the database directly through two read-only views and also call the audit endpoint:
  - `audit_units(drop_id text, unit_id text, state text, hold_id text null)`
  - `audit_holds(drop_id text, hold_id text, entry_id text, state text, quantity int, confirmations int)`
- **Harness (agreed):** tests run `dropqueue-harness` with fixed seeds and check its JSON report, including that faults were actually injected.
- **Expected values come from independent sources:** lottery tickets and commitments were computed with Python's `hashlib` when the tests were written, never by the service's own code.
- **Pending marker:** each test carries `#[ignore = "pending: ..."]`. It compiles under `cargo test` and clippy, is reported as ignored, and runs with `cargo test --test acceptance -- --include-ignored` against a `DATABASE_URL`. Activation (removing the marker and adding the Postgres service container to CI) is a protected change made by the owner.
- **Implementers** add unit and property tests (state machine, lottery ranking, idempotency store) and integration tests in their own crates.
- **Prior art:** history-checking fault testing in the style of Jepsen, stored idempotency responses as in public payment APIs, commit-reveal for verifiable randomness.

## Open questions (recommendation first)
1. **Defaults** for window 120 s, hold TTL 180 s, admission TTL 120 s, 2 units per customer, admission batch equal to units. Recommended as written.
2. **One hold attempt per entry.** After a failed or expired hold the entry ends and the next position is admitted (recommended: simple, keeps the queue honest). Alternative: allow another hold while still admitted.
3. **Late payments** are recorded as refund due and never confirmed, even if units are free again (recommended: fail closed). Alternative: confirm when units are still available.
4. **Service hosting** for the live demo: Codespaces recording unless a free container host is verified.
5. **Entry token lifetime** of 24 hours (recommended) or per-drop.
