import { betterAuth } from "better-auth";
import { drizzleAdapter } from "better-auth/adapters/drizzle";
import { headers, cookies } from "next/headers";
import { redirect } from "next/navigation";
import { createHmac } from "node:crypto";
import { db } from "../db";
import * as schema from "../db/schema";
const env = process.env;
const provider = (clientId?: string, clientSecret?: string) =>
  clientId && clientSecret ? { clientId, clientSecret } : undefined;
const github = provider(env.GITHUB_CLIENT_ID, env.GITHUB_CLIENT_SECRET);
const google = provider(env.GOOGLE_CLIENT_ID, env.GOOGLE_CLIENT_SECRET);
export const providers = [
  ...(github ? ["github"] : []),
  ...(google ? ["google"] : []),
];
export const auth = betterAuth({
  database: drizzleAdapter(db, { provider: "pg", schema }),
  baseURL: env.BETTER_AUTH_URL || "http://localhost:3000",
  emailAndPassword: { enabled: true },
  socialProviders: {
    ...(github ? { github } : {}),
    ...(google ? { google } : {}),
  },
  rateLimit: { enabled: false },
});
export const stamp = () =>
  createHmac("sha256", env.BETTER_AUTH_SECRET!)
    .update("guest:" + new Date().toISOString().slice(0, 10))
    .digest("hex");
export async function viewer() {
  if ((await cookies()).get("dq-demo")?.value === stamp())
    return { id: "guest", name: "Guest", email: "" };
  return (await auth.api.getSession({ headers: await headers() }))?.user;
}
export async function required() {
  const u = await viewer();
  if (!u) redirect("/sign-in");
  return u;
}
