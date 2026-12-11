# 0004: Manual clock as a test-only runtime mode

- Status: accepted
- Date: 2026-12-09

## Context
Holds expire after minutes and windows close after minutes. Tests and the fault harness must exercise those deadlines without sleeping, against the real service process.

## Decision
The service reads time only through the `Clock` port. `CLOCK_MODE=system` uses the system clock. `CLOCK_MODE=manual` uses a clock that starts at 2030-01-01T00:00:00Z and moves only forward through the operator-authenticated `POST /v1/test/clock`. Startup refuses manual mode unless `APP_ENV=test`, naming `CLOCK_MODE` in the error. In system mode the endpoint is not registered and returns the standard 404.

## Alternatives rejected
- Sleeping in tests: slow and flaky.
- A compile-time feature flag: tests would run a different binary from the one that ships.
- A clock header on every request: lets any client rewrite time.

## Consequences
A misconfigured production deployment cannot enable the endpoint without also setting `APP_ENV=test`. The manual clock never moves backwards, so recorded event times stay monotonic.

## Enforcement
Unit tests for the clock and for configuration, HTTP tests for the endpoint in both modes, and the acceptance test `operations::test_clock_is_forward_only_and_absent_in_system_mode`.
