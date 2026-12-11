# 0005: One row lock per drop serializes state changes

- Status: accepted
- Date: 2026-12-10

## Context
The architecture proposed `SELECT ... FOR UPDATE SKIP LOCKED` on unit rows. Every state change also touches the admission frontier, the queue positions and the due transitions of one drop, so correctness depends on a single ordering of those changes per drop.

## Decision
Each operation locks the drop row (`SELECT ... FOR UPDATE`), applies all transitions due at the injected clock (lottery finalization, hold expiry, admission lapse, the admissions they trigger), then does its own work and commits. Units are claimed in the same transaction. The idempotency row is claimed first, before the drop lock, so concurrent requests with one key wait on the unique index and then replay the committed response. Webhook events take a transaction-scoped advisory lock on the event id.

## Alternatives rejected
- `SKIP LOCKED` on units alone: cannot order frontier advances and positions, and a hold could be admitted against a stale frontier.
- SERIALIZABLE isolation: retry storms under contention for the same rows (see ADR 0001).

## Consequences
Operations on one drop are serial; different drops run in parallel. Throughput per drop is bounded by transaction latency, which the load report measures. Reads also settle due transitions, so a read can write.

## Enforcement
`tests/workflow.rs` (concurrent holds never oversell) and the acceptance suite once activated.
