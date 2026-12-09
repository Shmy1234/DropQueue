# 0002: Commit-reveal lottery ranking by SHA-256 ticket

- Status: accepted
- Date: 2026-12-09

## Context
Entries that join inside the lottery window must be ranked by a rule customers can check, not by network latency or arrival time. The operator must not be able to choose the order after seeing the entries.

## Decision
The operator commits to a 32-byte seed at drop creation by publishing `SHA-256(seed)`. After the window closes the seed is revealed. Each lottery entry's ticket is `SHA-256(seed bytes || UTF-8 bytes of customer_ref)`; positions follow ascending tickets compared as bytes. The ranking lives in the pure `domain` crate and depends only on the seed and the set of references.

## Alternatives rejected
- Server-side random shuffle at close: not verifiable by customers.
- Ranking by arrival time inside the window: rewards low latency, which the lottery exists to remove.
- Verifiable random function or external beacon: more machinery than v0.1 needs.

## Consequences
The operator could still grind seeds before committing; the commitment only proves the seed was not changed after entries were known. Customers can recompute their own ticket from the proof. Sybil resistance is out of scope for v0.1.

## Enforcement
Unit tests in `crates/domain` check commitment and ticket values against SHA-256 vectors computed independently with Python `hashlib`, and a property test checks the ranking is invariant under input order.
