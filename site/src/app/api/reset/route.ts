import { provision } from "@/server/runs/workspace";
export async function GET(req: Request) {
  if (
    !process.env.CRON_SECRET ||
    req.headers.get("authorization") !== "Bearer " + process.env.CRON_SECRET
  )
    return new Response(null, { status: 403 });
  await provision("guest", true);
  return Response.json({ reset: true });
}
