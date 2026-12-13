"use client";
import { useState } from "react";
import Link from "next/link";
import { catalog, route } from "@/server/runs/model";
import Challenge from "../ui/Challenge";
import { Primary } from "../ui/controls";
import { useRouter } from "next/navigation";
export default function Ask({
  initial,
  siteKey,
}: {
  initial?: string;
  siteKey: string;
}) {
  const router = useRouter();
  const [id, pick] = useState(
      catalog.find((x) => x.id === initial)?.id || "studio",
    ),
    [n, row] = useState(3),
    [text, answer] = useState(""),
    [busy, set] = useState(false),
    [attempt, retry] = useState(0);
  const run = catalog.find((x) => x.id === id) ?? catalog[0];
  const ledger = "rows" in run;
  return (
    <form
      className="stack"
      onSubmit={async (e) => {
        e.preventDefault();
        const data = new FormData(e.currentTarget);
        set(true);
        answer("");
        try {
          const res = await fetch("/api/ask", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              id: run.id,
              n,
              question: data.get("question"),
              token: data.get("cf-turnstile-response"),
            }),
          });
          const reader = res
            .body!.pipeThrough(new TextDecoderStream())
            .getReader();
          for (;;) {
            const { done, value } = await reader.read();
            if (done) break;
            answer((t) => t + value);
          }
        } catch {
          answer("Connection lost. Try again or open the source.");
        } finally {
          set(false);
          retry(attempt + 1);
          router.refresh();
        }
      }}
    >
      <label>
        Simulated run
        <select
          disabled={busy}
          value={id}
          onChange={(e) => {
            pick(e.target.value);
            answer("");
          }}
        >
          {catalog.map((x) => (
            <option key={x.id} value={x.id}>
              {x.name}
            </option>
          ))}
        </select>
      </label>
      {ledger && (
        <label>
          Ledger row
          <select
            disabled={busy}
            value={n}
            onChange={(e) => {
              row(Number(e.target.value));
              answer("");
            }}
          >
            {run.rows.map((x) => (
              <option key={x.position} value={x.position}>
                {x.position} · {x.buyer} · {x.result.replaceAll("_", " ")}
              </option>
            ))}
          </select>
        </label>
      )}
      <label>
        Question
        <textarea
          key={id}
          name="question"
          maxLength={500}
          required
          defaultValue={
            ledger
              ? "Why did this hold get this result?"
              : "How did latency affect the lottery?"
          }
        />
      </label>
      <Challenge key={attempt} siteKey={siteKey} />
      <Primary disabled={busy}>
        {busy ? "Checking…" : "Ask about this run"}
      </Primary>
      <div role="status">{text}</div>
      <Link href={route(run, "holds-ledger") + (ledger ? "?row=" + n : "")}>
        Source · {run.name}
        {ledger ? " · row " + n : " · win shares"}
      </Link>
    </form>
  );
}
