const { chromium } = require("playwright");
const { createServer } = require("node:http");
const { readFileSync } = require("node:fs");
const assert = require("node:assert/strict");

const drop = {
  drop_id: "local", name: "Fixture drop", phase: "fifo", currency: "USD",
  units: 5, units_total: 5, units_available: 5, units_held: 0, units_confirmed: 0,
  entries: 0, admission_batch: 1, admission_frontier: 1, admission_ttl_seconds: 30,
  max_units_per_customer: 2, unit_price_minor: 500, seed_commitment: "abc", seed: null,
  opens_at: new Date().toISOString(), window_closes_at: new Date().toISOString()
};
let unavailable = true, admitted = false, expires = 0, settled = false;
const server = createServer((req, res) => {
  const path = new URL(req.url, "http://localhost").pathname;
  if (path === "/" || /^\/assets\/[\w.-]+\.(css|js)$/.test(path)) {
    res.setHeader("Content-Type", path === "/" ? "text/html" : path.endsWith(".js") ? "text/javascript" : "text/css");
    return res.end(readFileSync(__dirname + "/dist" + (path === "/" ? "/index.html" : path)));
  }
  function reply(body, status = 200) {
    res.writeHead(status, { "Content-Type": "application/json" });
    res.end(JSON.stringify(body));
  }
  switch (path) {
    case "/v1/simulator": return reply(false);
    case "/v1/drops/local": return unavailable ? reply({}, 503) : reply(drop);
    case "/v1/drops/local/entries": return reply({ entry_token: "fixture" });
    case "/v1/entries/me": return reply({ position: 2, status: expires ? "holding" : admitted ? "admitted" : "waiting", hold_id: expires ? "fixture" : null });
    case "/v1/holds":
      expires = Date.now() + 3000;
      return reply({});
    case "/v1/holds/fixture": return reply({ status: settled ? "expired" : "held", expires_at: new Date(expires).toISOString(), quantity: 1, amount_minor: 500, currency: "USD" });
    case "/v1/drops": return req.headers.authorization === "Bearer local" ? reply({ drops: [drop] }) : reply({}, 401);
    case "/v1/drops/local/board": return reply({ drop, entries: [] });
    case "/v1/drops/local/audit": return reply({ drop_id: "local", units_total: 5, available: 5, held: 0, confirmed: 0, late_payments: 0, violations: [] });
    default: return reply({}, 404);
  }
});

async function check() {
  const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH, args: ["--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"] });
  try {
    const origin = "http://127.0.0.1:" + server.address().port;
    const page = await browser.newPage();
    page.setDefaultTimeout(7000);
    await page.route("**/*", route => new URL(route.request().url()).origin === origin ? route.continue() : route.abort());
    await page.addInitScript({ path: require.resolve("axe-core/axe.min.js") });
    const issues = [];
    async function scan(state) {
      const violations = await page.evaluate(async () => (await axe.run()).violations.map(v => [v.id, v.nodes.map(n => n.target)]));
      console.log(state, JSON.stringify(violations));
      if (violations.length) issues.push({ state, violations });
    }
    const press = key => page.keyboard.press(key);
    async function tabTo(locator) {
      await locator.waitFor();
      for (let i = 0; i < 16; i++) {
        if (await locator.evaluate(el => el === document.activeElement)) return;
        await press("Tab");
      }
      assert.fail("Unreachable by keyboard " + locator);
    }
    const button = name => page.getByRole("button", { name, exact: true });
    await page.goto(origin + "/?drop=local");
    await tabTo(button("Retry"));
    await scan("refresh error");
    if (!/waiting room/i.test(await page.title())) issues.push("Customer page title");
    unavailable = false;
    await press("Enter");
    await tabTo(page.getByLabel("Customer reference"));
    await page.keyboard.type("example");
    await press("Enter");
    await page.getByText(/Position 2/).waitFor();
    await scan("queue");
    admitted = true;
    await tabTo(page.getByLabel("Quantity"));
    await press("Tab");
    await press("Enter");
    await tabTo(button("Release hold"));
    await scan("hold");
    await page.getByText("0 seconds left to pay", { exact: true }).waitFor();
    assert(await button("Release hold").isDisabled());
    if (!(await page.getByRole("status").filter({ hasText: "Payment window closed" }).count()) || await page.getByText(/about to expire/).count()) issues.push("Stale expiry warning");
    await scan("deadline");
    settled = true;
    await page.getByText("expired", { exact: true }).waitFor();
    await scan("expired");
    await tabTo(page.getByRole("link", { name: "Operator dashboard" }));
    await press("Enter");
    for (const key of ["wrong", "local"]) {
      await tabTo(page.getByLabel("Operator key"));
      await page.keyboard.type(key);
      await press("Enter");
      await page.getByRole("heading", { name: key === "wrong" ? /refused/ : drop.name }).waitFor();
      await scan(key === "wrong" ? "unauthorized" : "dashboard");
    }
    await tabTo(button("Disconnect"));
    await press("Space");
    await page.getByText(/Connect to view/).waitFor();
    await scan("disconnected");
    assert.deepEqual(issues, []);
  } finally {
    await browser.close();
  }
}
server.listen(0, "127.0.0.1", () => check().finally(() => server.close()));
