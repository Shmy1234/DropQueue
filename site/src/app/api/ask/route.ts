import OpenAI from "openai";
import { viewer } from "@/server/auth";
import { findRun } from "@/server/runs/workspace";
import { explain } from "@/server/runs/model";
import {
  sameOrigin,
  permitted,
  challenge,
  take,
  cap,
  day,
} from "@/server/ai/limits";
export async function POST(req: Request) {
  const user = await viewer();
  if (!user || !sameOrigin(req))
    return new Response("Sign in to ask about a run.", { status: 403 });
  if (!(await permitted(req, "ask")))
    return new Response("Try again next hour or open the run.", {
      status: 429,
    });
  const { id, n, question, token } = await req.json();
  if (user.id === "guest" && !(await challenge(token)))
    return new Response("Complete the security check and try again.", {
      status: 403,
    });
  if (
    typeof id !== "string" ||
    typeof question !== "string" ||
    !question.trim() ||
    question.length > 500
  )
    return new Response("Choose a run and enter a short question.", {
      status: 400,
    });
  const run = await findRun(id);
  if (!run || ("rows" in run && !run.rows.some((x) => x.position === n)))
    return new Response("Choose a valid run and row.", { status: 400 });
  if (!(await take("ai:" + user.id, day(), cap(user.id))))
    return new Response(
      "Daily limit reached. Open the source below or try again after midnight UTC.",
      { status: 429 },
    );
  const fallback = explain(run, n);
  if (!process.env.OPENAI_API_KEY)
    return new Response(
      "AI is offline. Here is the recorded result. " + fallback,
    );
  const stream = new ReadableStream({
    async start(controller) {
      const send = (s: string) =>
        controller.enqueue(new TextEncoder().encode(s));
      try {
        const events = await new OpenAI({
          timeout: 18000,
          maxRetries: 0,
        }).responses.create({
          model: process.env.OPENAI_MODEL || "gpt-5.4-nano",
          store: false,
          stream: true,
          max_output_tokens: 600,
          instructions:
            "Only explain the selected simulated DropQueue row or fairness shares. Cite its rank or latency group. Use only the supplied facts. Decline unrelated requests. Answer briefly.",
          input: JSON.stringify({ question, run, selected: fallback }),
        });
        for await (const event of events)
          if (event.type === "response.output_text.delta") send(event.delta);
      } catch {
        send(" AI is unavailable. " + fallback);
      } finally {
        controller.close();
      }
    },
  });
  return new Response(stream, {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
