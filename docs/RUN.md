# Running DropQueue

Use a dedicated PostgreSQL 16+ database. The service runs migrations at startup.
From the extracted directory, set the process environment using the names in
`.env.example`. The binary does not read dotenv files. Use unique random values
for OPERATOR_API_KEY, SESSION_SECRET and PAYMENT_WEBHOOK_SECRET. Set DATABASE_URL,
STATIC_DIR=web/dist, CLOCK_MODE=system and APP_ENV=production. Keep the default
loopback bind address unless you have configured a secure reverse proxy.

Start `./dropqueue` on Linux or `.\dropqueue.exe` on Windows. Open
http://127.0.0.1:8080/healthz and then http://127.0.0.1:8080/. Enter the
operator key to connect. Create a drop via POST /v1/drops with Bearer authorization,
a unique Idempotency-Key and a JSON body such as
`{"name":"Sample","units":4,"unit_price_minor":1000,"currency":"USD","opens_at":"2026-01-01T00:00:00Z","lottery_window_seconds":0}`.
Open the customer link or visit /?drop=DROP_ID. The entry token lasts in the
current tab. Use a different browser session for another customer.

For disposable local demos only, start with APP_ENV=development on an isolated
database. This enables customer-authorized simulated success events. Production
requires an external signed payment webhook. No live payments are collected here.

Harness results start empty. To generate simulated fairness data run
`./dropqueue-harness fairness --seeds 1-30 --customers 2000 --units 200 --report web/dist/data/fairness.json`.
On Windows use `.\dropqueue-harness.exe`. Only publish reports intended for public access.
