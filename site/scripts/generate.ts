import { spawn, execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdirSync, writeFileSync, readFileSync, existsSync } from "node:fs";
import { setTimeout as wait } from "node:timers/promises";
if (existsSync(".env")) process.loadEnvFile();
const bin = "../target/debug/dropqueue";
const dir = "data/runs/";
mkdirSync(dir, { recursive: true });
const save = (id: string, data: unknown) =>
  writeFileSync(dir + id + ".json", JSON.stringify(data, null, 2) + "\n");
async function generate() {
  const db = new URL(process.env.DATABASE_URL!);
  if (
    !["localhost", "127.0.0.1"].includes(db.hostname) ||
    db.pathname != "/dropqueue_dev"
  )
    throw Error("Use a local dropqueue_dev database");
  for (const units of [200, 500, 1000]) {
    const id = "fair-" + units;
    const path = dir + id + ".json";
    execFileSync(bin + "-harness", [
      "fairness",
      "--seeds",
      "1-30",
      "--customers",
      "2000",
      "--units",
      String(units),
      "--report",
      path,
    ]);
    const { parameters, population_share, win_share, seeds, label } =
      JSON.parse(readFileSync(path, "utf8"));
    save(id, {
      id,
      name: units + " units",
      parameters,
      population_share,
      win_share,
      seeds,
      label,
    });
  }
  const key = randomUUID();
  const addr = "127.0.0.1:3279";
  const service = spawn(bin, [], {
    env: {
      NODE_ENV: "test",
      DATABASE_URL: db.href,
      APP_ENV: "test",
      CLOCK_MODE: "manual",
      LOG_LEVEL: "error",
      RANDOM_SEED: "42",
      BIND_ADDR: addr,
      OPERATOR_API_KEY: key,
      SESSION_SECRET: randomUUID(),
      PAYMENT_WEBHOOK_SECRET: randomUUID(),
      JOIN_RATE_LIMIT_PER_MINUTE: "500",
      SystemRoot: process.env.SystemRoot,
    },
    stdio: "inherit",
  });
  async function call(path: string, body?: object, token: string = key) {
    const response = await fetch("http://" + addr + "/v1/" + path, {
      method: body ? "POST" : "GET",
      headers: {
        authorization: "Bearer " + token,
        "content-type": "application/json",
        "idempotency-key": randomUUID(),
      },
      body: JSON.stringify(body),
    });
    const data = await response.json();
    if (!response.ok && !(path === "holds" && response.status === 409))
      throw Error(path + JSON.stringify(data));
    return data;
  }
  try {
    for (let i = 0; i < 100; i++) {
      if (service.exitCode !== null) throw Error("Service stopped");
      if (await fetch("http://" + addr + "/v1/drops").catch(() => false)) break;
      await wait(100);
    }
    const at = (seconds: number) =>
      new Date(Date.UTC(2030, 0, 1, 0, 0, seconds)).toISOString();
    const tick = (seconds: number) => call("test/clock", { now: at(seconds) });
    const drops = [];
    for (const units of [3, 5]) {
      const name = units === 3 ? "Studio edition" : "Archive edition";
      const { drop_id } = await call("drops", {
        name,
        units,
        unit_price_minor: 2500,
        currency: "USD",
        opens_at: at(60),
        lottery_window_seconds: 60,
        hold_ttl_seconds: 60,
        admission_ttl_seconds: 60,
        max_units_per_customer: 2,
        admission_batch: 6,
      });
      drops.push({
        path: "drops/" + drop_id,
        name,
        units,
        tokens: new Map<string, string>(),
      });
    }
    await tick(61);
    for (const { path, tokens } of drops)
      for (let i = 1; i <= 8; i++) {
        const customer_ref = "buyer-" + i;
        const { entry_token } = await call(path + "/entries", { customer_ref });
        tokens.set(customer_ref, entry_token);
      }
    await tick(121);
    for (const { name, path, units, tokens } of drops) {
      const { entries, drop } = await call(path + "/board");
      const rows = [];
      for (const { position, customer_ref } of entries.sort(
        (a: { position: number }, b: { position: number }) =>
          a.position - b.position,
      )) {
        const quantity = position === 1 ? 2 : 1;
        const result = await call(
          "holds",
          { quantity },
          tokens.get(customer_ref),
        );
        rows.push({
          position,
          buyer: customer_ref,
          quantity,
          result: result.error?.code ?? result.status,
        });
      }
      const id = units === 3 ? "studio" : "archive";
      const proof = await call(path + "/proof");
      save(id, {
        id,
        name,
        units,
        rows,
        frontier: drop.admission_frontier,
        seed: proof.seed,
        commitment: drop.seed_commitment,
        label: "simulated",
      });
    }
  } finally {
    service.kill();
  }
}
generate().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
