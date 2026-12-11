# 0003: Event-time evaluation of due transitions

- Status: accepted
- Date: 2026-12-09

## Context
Windows close, holds expire and idle admissions lapse at known instants. A service that acts on timers produces different outcomes depending on when the timer fired or whether the process was running.

## Decision
Every time-based transition takes effect at the instant it becomes due on the injected clock, whenever the service notices it. Before any operation on a drop, the service applies all transitions due at the current clock in order of (instant, kind, key), where kind order is window close, hold expiry, lapse, so a payment arriving at the deadline sees an expired hold. The ordering and the transition rules are pure functions in the `domain` crate. A background sweeper may apply the same transitions earlier but is never needed for correctness.

## Alternatives rejected
- Timer-driven worker as the only mechanism: results depend on scheduling and restarts.
- Checking deadlines inside each endpoint ad hoc: easy to miss a path and no single ordering rule.

## Consequences
Reads and writes on a drop may do extra work to catch up; results are identical whether or not the service restarted in between. A payment at exactly `expires_at` is late.

## Enforcement
Property tests on `due_in_order` (independent of input order and batching) and on the payment decision at the deadline; acceptance tests on the manual clock once activated.
