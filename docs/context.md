# DropQueue: context
## Delivery contract
- Responsive web. Open directly in the working tool. No marketing homepage.
- Release scenario: Prove concurrent holds, retries, expiry and fairness against isolated PostgreSQL.
- Use this repository's own ignored .env. Keep the CPU fixture runnable without paid services.
- Verify failure handling, clean install, packaging and online CPU execution. Record commands and gaps in PROGRESS.md.
## Purpose
High-demand reservations can oversell inventory, duplicate confirmations and admit customers unfairly during failures. DropQueue provides transactional reservation infrastructure for event organizers, merchants and developers.
## Required release
- A Rust transactional reservation service backed by real PostgreSQL online.
- Idempotent operations and auditable fairness behavior.
- A deterministic seeded failure harness.
- Small load tests using real processes.
## Optional extensions
- Optional: larger virtual customer workloads.
- Optional: a lightweight event broker when justified; Kafka is not mandatory.
- Optional: Stripe test-mode payments, callback reconciliation and webhooks.
- Optional: a reference ticketing application, TypeScript SDK and administrative dashboard.
## Out of scope
- Replacing required PostgreSQL validation with an in-memory mock.
- Counting virtual customers as real users or independent machines.
- Mandatory Kafka, large clusters or paid infrastructure.
- Treating payment mocks or test-mode payments as live payment validation.
## Stack
- Rust for reservation state transitions, idempotency and fairness.
- PostgreSQL and SQL for transactional inventory and uniqueness constraints.
- Candidate: Tokio/Axum for asynchronous HTTP service execution.
- Optional technologies: TypeScript/JavaScript for the SDK and reference application.
- Optional technologies: Stripe test mode for payment reconciliation; a lightweight broker for event delivery if needed.
## Engineering constraints
- Provide a permitted online CPU route for development, installation, testing, benchmarking, packaging and demonstration.
- Start with the unverified planning envelope of 2 vCPUs, 4 GB RAM and 10 GB storage.
- Use GitHub Actions for builds, tests, benchmark smoke tests and release packaging.
- Use virtual clocks, seeded faults and small real multi-process tests.
- Preserve transactional inventory invariants and fail closed when consistency cannot be maintained.
- Exclude private customer data from fairness audits; use synthetic fixtures.
- Require no mandatory incremental spend; verify the real PostgreSQL route.
## Evidence rules
- Separate generated histories, virtual clients, actual HTTP load and independent processes.
- Measure confirmed goodput, fairness, invariant violations and recovery.
- Label payment replay, test-mode callbacks and real integration tests separately.
- Report repeated measurements and variation; test success is not a correctness proof.
- Local PostgreSQL 18.7 workflows verify concurrent capacity, same-key retries, exact expiry and independently ranked admissions. See [release evidence](release-evidence.md) for CPU reproduction and upstream review.
- Measured load exits unsuccessfully on incomplete confirmations, client errors or invariant violations. Fairness population shares remain simulated. See [standalone instructions](RUN.md) for the operator workspace, customer waiting room and development-only signed payment simulator. The extracted release is exercised by `scripts/check_bundle.py` with an isolated DATABASE_URL. Earlier responsive checks covered the operator report view only. Hosted CI and a full accessibility audit remain open.
## Key risks
- A free permitted online PostgreSQL route is not yet verified.
- Retries, expiration and reordered callbacks can violate reservation invariants.
## Open questions for the owner
- Which online runner, PostgreSQL route and fallback can support the complete release?
- Which admission fairness policy should the first release enforce?
- Should test-mode payments be included after the reservation core?
