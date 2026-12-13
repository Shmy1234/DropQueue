"use client";
import { useEffect, useState } from "react";
import { commitmentOf } from "./proof";
import { percent, explain, type Drop, type Fair } from "@/server/runs/model";
export function Fairness({ run }: { run: Fair }) {
  return (
    <>
      <p>
        {run.parameters.customers.toLocaleString("en-US")} buyers ·{" "}
        {run.seeds.length} seeds · reaction delay{" "}
        {run.parameters.reaction_delay_ms}
      </p>
      <h2>Share of units won</h2>
      {(["fast", "medium", "slow"] as const).map((g) => (
        <section className="shares" key={g}>
          <h3>
            {run.parameters.one_way_latency_ms[g]} ms · {g}
          </h3>
          {(["Population", "FIFO", "Lottery"] as const).map((label, i) => {
            const value = percent(
              [
                run.population_share[g],
                run.win_share.fifo[g],
                run.win_share.lottery[g],
              ][i],
            );
            return (
              <div key={label}>
                <span>{label}</span>
                <div className="track">
                  <div
                    style={{
                      width: value,
                      background: [
                        "var(--muted)",
                        "var(--ink)",
                        "var(--accent)",
                      ][i],
                    }}
                  />
                </div>
                <code>{value}</code>
              </div>
            );
          })}
        </section>
      ))}
      <p>{explain(run, 0)}</p>
    </>
  );
}
export function Proof({ run }: { run: Drop }) {
  const [result, set] = useState("");
  return (
    <details>
      <summary>Lottery proof</summary>
      <p>Published commitment</p>
      <code>{run.commitment}</code>
      <p>Revealed seed</p>
      <code>{run.seed}</code>
      <button
        onClick={async () => {
          const tickets = await Promise.all(
            run.rows.map(async (x) => ({
              rank: x.position,
              hash: await commitmentOf(
                run.seed +
                  Array.from(new TextEncoder().encode(x.buyer), (b) =>
                    b.toString(16).padStart(2, "0"),
                  ).join(""),
              ),
            })),
          );
          set(
            (await commitmentOf(run.seed)) === run.commitment &&
              tickets
                .sort((a, b) => a.hash.localeCompare(b.hash))
                .every((x, i) => x.rank === i + 1)
              ? "Commitment and ticket order verified."
              : "Verification failed. Compare the source run.",
          );
        }}
      >
        Verify SHA-256
      </button>
      <p role="status">{result}</p>
    </details>
  );
}
export function Ledger({
  run,
  replay,
  row,
}: {
  run: Drop;
  replay: boolean;
  row: number;
}) {
  const [step, set] = useState(
      replay ? Math.min(Math.max(row || 1, 1), run.rows.length) : run.rows.length,
    ),
    [playing, play] = useState(false);
  const [selected, pick] = useState(row || 1);
  useEffect(() => {
    if (!playing) return;
    const timer = setInterval(
      () => set((x) => Math.min(x + 1, run.rows.length)),
      900,
    );
    return () => clearInterval(timer);
  }, [playing, run]);
  const done = step === run.rows.length;
  useEffect(() => {
    if (done) play(false);
  }, [done]);
  return (
    <>
      {replay && (
        <div className="tools">
          <button
            onClick={() => {
              if (done) set(1);
              play(done || !playing);
            }}
          >
            {playing && !done ? "Pause" : "Play"}
          </button>
          <button
            disabled={done}
            onClick={() => {
              play(false);
              set(step + 1);
            }}
          >
            Step
          </button>
          <button
            onClick={() => {
              play(false);
              set(1);
            }}
          >
            Reset
          </button>
          <input
            aria-label="Hold attempt"
            type="range"
            min={1}
            max={run.rows.length}
            value={step}
            onChange={(e) => {
              play(false);
              set(+e.target.value);
            }}
          />
        </div>
      )}
      <p aria-live="polite">{explain(run, replay ? step : selected)}</p>
      <table>
        <thead>
          <tr>
            <th>Rank</th>
            <th>Buyer</th>
            <th>Qty</th>
            <th>Hold result</th>
          </tr>
        </thead>
        <tbody>
          {run.rows.slice(0, step).map((x) => (
            <tr
              key={x.position}
              className={
                x.position === (replay ? step : selected) ? "chosen" : ""
              }
            >
              <td>{x.position}</td>
              <td>
                <button
                  onClick={() => {
                    if (replay) {
                      play(false);
                      set(x.position);
                    } else pick(x.position);
                  }}
                >
                  {x.buyer}
                </button>
              </td>
              <td>{x.quantity}</td>
              <td>{x.result.replaceAll("_", " ")}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}
