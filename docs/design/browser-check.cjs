const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const { copyFile, mkdir } = require("node:fs/promises");
const path = require("node:path");

const sharedModules = process.env.DROPQUEUE_BROWSER_MODULES || path.resolve(__dirname, "../../../Forkcache/node_modules");
const { chromium } = require(path.join(sharedModules, "playwright"));
const axe = require.resolve(path.join(sharedModules, "axe-core/axe.min.js"));
const base = process.env.DROPQUEUE_WEB_URL || "http://127.0.0.1:5188";
const output = path.resolve(__dirname, "../../artifacts/design");
const docsImages = path.resolve(__dirname, "../images");
const updateReadmeShots = process.argv.includes("--update-readme-shots");
const seed = Buffer.from(Array.from({ length: 32 }, (_, index) => index));
const hash = (value) => createHash("sha256").update(value).digest("hex");
const commitment = hash(seed);
const entries = [
  { customer_ref: "qa-entry-a", arrival: "lottery", position: 1, status: "holding", hold_state: "held", quantity: 1 },
  { customer_ref: "qa-entry-b", arrival: "fifo", position: 2, status: "waiting", hold_state: null, quantity: null },
];
const drops = [
  { drop_id: "qa-drop", name: "Operator test fixture" },
  { drop_id: "qa-sealed", name: "Sealed test fixture" },
];

function boardFixture(id, revealed) {
  return {
    drop: {
      ...drops.find((drop) => drop.drop_id === id),
      units: entries.length,
      units_total: entries.length,
      units_available: revealed ? 1 : entries.length,
      units_held: revealed ? 1 : 0,
      units_confirmed: 0,
      entries: revealed ? entries.length : 0,
      unit_price_minor: 4900,
      currency: "USD",
      opens_at: "2030-01-01T15:00:00Z",
      window_closes_at: "2030-01-01T15:02:00Z",
      hold_ttl_seconds: 180,
      seed_commitment: commitment,
      seed: revealed ? seed.toString("hex") : null,
      phase: revealed ? "fifo" : "scheduled",
      admission_frontier: 1,
    },
    entries: revealed ? entries.map((entry) => ({
      ...entry,
      expires_at: entry.hold_state ? new Date(Date.now() + 120_000).toISOString() : null,
    })) : [],
  };
}

async function auditPage(page, state, width, theme) {
  await page.addScriptTag({ path: axe });
  const violations = await page.evaluate(async () => {
    const result = await window.axe.run();
    return result.violations.map(({ id, nodes }) => ({ id, elements: nodes.map(({ target }) => target) }));
  });
  assert.deepEqual(violations, [], `${state}, ${width}px, ${theme}: ${JSON.stringify(violations)}`);
  const scrollWidth = await page.evaluate(() => document.documentElement.scrollWidth);
  assert.equal(scrollWidth, width, `${state} has page overflow at ${width}px`);
  console.log(`${state} | ${width}px ${theme} | axe clean, no page overflow`);
}

async function focused(locator) {
  assert.equal(await locator.evaluate((node) => node === document.activeElement), true);
}

async function results(page, width, theme) {
  await page.goto(`${base}/?tab=results`);
  const meters = page.getByRole("meter");
  await meters.first().waitFor();
  assert.equal(await meters.count(), 6);
  await auditPage(page, "Harness results", width, theme);
  const shot = path.join(output, `results-${width}.png`);
  await page.screenshot({ path: shot, fullPage: true });
  if (updateReadmeShots) {
    await copyFile(shot, path.join(docsImages, width === 1440 ? "results-light.png" : "results-mobile.png"));
  }

  let fail = true;
  await page.route("**/data/fairness.json", (route) => fail ? route.fulfill({ status: 503 }) : route.continue());
  const reload = page.getByRole("button", { name: "Reload reports" });
  await reload.press("Enter");
  await page.getByRole("alert").filter({ hasText: "Could not load fairness" }).waitFor();
  assert.equal(await meters.count(), 6);
  await focused(reload);
  fail = false;
  await reload.press("Enter");
  await page.getByRole("alert").waitFor({ state: "hidden" });
  await focused(reload);
}

async function demo(page, width, theme) {
  await page.goto(`${base}/?demo=1&tab=live`);
  await page.getByText("simulated demo data").waitFor();
  await page.locator(".ledger-table tbody tr").first().waitFor();
  await auditPage(page, "Simulated demo drop", width, theme);
  const shot = path.join(output, `live-demo-${width}.png`);
  await page.screenshot({ path: shot });
  const open = page.getByRole("button", { name: "Open lottery proof" });
  await open.press("Enter");
  const sheet = page.getByRole("dialog");
  await sheet.getByText("SHA-256(seed) equals", { exact: false }).waitFor();
  await page.waitForTimeout(300);
  await auditPage(page, "Simulated demo proof sheet", width, theme);
  const proofShot = path.join(output, `proof-sheet-${width}.png`);
  await page.screenshot({ path: proofShot });
  await page.keyboard.press("Escape");
  await sheet.waitFor({ state: "hidden" });
  await focused(open);
  if (updateReadmeShots) {
    await copyFile(shot, path.join(docsImages, width === 1440 ? "results-dark.png" : "live-mobile.png"));
    await copyFile(proofShot, path.join(docsImages, width === 1440 ? "proof-sheet.png" : "proof-sheet-mobile.png"));
  }
}

