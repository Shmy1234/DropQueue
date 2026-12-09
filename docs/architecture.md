# DropQueue architecture

Status: approved 2026-12-08 with `docs/spec.md`. Milestone 1 detail; the web app and SDK are sketched for Milestones 2 and 3.

## Components
```
               customers / SDK / web app (M2, M3)      payment provider (simulated)
                          |  HTTP + entry token                 |  signed webhook
                          v                                     v
  +--------------------------------------------------------------------------+
  | dropqueue (binary, composition root)                                     |
  |   http      Axum routes, auth, validation, idempotency envelope, errors  |
  |   app       use cases: create_drop, join, hold, release, confirm, audit  |
  |   domain    pure: lottery ranking, admission frontier, state machines    |
  |   db        PostgreSQL adapter (sqlx), migrations, audit views           |
  |   clock/rng system or manual clock, seeded StdRng                        |
  +--------------------------------------------------------------------------+
                          |  one transaction per state change
                          v
                    PostgreSQL 16
                          ^
  dropqueue-harness (binary): faults | load | fairness  -- spawns the service,
  drives HTTP, kills and restarts it, audits the database directly
```

## Code layout (proposed; created by the first implementation tickets)
| Path | Crate | Depends on |
|---|---|---|
| `crates/domain` | `dropqueue-domain`: value types, lottery, frontier, state machines | std, `sha2` |
| `crates/app` | `dropqueue-app`: use cases and ports (`Clock`, `Random`, `ReservationStore`) | domain |
| `crates/db` | `dropqueue-db`: `ReservationStore` on Postgres, migrations | app, domain |
| `crates/http` | `dropqueue-http`: Axum router, auth, idempotency, error mapping | app, domain |
| `src/main.rs` | `dropqueue` binary: config, wiring, startup | all crates |
| `src/bin/dropqueue-harness.rs` | harness binary (later its own crate if it grows) | domain, HTTP client, Postgres client |
| `acceptance/` | owner's acceptance tests (protected), black box | none of the crates |

Dependency direction is one way: `http -> app -> domain` and `db -> app -> domain`; only the binaries see adapters. The domain is synchronous, has no I/O, no clock and no randomness of its own.

## Data model
All times are `timestamptz` in UTC and come from the injected clock as query parameters; SQL never calls `now()` for business decisions. Ids are UUIDs generated from the seeded random source.

| Table | Key | Main columns | Constraints that carry invariants |
|---|---|---|---|
| `drops` | `id` | settings from FR-1, `seed`, `seed_commitment`, `admission_frontier`, `lottery_finalized` | checks on every range |
| `units` | `id` | `drop_id`, `state`, `hold_id` | `state in (available, held, confirmed)`; `hold_id is null` exactly when available; FK to `holds` |
| `entries` | `id` | `drop_id`, `customer_ref`, `arrival`, `join_seq`, `ticket`, `position`, `admitted_at`, `status` | unique `(drop_id, customer_ref)`; unique `(drop_id, position)` |
| `holds` | `id` | `drop_id`, `entry_id`, `quantity`, `amount_minor`, `currency`, `state`, `expires_at`, `payment` | unique `(entry_id)` (one attempt per entry) |
| `confirmations` | `hold_id` | `event_id`, `confirmed_at` | primary key on `hold_id`: a hold is confirmed at most once |
| `webhook_events` | `event_id` | `hold_id`, `type`, `outcome`, `response` | primary key: each event processed once |
| `idempotency` | `(scope, operation, key)` | `request_hash`, `status`, `body` | primary key; written in the same transaction as the change |
| `rate_limits` | `(scope, minute)` | `count` | primary key |

Audit views (`audit_units`, `audit_holds`) are read-only projections with the columns named in the spec. Oversell is impossible because a unit has one row and one `hold_id`; double confirmation is impossible because `confirmations` is keyed by hold and a confirmed unit must point at a confirmed hold.

