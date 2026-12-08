# DropQueue

Fault-tolerant transactional reservation infrastructure: a fair admission queue and reservation engine that does not oversell, even through retries, crashes and partitions.

## Problem

High-demand events and product releases trigger many simultaneous reservation attempts. The results are overselling, duplicate payment requests, unfair admission and inconsistent state after failures.

## Target Audience

Event organizers, ticketing platforms, e-commerce merchants, student organizations and hackathons, and developers building reservation systems.

## Proposed Solution

A virtual waiting room with a durable, auditable admission queue in front of a transactional reservation engine. Expiring holds, idempotent checkout and payment-callback reconciliation keep the system correct, and it fails closed when consistency cannot be guaranteed.

## Core Technical Contribution

A durable reservation state machine with idempotency keys, fencing tokens, transactional inventory updates and outbox event delivery. A deterministic, seeded failure harness checks invariants across generated histories that include duplicate and reordered events.

## Planned Technology

- **Required core:** Rust (Tokio, Axum), PostgreSQL on permitted online infrastructure, a JavaScript/TypeScript SDK and reference app, GitHub Actions.
- **Optional extensions:** a lightweight event broker if warranted; Kafka is not mandatory.

Simulated histories, real-process load tests and payment test-mode behavior are reported separately.

## Research Direction

Invariant-preserving fair admission for high-contention reservation workloads. Planned baselines are direct PostgreSQL transactions, row locking with an ordinary queue, a Redis-backed admission queue and conventional reservation architectures.

## Development Status

**Planning.** No implementation exists yet.

## Roadmap

1. Reservation state machine and PostgreSQL schema with invariant tests.
2. Idempotent checkout, expiring holds and the outbox.
3. Deterministic fault-injection harness.
4. Fair admission queue.
5. SDK and reference ticketing app.
6. Load tests, evaluation and report.

## Portfolio

[sahilregonda.com/dropqueue](https://sahilregonda.com/dropqueue) (planned; this page does not exist yet).