async function openProof(page) {
  if (await page.getByRole("dialog").isVisible()) return;
  await page.getByRole("button", { name: "Open lottery proof" }).press("Enter");
  await page.getByRole("dialog").waitFor();
}

async function closeProof(page) {
  if (!(await page.getByRole("dialog").isVisible())) return;
  await page.getByRole("button", { name: "Close proof" }).press("Enter");
  await page.getByRole("dialog").waitFor({ state: "hidden" });
}

async function live(page, width, theme) {
  let listMode = "normal";
  let proofMismatch = false;
  let boardFail = false;
  let auditFail = false;
  let retryDrops;
  await page.route("**/api/v1/drops**", async (route) => {
    const [, id] = new URL(route.request().url()).pathname.split("/drops");
    const [dropId, endpoint] = id.slice(1).split("/");
    if (!dropId) {
      if (listMode === "unreachable") return route.abort("failed");
      if (listMode === "unauthorized") return route.fulfill({ status: 401, json: { error: { code: "unauthorized" } } });
      if (listMode === "retrying") {
        await new Promise((resolve) => { retryDrops = resolve; });
        return route.fulfill({ json: { drops } });
      }
      if (listMode === "loading") {
        await new Promise((resolve) => setTimeout(resolve, 300));
        return route.fulfill({ json: { drops: [] } });
      }
      return route.fulfill({ json: { drops: listMode === "empty" ? [] : drops } });
    }
    const revealed = dropId === drops[0].drop_id;
    const board = boardFixture(dropId, revealed);
    if (endpoint === "board") {
      if (boardFail) return route.fulfill({ status: 503, json: { error: { code: "unavailable" } } });
      if (proofMismatch) board.drop.seed_commitment = "0".repeat(64);
      return route.fulfill({ json: board });
    }
    if (endpoint === "audit") {
      if (auditFail) return route.fulfill({ status: 503, json: { error: { code: "unavailable" } } });
      return route.fulfill({ json: {
        drop_id: dropId, units_total: board.drop.units_total, available: board.drop.units_available,
        held: board.drop.units_held, confirmed: 0, late_payments: 0, violations: [],
      } });
    }
    assert.equal(endpoint, "proof");
    return route.fulfill({ json: {
      seed: seed.toString("hex"), seed_commitment: commitment,
      lottery: [{ entry_id: entries[0].customer_ref, position: 1, ticket: hash(Buffer.concat([seed, Buffer.from(entries[0].customer_ref)])) }],
    } });
  });

  await page.goto(base);
  await page.getByRole("heading", { name: drops[0].name }).waitFor();
  await page.locator(".inventory-source time").waitFor();
  await page.locator(".audit-line time").waitFor();
  await page.keyboard.press("Tab");
  await focused(page.getByRole("link", { name: "Skip to content" }));
  await page.keyboard.press("Enter");
  await focused(page.getByRole("main"));

  const liveTab = page.getByRole("tab", { name: "Live drop" });
  const resultsTab = page.getByRole("tab", { name: "Harness results" });
  await liveTab.press("End");
  await focused(resultsTab);
  await resultsTab.press("ArrowLeft");
  await focused(liveTab);
  assert.equal(await liveTab.getAttribute("aria-selected"), "true");

  await page.getByRole("button", { name: "sold out 0" }).press("Enter");
  await page.getByRole("button", { name: "Show all 2 entries" }).press("Enter");
  await focused(page.getByRole("button", { name: "all 2", exact: true }));
  const queue = page.getByRole("region", { name: "Queue entries, scrollable" });
  await queue.focus();

  await openProof(page);
  await page.getByText("SHA-256(seed) equals", { exact: false }).waitFor();
  await page.locator("summary").filter({ hasText: "Proof: 1 lottery positions" }).press("Enter");
  await page.locator("summary").filter({ hasText: "How lottery ranking works" }).press("Enter");
  const example = page.locator(".ticket-explainer");
  const exampleTickets = example.getByRole("list", { name: "Example tickets" });
  const expectedTicket = (entry) => hash(Buffer.concat([Buffer.alloc(32), Buffer.from(entry)])).slice(0, 4);
  const expectedRows = (order) => order.map((entry) => new RegExp(`Entry ${entry}.*${expectedTicket(entry)}`));
  const readOrder = async (order) => {
    const rows = await exampleTickets.getByRole("listitem").allTextContents();
    assert.equal(rows.length, order.length);
    expectedRows(order).forEach((row, index) => assert.match(rows[index], row));
  };
  await readOrder(["A", "B", "C"]);
  const step = example.getByRole("button", { name: "Step", exact: true });
  const reset = example.getByRole("button", { name: "Reset", exact: true });
  await step.press("Enter");
  await example.getByRole("status").getByText("Ticket order: C, B, A").waitFor();
  await readOrder(["C", "B", "A"]);
  await reset.press("Enter");
  await readOrder(["A", "B", "C"]);
  const play = example.getByRole("button", { name: "Play", exact: true });
  await play.click();
  await example.getByRole("button", { name: "Pause", exact: true }).press("Enter");
  await example.getByRole("status").getByText(/Paused/).waitFor();
  await focused(play);
  await play.press("Enter");
  await example.getByRole("status").getByText("Ticket order: C, B, A").waitFor();
  await page.getByRole("cell", { name: hash(Buffer.concat([seed, Buffer.from(entries[0].customer_ref)])) }).waitFor();
  await auditPage(page, "Live proof and populated queue", width, theme);
  await page.screenshot({ path: path.join(output, `live-fixture-${width}.png`) });
  await closeProof(page);

  boardFail = true;
  auditFail = true;
  await page.getByText("Connection lost, retrying").waitFor();
  await page.getByText("Stale, retrying").waitFor();
  await page.getByText("Audit refresh failed. Last available audit shown.", { exact: false }).waitFor();
  await auditPage(page, "Stale board and audit notice", width, theme);
  boardFail = false;

  await page.emulateMedia({ reducedMotion: "reduce" });
  await openProof(page);
  await page.locator("summary").filter({ hasText: "How lottery ranking works" }).press("Enter");
  await reset.press("Enter");
  assert.equal(await play.isDisabled(), true);
  await step.press("Enter");
  await readOrder(["C", "B", "A"]);
  assert.equal(await exampleTickets.evaluate((list) => list.getAnimations({ subtree: true }).length), 0);
  await closeProof(page);
  const picker = page.getByRole("combobox", { name: "Drop" });
  await picker.selectOption(drops[1].drop_id);
  await openProof(page);
  await page.getByText("Seed sealed until the window closes").waitFor();
  await closeProof(page);
  assert.equal(await page.getByRole("heading", { name: drops[0].name }).count(), 0);
  await page.getByText("Audit unavailable.", { exact: false }).waitFor();
  assert.equal(await page.getByText("Oversell = 0 units. Audit clean").count(), 0);
  await page.getByText("Nobody has joined", { exact: false }).waitFor();
  await auditPage(page, "Sealed seed and empty queue", width, theme);
  auditFail = false;
  proofMismatch = true;
  await picker.selectOption(drops[0].drop_id);
  await openProof(page);
  await page.getByText("Commitment mismatch.", { exact: false }).waitFor();
  await closeProof(page);
  listMode = "loading";
  await page.reload({ waitUntil: "domcontentloaded" });
  await page.getByText("Loading drops...").waitFor();
  await page.getByRole("heading", { name: "No drops yet" }).waitFor();
  await auditPage(page, "Empty drop list", width, theme);
  listMode = "unreachable";
  await page.reload();
  await page.getByText("simulated demo data").waitFor();
  await auditPage(page, "Unreachable service falls back to demo", width, theme);
  listMode = "unauthorized";
  await page.reload();
  await page.getByRole("heading", { name: "The operator key was refused" }).waitFor();
  await auditPage(page, "Refused operator key", width, theme);
  listMode = "retrying";
  const tryAgain = page.getByRole("button", { name: "Try again" });
  await tryAgain.press("Enter");
  const retrying = page.getByRole("button", { name: "Retrying..." });
  await retrying.waitFor();
  await focused(retrying);
  listMode = "normal";
  retryDrops();
  await page.getByRole("heading", { name: drops[0].name }).waitFor();
  await focused(page.getByRole("combobox", { name: "Drop" }));
}

async function main() {
  await mkdir(output, { recursive: true });
  const browser = await chromium.launch({ channel: "chrome" });
  try {
    for (const width of [1440, 390]) {
      const theme = "fixed palette";
      const page = await browser.newPage({ viewport: { width, height: width === 390 ? 844 : 900 } });
      page.setDefaultTimeout(6000);
      try {
        await results(page, width, theme);
        await demo(page, width, theme);
        await live(page, width, theme);
      } finally {
        await page.close();
      }
    }
  } finally {
    await browser.close();
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
