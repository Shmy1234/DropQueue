import { clock } from "./format";
import type { DropStatus } from "./types";

export function EventStream({ drop, receivedAt, auditReceivedAt }: {
  drop: DropStatus;
  receivedAt?: string | null;
  auditReceivedAt?: string | null;
}) {
  const scheduled = drop.phase === "scheduled";
  const windowClosed = drop.phase === "fifo" || drop.phase === "sold_out";
  const events = [
    { id: "open", at: drop.opens_at, label: scheduled ? "Drop scheduled to open" : "Drop opened", upcoming: scheduled },
    { id: "close", at: drop.window_closes_at, label: windowClosed ? "Lottery window closed" : "Lottery window closes", upcoming: !windowClosed },
    { id: "board", at: receivedAt, label: "Latest board receipt", upcoming: false },
    { id: "audit", at: auditReceivedAt, label: "Latest audit receipt", upcoming: false },
  ].filter((event) => event.at).sort((first, second) => Date.parse(first.at ?? "") - Date.parse(second.at ?? ""));

  return (
    <section className="panel event-stream" aria-labelledby="event-title">
      <div className="panel-head">
        <h2 id="event-title">Event stream</h2>
        <span className="eyebrow">Local time</span>
      </div>
      <ol className="events" role="list">
        {events.map((event) => (
          <li key={event.id} className={event.upcoming ? "upcoming" : undefined}>
            <time className="mono" dateTime={event.at ?? undefined} title={event.at ?? undefined}>{clock(event.at ?? null)}</time>
            <span>{event.label}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}
