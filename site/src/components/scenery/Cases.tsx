"use client";
import { useState } from "react";
import { ArrowLeft, ArrowRight, Pause, Play } from "lucide-react";
import { Demo } from "../brand";
import { percent } from "@/server/runs/model";
import fair from "../../../data/runs/fair-200.json";
const groups = ["fast", "medium", "slow"] as const;
export default function Cases() {
  const [i, set] = useState(0);
  const [paused, pause] = useState(false);
  const group = groups[i];
  const a = percent(fair.win_share.fifo[group]),
    b = percent(fair.win_share.lottery[group]);
  return (
    <section aria-label="Simulated scenarios" className="cases">
      <div aria-live="polite">
        <strong>
          Simulated drop · {fair.parameters.customers.toLocaleString("en-US")}{" "}
          buyers · {fair.parameters.units} units
        </strong>
        <h2>
          {
            ["First in line", "Caught in the middle", "A shot on a slow link"][
              i
            ]
          }
        </h2>
        <p>
          Buyers at {fair.parameters.one_way_latency_ms[group]} ms won {a} of
          units under FIFO and {b} in the lottery.
        </p>
        <Demo id={fair.id} />
      </div>
      <div className="chart">
        <div className="row">
          <b>Share of units won</b>
          <button
            aria-label={paused ? "Play comparison" : "Pause comparison"}
            onClick={() => pause(!paused)}
          >
            {paused ? <Play /> : <Pause />}
          </button>
        </div>
        {[a, b].map((v, j) => (
          <div key={group + j}>
            <div className="row">
              <span>{j ? "Lottery" : "FIFO"}</span>
              <code>{v}</code>
            </div>
            <div className="track">
              <div
                className="loop"
                style={{
                  width: v,
                  background: j ? "var(--accent)" : "var(--ink)",
                  animationPlayState: paused ? "paused" : "running",
                }}
              />
            </div>
          </div>
        ))}
        <div className="tools">
          <button
            aria-label="Previous scenario"
            onClick={() => set((i + 2) % 3)}
          >
            <ArrowLeft />
          </button>
          {groups.map((g, k) => (
            <button key={g} aria-pressed={i === k} onClick={() => set(k)}>
              {g}
            </button>
          ))}
          <button aria-label="Next scenario" onClick={() => set((i + 1) % 3)}>
            <ArrowRight />
          </button>
        </div>
      </div>
    </section>
  );
}
