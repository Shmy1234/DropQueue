import { and, eq, lt, sql } from "drizzle-orm";
import { createHmac } from "node:crypto";
import { db } from "../db";
import { usage } from "../db/schema";
export const day = () => new Date().toISOString().slice(0, 10);
export const cap = (id: string) =>
  id === "guest" ? Number(process.env.GUEST_DAILY_AI_LIMIT || 50) : 20;
export async function used(id: string) {
  return (
    (
      await db.query.usage.findFirst({
        where: and(eq(usage.key, "ai:" + id), eq(usage.period, day())),
      })
    )?.count ?? 0
  );
}
export async function take(key: string, period: string, max: number) {
  if (!(max > 0)) return false;
  return (
    (
      await db
        .insert(usage)
        .values({ key, period, count: 1 })
        .onConflictDoUpdate({
          target: [usage.key, usage.period],
          set: { count: sql`${usage.count}+1` },
          setWhere: lt(usage.count, max),
        })
        .returning()
    ).length === 1
  );
}
export async function permitted(req: Request, kind: string) {
  const ip = process.env.VERCEL
    ? req.headers.get("x-vercel-forwarded-for")?.split(",")[0]
    : "local";
  const hash = createHmac("sha256", process.env.BETTER_AUTH_SECRET!)
    .update(ip || "unknown")
    .digest("hex");
  return take(
    kind + ":" + hash,
    new Date().toISOString().slice(0, 13),
    kind === "ask" ? 60 : 30,
  );
}
export const siteKey = () =>
  (process.env.TURNSTILE_SECRET_KEY && process.env.TURNSTILE_SITE_KEY) || "";
export async function challenge(token: string) {
  if (!siteKey()) return true;
  if (!token) return false;
  const reply = await fetch(
    "https://challenges.cloudflare.com/turnstile/v0/siteverify",
    {
      method: "POST",
      body: new URLSearchParams({
        secret: process.env.TURNSTILE_SECRET_KEY!,
        response: token,
      }),
    },
  );
  return (await reply.json()).success === true;
}
export function sameOrigin(req: Request) {
  return (
    req.headers.get("origin") ===
    new URL(process.env.BETTER_AUTH_URL || "http://localhost:3000").origin
  );
}
