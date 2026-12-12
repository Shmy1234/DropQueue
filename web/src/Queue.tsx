import { useRef, useState } from "react";
import { secondsUntil, tally } from "./format";
import type { BoardEntry } from "./types";

export const QUEUE_STATUSES = [
  "all",
  "waiting",
  "admitted",
  "holding",
  "purchased",
  "ended",
  "sold_out",
] as const;

export type QueueFilter = (typeof QUEUE_STATUSES)[number];

function label(status: string): string {
  return status.replace("_", " ");
}

export function Queue({
  entries,
  now,
  initialFilter = "all",
}: {
  entries: BoardEntry[];
  now: number;
  initialFilter?: QueueFilter;
}) {
  const [filter, setFilter] = useState<QueueFilter>(initialFilter);
  const allFilter = useRef<HTMLButtonElement>(null);
  const counts = tally(entries, (entry) => entry.status);
  const shown = filter === "all" ? entries : entries.filter((entry) => entry.status === filter);
  return (
    <section className="panel queue-panel" aria-labelledby="queue-title">
      <div className="panel-head">
        <h2 id="queue-title">Queue</h2>
        <div className="filters" role="group" aria-label="Filter by status">
          {QUEUE_STATUSES.map((status) => (
            <button key={status} ref={status === "all" ? allFilter : undefined} type="button" className={filter === status ? "filter on" : "filter"} aria-pressed={filter === status} onClick={() => setFilter(status)}>
              {label(status)} <span className="num">{status === "all" ? entries.length : (counts[status] ?? 0)}</span>
            </button>
          ))}
        </div>
      </div>
      {entries.length === 0 ? (
        <p className="empty">Nobody has joined this drop yet. Entries appear here as customers join the waiting room.</p>
      ) : shown.length === 0 ? (
        <div className="empty-filter" role="status">
          <p className="empty">No entries currently in "{label(filter)}" status.</p>
          <button type="button" className="secondary" onClick={() => { setFilter("all"); allFilter.current?.focus(); }}>
            Show all {entries.length} entries
          </button>
        </div>
      ) : (
        <div className="table-wrap" role="region" tabIndex={0} aria-label="Queue entries, scrollable">
          <table>
            <caption className="sr-only">
              Showing {shown.length} of {entries.length} queue entries by position
            </caption>
            <thead>
              <tr>
                <th scope="col" className="num">Position</th>
                <th scope="col">Customer</th>
                <th scope="col">Status</th>
                <th scope="col" className="num">Expires in</th>
                <th scope="col" className="num">Units</th>
                <th scope="col">Hold</th>
                <th scope="col">Arrival</th>
              </tr>
            </thead>
            <tbody>
              {shown.map((entry) => {
                const remaining = entry.hold_state === "held" ? secondsUntil(entry.expires_at, now) : null;
                return (
                  <tr key={entry.customer_ref}>
                    <td className="num">{entry.position ?? "sealed"}</td>
                    <td className="mono">{entry.customer_ref}</td>
                    <td>
                      <span className={`status status-${entry.status}`}>{label(entry.status)}</span>
                    </td>
                    <td className="num">{remaining !== null && <time dateTime={entry.expires_at ?? undefined} title={entry.expires_at ?? undefined}>{remaining} s</time>}</td>
                    <td className="num">{entry.quantity ?? ""}</td>
                    <td>{entry.hold_state ?? "none"}</td>
                    <td>{entry.arrival}</td>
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
