#!/usr/bin/env bash
set -euo pipefail
SEEDS="${SEEDS:-10}"
CUSTOMERS="${CUSTOMERS:-60}"
UNITS="${UNITS:-12}"
DATABASE_URL="${DATABASE_URL:-postgresql://postgres:postgres@localhost:5432/dropqueue}"
cd "$(dirname "$0")/.."
ROOT="$PWD"

cargo build --bins
SERVICE="$ROOT/target/debug/dropqueue"
HARNESS="$ROOT/target/debug/dropqueue-harness"
DATA="$ROOT/web/public/data"

export APP_ENV=development LOG_LEVEL=info RANDOM_SEED=1 DATABASE_URL BIND_ADDR=127.0.0.1:8080
export OPERATOR_API_KEY=demo-operator-key SESSION_SECRET=demo-session-secret
export PAYMENT_WEBHOOK_SECRET=demo-webhook-secret CLOCK_MODE=system JOIN_RATE_LIMIT_PER_MINUTE=100000

"$HARNESS" fairness --seeds 1-30 --customers 2000 --units 200 --report "$DATA/fairness.json"
"$HARNESS" faults --seeds "1-$SEEDS" --service-bin "$SERVICE" --database-url "$DATABASE_URL" --report "$DATA/faults.json"
"$HARNESS" load --customers 300 --units 30 --concurrency 32 --service-bin "$SERVICE" --database-url "$DATABASE_URL" --report "$DATA/load.json"

"$SERVICE" >/dev/null &
SERVICE_PID=$!
trap 'kill $SERVICE_PID ${SEEDING_PID:-} 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do curl -fs http://127.0.0.1:8080/healthz >/dev/null && break; sleep 0.5; done

"$HARNESS" demo --service-url http://127.0.0.1:8080 --seed 7 --customers "$CUSTOMERS" --units "$UNITS" &
SEEDING_PID=$!
cd web
[ -d node_modules ] || npm install
DROPQUEUE_URL=http://127.0.0.1:8080 npm run dev -- --open
