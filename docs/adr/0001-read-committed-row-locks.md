# 0001: READ COMMITTED with row locks and SKIP LOCKED

- Status: accepted
- Date: 2026-12-09

## Context
Many customers claim units at once. Oversell and double confirmation must be impossible even if application code is wrong.

## Decision
Transactions run at READ COMMITTED. A hold locks the entry row (`FOR UPDATE`), then claims units with `SELECT ... WHERE state = 'available' ORDER BY id LIMIT q FOR UPDATE SKIP LOCKED` and rolls back with `insufficient_units` if fewer than q rows return. Confirmation locks the hold row. Invariants live in constraints: a unit has one row and one `hold_id`; `confirmations` is keyed by hold; a confirmed unit must reference the confirmation of its own hold. Migrations are forward-only SQL files applied by `dropqueue_db::migrate` under an advisory lock.

## Alternatives rejected
- SERIALIZABLE everywhere: retries under contention hurt goodput and still need constraints.
- Application-level locking: not safe with several service processes or after a crash.

## Consequences
Deadlock and serialization errors are still possible on other paths and get a bounded retry (ticket for hardening). `SKIP LOCKED` makes concurrent holds fail fast with `insufficient_units` when units are momentarily locked by others, which is acceptable because holds are all or nothing.

## Enforcement
`crates/db/tests/schema.rs` violates each constraint directly in SQL against real PostgreSQL; acceptance tests audit the database views after concurrent runs.