## State machines
Unit:
```
available --hold--> held --confirm--> confirmed
    ^                 |
    +--expire/release/fail--+
```
Hold: `held -> confirmed | expired | released | failed`; only `held` has outgoing transitions; `confirmed` is final.
Entry: `waiting -> admitted -> holding -> purchased`, `admitted -> ended` (lapse), `holding -> ended` (expire, release, fail), `waiting -> sold_out`.

## Consistency and concurrency
- **Isolation:** READ COMMITTED with explicit row locks. A hold runs one transaction: lock the entry row (`FOR UPDATE`), check admission, then `SELECT id FROM units WHERE drop_id = $1 AND state = 'available' ORDER BY id LIMIT $q FOR UPDATE SKIP LOCKED`; if fewer than `q` rows return, roll back with `insufficient_units`.
- **Confirmation:** lock the hold row, check state and deadline against the clock, insert into `confirmations`, update units and entry, store the event outcome; one transaction.
- **Idempotency:** the request first inserts its idempotency row (`ON CONFLICT DO NOTHING`); a concurrent duplicate waits on the unique index and then reads the committed response. A crash before commit leaves nothing, so a retry executes afresh.
- **Due transitions (event-time semantics):** before any operation on a drop, the service applies all transitions due at the current clock in time order (window close and lottery finalization, expiries, lapses, the admissions they trigger), each stamped with its due time. A background sweeper does the same periodically; neither is needed for correctness.
- **Lottery finalization** runs once, when the clock first passes `window_closes_at`, guarded by `lottery_finalized`.

## Failure modes
| Failure | Behaviour |
|---|---|
| Process killed mid-request | Transaction rolls back; retry with the same key executes afresh or replays the stored response |
| Duplicate webhook | Deduplicated by `event_id`; a second event for a confirmed hold returns `already_confirmed` |
| Webhook after deadline | `late_payment`, refund due, no unit change |
| Reordered success and failure | Whichever commits first wins; the other sees a non-`held` hold |
| Database unreachable | 503 `unavailable` on every endpoint except `/healthz`, which reports unhealthy |
| Clock skew of a webhook sender | Signatures older or newer than 300 s are refused |
| Serialization or deadlock error | Bounded retry (3 attempts, jittered backoff from the seeded source) inside the use case |

## Limits and backpressure
Body 16 KiB; database pool size from configuration (default 10); join rate limit per client address per minute; at most 10 000 units and 10 000 admission batch per drop; every list endpoint bounded (proof lists at most the lottery entries of one drop).

## Configuration
| Variable | Purpose |
|---|---|
| `APP_ENV`, `LOG_LEVEL`, `RANDOM_SEED`, `DATABASE_URL` | existing |
| `BIND_ADDR` | listen address, `127.0.0.1:0` picks a free port |
| `OPERATOR_API_KEY` | operator bearer key |
| `SESSION_SECRET` | signs entry tokens |
| `PAYMENT_WEBHOOK_SECRET` | verifies webhook signatures |
| `CLOCK_MODE` | `system` or `manual` (test only) |
| `JOIN_RATE_LIMIT_PER_MINUTE` | joins per client address per minute |

## Dependencies (to approve)
- Acceptance tests (this PR, dev only): `tokio`, `reqwest` (no TLS), `serde_json`, `tokio-postgres`, `hmac`, `sha2`, `hex`.
- Service (Milestone 1 tickets): `axum`, `tokio`, `sqlx` (Postgres, migrations), `serde`, `serde_json`, `sha2`, `hmac`, `rand`, `uuid`, `thiserror`, `anyhow` (binaries only), `tracing` with JSON output, `time`.

## Decisions to record as ADRs with the first implementation tickets
1. READ COMMITTED with row locks and SKIP LOCKED instead of SERIALIZABLE.
2. Commit-reveal lottery ranking by SHA-256 ticket.
3. Event-time evaluation of due transitions instead of a timer-driven worker.
4. Manual clock as a test-only runtime mode.

## Milestones 2 and 3 sketch
`sdk/` (TypeScript, typed client generated from the version-1 contract), `web/` (Next.js: customer drop page and operator dashboard, both through the SDK). The web app never talks to Postgres directly. Hosting: Neon free Postgres, Vercel Hobby; the service runs on Codespaces or a verified free container host.
