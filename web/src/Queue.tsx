import { useState } from "react";
import { secondsUntil, tally } from "./format";
import type { BoardEntry } from "./types";

const STATUSES = ["all", "waiting", "admitted", "holding", "purchased", "ended", "sold_out"] as const;

function label(status: string): string {
  return status.replace("_", " ");
}

export function Queue({ entries, now }: { entries: BoardEntry[]; now: number }) {
  const [filter, setFilter] = useState<(typeof STATUSES)[number]>("all");
  const counts = tally(entries, (entry) => entry.status);
  const shown = filter === "all" ? entries : entries.filter((entry) => entry.status === filter);
  return (
    <section className="panel" aria-labelledby="queue-title">
      <div className="panel-head">
        <h2 id="queue-title">Queue</h2>
        <div className="filters" role="group" aria-label="Filter by status">
          {STATUSES.map((status) => (
            <button key={status} type="button" className={filter === status ? "filter on" : "filter"} aria-pressed={filter === status} onClick={() => setFilter(status)}>
              {label(status)} <span className="num">{status === "all" ? entries.length : (counts[status] ?? 0)}</span>
            </button>
          ))}
        </div>
      </div>
      {entries.length === 0 ? (
        <p className="empty">Nobody has joined this drop yet. Entries appear here as customers join the waiting room.</p>
      ) : (
        <div className="table-wrap" tabIndex={0} aria-label="Queue entries, scrollable">
          <table>
            <caption className="sr-only">First {entries.length} queue entries by position</caption>
            <thead>
              <tr>
                <th scope="col">Position</th>
                <th scope="col">Customer</th>
                <th scope="col">Arrival</th>
                <th scope="col">Status</th>
                <th scope="col">Hold</th>
                <th scope="col">Units</th>
                <th scope="col">Expires in</th>
              </tr>
            </thead>
            <tbody>
              {shown.map((entry) => {
                const remaining = entry.hold_state === "held" ? secondsUntil(entry.expires_at, now) : null;
                return (
                  <tr key={entry.customer_ref}>
                    <td className="num">{entry.position ?? "sealed"}</td>
                    <td className="mono">{entry.customer_ref}</td>
                    <td>{entry.arrival}</td>
                    <td>
                      <span className={`status status-${entry.status}`}>{label(entry.status)}</span>
                    </td>
                    <td>{entry.hold_state ?? "none"}</td>
                    <td className="num">{entry.quantity ?? ""}</td>
                    <td className="num">{remaining === null ? "" : `${remaining} s`}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
