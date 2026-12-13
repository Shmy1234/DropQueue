import { afterAll, describe, it, expect, vi } from "vitest";
import { existsSync } from "node:fs";
import { eq } from "drizzle-orm";
import { catalog, explain, canMove, route } from "../src/server/runs/model";
import { commitmentOf } from "../src/components/library/proof";
import studio from "../data/runs/studio.json";
if (existsSync(".env")) process.loadEnvFile();
const activeUser = vi.hoisted(() => ({
  current: { id: "guest", name: "Guest", email: "" },
}));
vi.mock("next/headers", () => ({
  headers: vi.fn(async () => new Headers()),
  cookies: vi.fn(async () => ({ delete: vi.fn() })),
}));
vi.mock("next/navigation", () => ({
  redirect: vi.fn((url: string) => {
    throw Error("REDIRECT:" + url);
  }),
}));
vi.mock("next/cache", () => ({
  revalidatePath: vi.fn(),
}));
vi.mock("@/server/auth", () => ({
  auth: {
    api: {
      getSession: vi.fn(async () => null),
      signOut: vi.fn(async () => ({})),
    },
    handler: vi.fn(async () => Response.json({ ok: true })),
  },
  required: vi.fn(async () => activeUser.current),
}));
it("distinguishes inventory failure from waiting for admission", () => {
  expect(explain(studio, 7)).toContain("waiting");
  expect(explain(studio, 3)).toContain("too few units");
  expect(explain(studio, 1)).toContain("needs payment");
});
it("rejects direct and indirect folder cycles", () => {
  expect(canMove("a", "a", [])).toBe(false);
  expect(
    canMove("a", "b", [
      { id: "b", parent: "c" },
      { id: "c", parent: "a" },
    ]),
  ).toBe(false);
  expect(canMove("a", "b", [{ id: "b", parent: null }])).toBe(true);
});
for (const r of catalog) {
  if ("rows" in r) {
    it("recomputes ticket order and stock for " + r.id, async () => {
      expect(await commitmentOf(r.seed)).toBe(r.commitment);
      const tickets = await Promise.all(
        r.rows.map((x) =>
          commitmentOf(r.seed + Buffer.from(x.buyer).toString("hex")),
        ),
      );
      expect(tickets).toEqual([...tickets].sort());
      expect(
        r.rows.reduce((s, x) => s + (x.result === "held" ? x.quantity : 0), 0),
      ).toBe(r.units);
      expect(
        r.rows
          .filter((x) => x.result === "not_admitted")
          .every((x) => x.position > r.frontier),
      ).toBe(true);
    });
  } else
    it("keeps all winners in the report for " + r.id, () => {
      expect(route(r)).toContain("fairness-harness");
      for (const shares of Object.values(r.win_share))
        expect(Object.values(shares).reduce((s, x) => s + x, 0)).toBeCloseTo(1);
    });
}
describe("security boundaries", () => {
  afterAll(async () => {
    const { db } = await import("@/server/db");
    await db.$client.end();
  });
  it("blocks direct guest mutations", async () => {
    const { edit } = await import("@/app/app/(shell)/actions");
    activeUser.current = { id: "guest", name: "Guest", email: "" };
    const sample = {
      id: crypto.randomUUID(),
      name: "Unauthorized",
      run: null,
      parent: null,
      star: false,
      updated: "",
    };
    await expect(edit("create", sample)).rejects.toThrow("Read-only demo");
    await expect(edit("rename", sample)).rejects.toThrow("Read-only demo");
  });
  it("blocks cross-user item mutations and foreign parent folders", async () => {
    const { edit } = await import("@/app/app/(shell)/actions");
    const { db } = await import("@/server/db");
    const { items, spaces } = await import("@/server/db/schema");
    const userA = "test-a-" + crypto.randomUUID();
    const userB = "test-b-" + crypto.randomUUID();
    const folderId = crypto.randomUUID();
    await db.insert(spaces).values([
      { id: userA, revision: 0, admin: false },
      { id: userB, revision: 0, admin: false },
    ]);
    await db.insert(items).values({
      id: folderId,
      owner: userA,
      parent: null,
      run: null,
      name: "Private A",
      star: false,
      updated: new Date(),
    });
    try {
      activeUser.current = { id: userB, name: "Buyer B", email: "b@test.org" };
      await expect(
        edit("rename", {
          id: folderId,
          name: "Tampered",
          run: null,
          parent: null,
          star: false,
          updated: "",
        }),
      ).rejects.toThrow("Not found");
      await expect(
        edit("create", {
          id: crypto.randomUUID(),
          name: "Injected",
          run: null,
          parent: folderId,
          star: false,
          updated: "",
        }),
      ).rejects.toThrow("Invalid folder");
      const [row] = await db.select().from(items).where(eq(items.id, folderId));
      expect(row?.name).toBe("Private A");
    } finally {
      await db.delete(items).where(eq(items.owner, userA));
      await db.delete(items).where(eq(items.owner, userB));
      await db.delete(spaces).where(eq(spaces.id, userA));
      await db.delete(spaces).where(eq(spaces.id, userB));
    }
  });
  it("rejects sign-up when Turnstile token is missing or invalid", async () => {
    const { POST } = await import("@/app/api/auth/[...all]/route");
    const prevSite = process.env.TURNSTILE_SITE_KEY;
    const prevSecret = process.env.TURNSTILE_SECRET_KEY;
    const prevFetch = globalThis.fetch;
    process.env.TURNSTILE_SITE_KEY = "site-test-key";
    process.env.TURNSTILE_SECRET_KEY = "secret-test-key";
    globalThis.fetch = vi.fn(
      async () =>
        new Response(JSON.stringify({ success: false }), {
          headers: { "content-type": "application/json" },
        }),
    ) as typeof fetch;
    try {
      const missing = await POST(
        new Request("http://localhost:3278/api/auth/sign-up/email", {
          method: "POST",
          body: JSON.stringify({}),
        }),
      );
      expect(missing.status).toBe(403);
      const invalid = await POST(
        new Request("http://localhost:3278/api/auth/sign-up/email", {
          method: "POST",
          headers: { "x-turnstile": "bad-token" },
          body: JSON.stringify({}),
        }),
      );
      expect(invalid.status).toBe(403);
    } finally {
      globalThis.fetch = prevFetch;
      if (prevSite === undefined) delete process.env.TURNSTILE_SITE_KEY;
      else process.env.TURNSTILE_SITE_KEY = prevSite;
      if (prevSecret === undefined) delete process.env.TURNSTILE_SECRET_KEY;
      else process.env.TURNSTILE_SECRET_KEY = prevSecret;
    }
  });
  it("rejects unauthenticated guest reset calls", async () => {
    const { GET } = await import("@/app/api/reset/route");
    const reply = await GET(new Request("http://localhost:3278/api/reset"));
    expect(reply.status).toBe(403);
  });
});
