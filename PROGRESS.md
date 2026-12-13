# DropQueue progress

## Current state, 13 December 2026

- Released v0.1.1. The engine is unchanged and `./verify --fast` passes.
- Branch `redesign/site` adds a Next.js site in `site/` with auth, a guest demo, a private library, a cited AI copilot and raindrop scenery. The feature pages are Drops, Queue replay, Fairness harness and Holds ledger. Every number comes from `site/data/runs/*.json`, which the Rust service and harness produce. See `site/README.md`.
- The site passes lint, types, unit tests, Playwright with axe on a production build, and Lighthouse 100/100 on mobile home. Screenshots are in `site/docs/screenshots/`.
- Buyers browse and save simulated runs only. Usage and reset history appear only for admin workspaces. No hosted route reaches the live reservation service.
- The local site database is a private cluster at `%LOCALAPPDATA%/dropqueue-pg-dev` on port 57371.
- 31 acceptance tests are still pending (`xfail(strict=True)`), at the owner's choice.
- Older session notes: `git log -p -- PROGRESS.md`.

## Next

- Owner review of the draft redesign PR, then Neon and OpenAI secrets at deploy time.
