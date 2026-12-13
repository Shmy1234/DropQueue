# DropQueue site

Use Node 24, Rust and local PostgreSQL. From the repository root run `createdb dropqueue_dev`, copy the example environment to `site/.env`, and set DATABASE_URL and BETTER_AUTH_SECRET. Set BETTER_AUTH_URL to the public origin if it differs from http://localhost:3000.

Run `npm --prefix site ci`, `npm --prefix site run seed` and `npm --prefix site run dev`. The seed command applies the SQL migration with Drizzle, upserts runs and refreshes the guest workspace. It leaves personal libraries alone.

## Evidence

To regenerate the JSON, build with `cargo build --locked --bins` then run `npm --prefix site run generate`. This starts the local Rust service on loopback port 3279 with a manual clock. It joins eight buyers and tries holds in lottery order against three and five units. No token is exported. The fairness harness simulates 2,000 buyers across seeds 1 through 30 with 200, 500 and 1,000 units. Run seed again after generation.

## Operations

The main branch workflow uses SITE_DATABASE_URL for Neon when configured. Use an isolated Neon database branch per preview. Set CRON_SECRET for the nightly reset. The guest session expires at midnight UTC and a reset never restores the shared AI allowance. Set the admin flag directly on a trusted site_workspace row to show usage and the last guest reset in Settings. Buyer sessions cannot grant that flag. No hosted route talks to the live reservation service.

OAuth and Turnstile need both keys for each integration. The copilot returns cited local explanations without OPENAI_API_KEY. Set OPENAI_MODEL to override the model. No mail is sent.

Run lint, typecheck, test, build and e2e with npm from this folder. Browser checks start the production build at http://localhost:3278, require local Chrome, and use an isolated guest limit of two. Use a disposable local dropqueue_dev for tests. They reset the guest request count and create test accounts.
