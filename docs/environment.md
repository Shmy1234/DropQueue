# DropQueue: environment

## Toolchains
Installed by `.devcontainer/devcontainer.json` and `.devcontainer/post-create.sh`: rust, postgres, node. Python 3.11 is always present because `./verify` and the guard need it.

## Start
1. Open the repository in a GitHub Codespace (Code, Codespaces, Create) or any devcontainer host. The free monthly Codespaces quota covers a 2-core machine.
2. The post-create step installs the toolchains, creates `.venv`, installs pinned dependencies once manifests exist, and copies `.env.example` to `.env`.
3. Run `./verify --fast`.

Local development on the laptop is optional; CI and the devcontainer are the reference environments.

## Acceptance tests
The Milestone 1 acceptance tests in `acceptance/` are pending (`#[ignore]` with a reason): `./verify` compiles them but does not run them. To run them against a PostgreSQL server whose role may create databases:
`DATABASE_URL=postgresql://postgres:postgres@localhost:5432/postgres cargo test --test acceptance -- --include-ignored`
Each test creates and drops its own database on that server and starts the service binary itself.

## Variables
Every deploy-varying setting comes from these variables. Real values go in the git-ignored `.env` or in Codespaces/GitHub secrets, never in the repository. The application validates them at startup into one typed configuration object.

| Name | Status | Example | Purpose |
|---|---|---|---|
| `APP_ENV` | required | `development` | Select the execution environment. |
| `LOG_LEVEL` | required | `info` | Control service and failure-harness diagnostics. |
| `RANDOM_SEED` | required | `1234` | Reproduce generated operations and injected failures. |
| `DATABASE_URL` | required | `postgresql://postgres:postgres@localhost:5432/dropqueue` | Connect to real PostgreSQL. |
| `BIND_ADDR` | required | `127.0.0.1:8080` | Listen address of the service; port `0` picks a free port (tests). |
| `OPERATOR_API_KEY` | required | `change-me-operator-key` | Bearer key for operator endpoints (drop creation, audit, test clock). |
| `SESSION_SECRET` | required | `change-me-session-secret` | Signs customer entry tokens. |
| `PAYMENT_WEBHOOK_SECRET` | required | `change-me-webhook-secret` | Verifies payment webhook signatures. |
| `CLOCK_MODE` | required | `system` | `system`, or `manual` for tests only (refused unless `APP_ENV=test`). |
| `JOIN_RATE_LIMIT_PER_MINUTE` | required | `30` | Joins allowed per client address per clock minute. |
| `STRIPE_SECRET_KEY` | optional | (unset) | Authenticate the optional Stripe test-mode integration. |
| `STRIPE_WEBHOOK_SECRET` | optional | (unset) | Verify optional Stripe test-mode callbacks. |
