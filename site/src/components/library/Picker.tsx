"use client";
import { useState } from "react";
import Link from "next/link";
import { catalog, route, type Feature } from "@/server/runs/model";
export default function Picker({ feature }: { feature?: Feature }) {
  const options = catalog.filter(
    (r) => !feature || "rows" in r !== (feature === "fairness-harness"),
  );
  const [id, set] = useState(options[0].id);
  return (
    <section className="picker">
      <h2>New run</h2>
      <p>
        Choose a pre-computed simulation. For other settings,{" "}
        <a href="https://github.com/Shmy1234/DropQueue/releases">
          download the local harness
        </a>
        .
      </p>
      <div className="tools">
        <select
          aria-label="Run settings"
          value={id}
          onChange={(e) => set(e.target.value)}
        >
          {options.map((r) => (
            <option key={r.id} value={r.id}>
              {"rows" in r
                ? r.name +
                  " · " +
                  r.rows.length +
                  " buyers · " +
                  r.units +
                  " units"
                : r.parameters.customers +
                  " buyers · " +
                  r.name +
                  " · " +
                  r.seeds.length +
                  " seeds"}
            </option>
          ))}
        </select>
        <Link
          className="primary"
          href={route(
            options.find((r) => r.id === id)!,
            feature,
          )}
        >
          Open run →
        </Link>
      </div>
    </section>
  );
}
