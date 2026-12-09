<!-- factory-template: v1 -->
# DropQueue

Fault-tolerant transactional reservation infrastructure. Status: Milestone 1 not started (spec approved 2026-12-08, acceptance tests pending). Context: `docs/context.md`. Spec: `docs/spec.md`. Architecture: `docs/architecture.md`. Decisions: `docs/adr/`.

## Start of every session
1. Read `PROGRESS.md` and run `git log -10 --oneline`.
2. Run `./verify --fast`. If it is red before you change anything, stop and report.
3. Work only on the GitHub issue you were given (`gh issue view <N>`). One issue per session.

## Commands
- `./verify --fast`: format, lint, types, tests, docs check (run before every commit)
- `./verify --full`: everything in fast + guard against `main` + artifacts in `artifacts/verify/` (run before a PR)
- Environment: open in a Codespace or devcontainer (`.devcontainer/devcontainer.json` installs the toolchain). Variables: `.env.example`, explained in `docs/environment.md`.
- Acceptance (pending until the owner activates them; needs a PostgreSQL `DATABASE_URL`): `cargo test --test acceptance -- --include-ignored`
- Language steps switch on when their manifest exists (pyproject.toml, package.json, Cargo.toml,
  go.mod, CMakeLists.txt). Until then only the docs check and the guard run.

## Layout
- `docs/adr/`: decisions. `scripts/`: guard and protected paths (protected).
- `src/main.rs`: `dropqueue` service binary (composition root). `src/bin/dropqueue-harness.rs`: faults, load and fairness harness.
- `crates/{domain,app,db,http}`: library crates, created by the Milestone 1 tickets (see `docs/architecture.md`).
- `acceptance/`: owner's black-box acceptance tests (protected); they start the service binary and import no crate.

## Boundaries
- Dependency direction: `http -> app -> domain`, `db -> app -> domain`; only the binaries wire adapters. Never the reverse.
- `domain` is pure and synchronous: no I/O, no Tokio, no clock or random source of its own.
- Every state change is one PostgreSQL transaction; invariants live in database constraints, not only in code.
- Business time comes from the injected clock as a query parameter; SQL never decides with `now()`.

## Rules
- Follow `docs/engineering/index.md`: SOLID, one-way dependencies, size limits, language standards.
- No comments or docstrings in code. Names, types and small functions carry intent; rationale goes in `docs/` and ADRs.
- No AI attribution and no invisible Unicode in files, commits or PR text (`./verify` checks both).
- Configuration only through the environment variables in `.env.example`; never commit secrets or `.env`.
- Write the failing test first (`tdd` skill). Smallest diff that passes. Refactors are separate tickets.
- Never edit paths listed in `scripts/protected-paths.txt` (acceptance tests, CI, tool configs, lockfiles, this file). If one looks wrong, stop and say why.
- Touch only the files the issue allows. No new dependency without approval in the issue.
- Never claim a result you did not measure. Label results as simulated, estimated or measured.
- Inject time, randomness and I/O; no ambient `now()` or unseeded randomness in core logic.
- Ask before anything public, destructive or irreversible. Never merge, release or push to `main`.
- Before ending: rewrite `PROGRESS.md`, commit on the task branch, put the verify summary in the PR body.

## Lessons
<!-- One line per repeated mistake, added by retro, pruned at each milestone. -->
