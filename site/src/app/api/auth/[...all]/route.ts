import { auth } from "@/server/auth";
import { challenge, permitted } from "@/server/ai/limits";
export const GET = (r: Request) => auth.handler(r);
export async function POST(r: Request) {
  const path = decodeURIComponent(new URL(r.url).pathname).replace(/\/+$/, "");
  const signup = path.includes("/sign-up");
  if (
    (signup || path.includes("/sign-in")) &&
    !(await permitted(r, signup ? "signup" : "signin"))
  )
    return Response.json(
      { message: "Too many attempts. Try again next hour." },
      { status: 429 },
    );
  if (signup && !(await challenge(r.headers.get("x-turnstile") || "")))
    return Response.json(
      { message: "Please complete the security check and try again." },
      { status: 403 },
    );
  return auth.handler(r);
}
