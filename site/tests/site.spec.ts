import { test, expect, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import postgres from "postgres";
import { existsSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { createHmac } from "node:crypto";
if (existsSync(".env")) process.loadEnvFile();
const url = new URL(process.env.DATABASE_URL!);
if (
  !["localhost", "127.0.0.1"].includes(url.hostname) ||
  url.pathname !== "/dropqueue_dev"
)
  throw Error("Local tests only");
async function audit(page: Page) {
  const result = await new AxeBuilder({ page }).analyze();
  const issues = result.violations.filter((x) =>
    ["serious", "critical"].includes(x.impact || ""),
  );
  expect
    .soft(
      issues.map((x) => [
        page.url(),
        x.id,
        x.nodes[0]?.target,
        x.nodes[0]?.failureSummary,
      ]),
    )
    .toEqual([]);
  expect
    .soft(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
      page.url(),
    )
    .toBe(true);
}
const button = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });
async function guest(page: Page) {
  await page.goto("/");
  await button(page, "Try the demo").click();
  await expect(page.getByRole("heading", { name: "Dashboard" })).toBeVisible();
}
test("public pages, guest navigation, ledger proofs and accessibility", async ({
  page,
}) => {
  for (const path of [
    "/",
    "/sign-in",
    "/sign-up",
    "/ai",
    "/terms",
    "/privacy",
  ]) {
    await page.goto(path);
    await audit(page);
  }
  await page.goto("/");
  await button(page, "Next scenario").click();
  await expect(page.getByText("Caught in the middle")).toBeVisible();
  await button(page, "Open in demo").click();
  await expect(page).toHaveURL(/fairness-harness\/fair-200/);
  await expect(page.getByText("91.3%", { exact: true })).toBeVisible();
  for (const path of [
    "",
    "/library",
    "/drops",
    "/drops/studio",
    "/queue-replay",
    "/queue-replay/studio",
    "/fairness-harness",
    "/fairness-harness/fair-200",
    "/holds-ledger",
    "/holds-ledger/studio",
    "/ask",
    "/settings",
  ]) {
    await page.goto("/app" + path);
    await expect(page.locator("main h1")).toBeVisible();
    await audit(page);
    if (path === "/library") {
      await page.getByText("Getting started").click();
      await audit(page);
      await expect(button(page, "New folder")).toHaveCount(0);
    }
    if (path === "/drops/studio") {
      await page.locator("summary").click();
      await button(page, "Verify SHA-256").click();
      await expect(
        page.getByText("Commitment and ticket order verified."),
      ).toBeVisible();
    }
    if (path === "/queue-replay/studio") {
      await button(page, "Step").click();
      await expect(page.locator("tbody tr")).toHaveCount(2);
    }
  }
  await expect(page.getByText("Administration")).toHaveCount(0);
  await page.keyboard.press("Control+k");
  await expect(page.getByLabel("Search pages", { exact: true })).toBeVisible();
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+j");
  await expect(page.getByRole("dialog")).toBeVisible();
});
test("sign up, edit a private library and sign back in", async ({ page }) => {
  const email = crypto.randomUUID() + "@example.org";
  const password = crypto.randomUUID();
  await page.goto("/app");
  await expect(page).toHaveURL(/sign-in/);
  await page.goto("/sign-up");
  await page.getByLabel("Name", { exact: true }).fill("Test buyer");
  await page.getByLabel("Email").fill(email);
  await page.getByLabel("Password").fill(password);
  await button(page, "Create account").click();
  await expect(page.getByText("Saved runs")).toBeVisible();
  await page.goto("/app/library");
  await page.getByLabel("Folder name").fill("Reports");
  await button(page, "New folder").click();
  const reports = page.getByRole("link", { name: "Reports" });
  await reports.waitFor();
  await button(page, "List").click();
  await button(page, "Star Reports").click();
  await expect(button(page, "Star Reports")).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await button(page, "Star Reports").waitFor();
  await expect(button(page, "Star Reports")).toBeEnabled();
  const folder = await reports.getAttribute("href");
  await reports.locator("..").getByText("Select").click();
  await page.getByLabel("Name", { exact: true }).fill("My reports");
  const rename = button(page, "Rename");
  await rename.click();
  const renamed = page.getByRole("link", { name: "My reports" });
  await expect(renamed).toBeVisible();
  await expect(rename).toBeEnabled();
  const db = postgres(url.href);
  try {
    const rows = await db`
      select i.id, i.star from site_item i
      join site_user u on u.id = i.owner
      where u.email = ${email} and i.name = 'My reports'
    `;
    expect(rows).toHaveLength(1);
    expect(folder).toBe(`/app/library/${rows[0].id}`);
    expect(rows[0].star).toBe(true);
  } finally {
    await db.end();
  }
  await page.reload();
  await expect(renamed).toBeVisible();
  await expect(button(page, "Star My reports")).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await page.getByRole("complementary").getByText("Sign out").click();
  await page.getByLabel("Email").fill(email);
  await page.getByLabel("Password").fill(password);
  await button(page, "Sign in").click();
  await expect(page).toHaveURL(/\/app$/);
  await guest(page);
  await page.goto("/app/drops/studio");
  await button(page, "Duplicate to my workspace").click();
  await expect(
    page.getByRole("link", { name: "Studio edition" }),
  ).toBeVisible();
});
test("demo sign-out revokes private session, enforces role access and auth rate limits", async ({
  page,
}) => {
  const email = crypto.randomUUID() + "@example.org";
  const password = crypto.randomUUID();
  const db = postgres(url.href);
  const hour = new Date().toISOString().slice(0, 13);
  const limitKey =
    "signin:" +
    createHmac("sha256", process.env.BETTER_AUTH_SECRET!)
      .update("local")
      .digest("hex");
  try {
    await page.goto("/sign-up");
    await page.getByLabel("Name", { exact: true }).fill("Role buyer");
    await page.getByLabel("Email").fill(email);
    await page.getByLabel("Password").fill(password);
    await button(page, "Create account").click();
    await expect(page.getByText("Saved runs")).toBeVisible();
    await page.goto("/app/settings");
    await expect(page.getByText("Administration")).toHaveCount(0);
    const [u] = await db`select id from site_user where email=${email}`;
    await db`update site_workspace set admin=true where id=${u.id}`;
    await page.reload();
    await expect(
      page.getByRole("heading", { name: "Administration" }),
    ).toBeVisible();
    await expect(page.getByText("Guest requests today")).toBeVisible();
    await db`update site_workspace set admin=false where id=${u.id}`;
    await page.reload();
    await expect(page.getByText("Administration")).toHaveCount(0);
    await guest(page);
    await page.getByRole("complementary").getByText("Sign out").click();
    await expect(page).toHaveURL(/\/sign-in/);
    await page.goto("/app");
    await expect(page).toHaveURL(/\/sign-in/);
    await db`
      insert into site_usage (key, period, count)
      values (${limitKey}, ${hour}, 30)
      on conflict (key, period) do update set count = 30
    `;
    const limited = await page.request.post("/api/auth/sign-in/email", {
      data: { email, password },
    });
    expect(limited.status()).toBe(429);
    expect(await limited.text()).toContain("Too many attempts");
    const reset = await page.request.get("/api/reset");
    expect(reset.status()).toBe(403);
    const crossOrigin = await page.request.post("/api/ask", {
      headers: { origin: "https://evil.example" },
      data: { run: "studio", row: 3, question: "Why rejected?" },
    });
    expect(crossOrigin.status()).toBe(403);
  } finally {
    await db`delete from site_usage where key=${limitKey} and period=${hour}`;
    await db.end();
  }
});
test("shared daily cap and cited result", async ({ page }) => {
  const db = postgres(url.href);
  const today = new Date().toISOString().slice(0, 10);
  try {
    await db`delete from site_usage where key='ai:guest' and period=${today}`;
    await guest(page);
    await page.goto("/app/ask");
    for (let i = 0; i < 3; i++) {
      const reply = page.waitForResponse((r) => r.url().endsWith("/api/ask"));
      await button(page, "Ask about this run").click();
      expect((await reply).status()).toBe(i === 2 ? 429 : 200);
      await expect(page.getByRole("main").getByRole("status")).toContainText(
        i === 2 ? "Daily limit reached" : "Row 3",
      );
    }
    await page
      .getByRole("main")
      .getByText(/Source ·/)
      .click();
    await expect(page.locator("tr.chosen")).toContainText("insufficient units");
  } finally {
    await db`delete from site_usage where key='ai:guest' and period=${today}`;
    await db.end();
  }
});
test("theme and viewport captures", async ({ page }) => {
  await guest(page);
  for (const [width, height] of [
    [1440, 960],
    [390, 844],
  ])
    for (const theme of ["light", "dark"]) {
      await page.setViewportSize({ width, height });
      await page.emulateMedia({ colorScheme: theme as "light" | "dark" });
      for (const [name, path] of [
        ["home", "/"],
        ["ledger", "/app/holds-ledger/studio?row=3"],
        ["fairness", "/app/fairness-harness/fair-200"],
      ]) {
        await page.goto(path);
        await page.evaluate(() => document.fonts.ready);
        await audit(page);
        await page.screenshot({
          path: "docs/screenshots/" + name + "-" + theme + "-" + width + ".png",
          fullPage: true,
        });
      }
    }
});
test("mobile home performance and accessibility", async () => {
  execFileSync(process.execPath, ["scripts/audit.mjs"], { stdio: "inherit" });
});
