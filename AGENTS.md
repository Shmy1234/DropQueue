<!-- factory-template: v1 -->
# DropQueue

Fault-tolerant transactional reservation infrastructure. Status: planning. Context: `docs/context.md`. Spec: not written yet (next: `factory-interview`, then `to-spec`). Decisions: `docs/adr/`.

## Start of every session
1. Read `PROGRESS.md` and run `git log -10 --oneline`.
2. Run `./verify --fast`. If it is red before you change anything, stop and report.
3. Work only on the GitHub issue you were given (`gh issue view <N>`). One issue per session.

## Commands
- `./verify --fast`: format, lint, types, tests, docs check (run before every commit)
- `./verify --full`: everything in fast + guard against `main` + artifacts in `artifacts/verify/` (run before a PR)
- Environment: open in a Codespace or devcontainer (`.devcontainer/devcontainer.json` installs the toolchain). Variables: `.env.example`, explained in `docs/environment.md`.
- Language steps switch on when their manifest exists (pyproject.toml, package.json, Cargo.toml,
  go.mod, CMakeLists.txt). Until then only the docs check and the guard run.

## Layout
- `docs/adr/`: decisions. `scripts/`: guard and protected paths (protected).
- The code layout is decided by the approved spec and recorded here in the same PR.

## Boundaries
- Planning stage: no implementation code until the spec and its acceptance tests are approved.
- Architecture boundaries are added here together with the approved spec.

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
