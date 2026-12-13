import { NextResponse } from "next/server";
import { stamp } from "@/server/auth";
import { sameOrigin, permitted } from "@/server/ai/limits";
import { catalog, route } from "@/server/runs/model";
export async function POST(req: Request) {
  if (!sameOrigin(req) || !(await permitted(req, "demo")))
    return new Response("Please return home and try again next hour.", {
      status: 429,
    });
  const run = catalog.find(
    (r) => r.id === new URL(req.url).searchParams.get("run"),
  );
  const res = NextResponse.redirect(
    new URL(
      run ? route(run) : "/app",
      process.env.BETTER_AUTH_URL || "http://localhost:3000",
    ),
    303,
  );
  res.cookies.set("dq-demo", stamp(), {
    httpOnly: true,
    sameSite: "lax",
    secure: req.url.startsWith("https:"),
    path: "/",
  });
  return res;
}
