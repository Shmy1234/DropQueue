import { useEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";

const ARRIVAL_ORDER = [
  { entry: "A", prefix: "f132" },
  { entry: "B", prefix: "81dc" },
  { entry: "C", prefix: "73f0" },
];
const TICKET_ORDER = [...ARRIVAL_ORDER].sort((left, right) => left.prefix.localeCompare(right.prefix));
const MOTION_QUERY = "(prefers-reduced-motion: reduce)";

type Playback = "arrival" | "playing" | "paused" | "ranked";

export function TicketOrder() {
  const [playback, setPlayback] = useState<Playback>("arrival");
  const [reduced, setReduced] = useState(() => typeof window !== "undefined" && window.matchMedia(MOTION_QUERY).matches);
  const strip = useRef<HTMLOListElement>(null);

  useEffect(() => {
    const preference = window.matchMedia(MOTION_QUERY);
    const updatePreference = () => {
      setReduced(preference.matches);
      if (preference.matches) {
        setPlayback((current) => current === "playing" || current === "paused" ? "ranked" : current);
      }
    };
    const pause = () => setPlayback((current) => current === "playing" ? "paused" : current);
    const onVisibility = () => { if (document.hidden) pause(); };
    const observer = new IntersectionObserver(([entry]) => { if (!entry.isIntersecting) pause(); });
    if (strip.current) observer.observe(strip.current);
    document.addEventListener("visibilitychange", onVisibility);
    preference.addEventListener("change", updatePreference);
    updatePreference();
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", onVisibility);
      preference.removeEventListener("change", updatePreference);
    };
  }, []);

  const playing = playback === "playing";
  const ranked = playback === "ranked";
  const order = ranked ? TICKET_ORDER : ARRIVAL_ORDER;
  const status = playing ? "Reordering by ticket."
    : playback === "paused" ? "Paused while reordering by ticket."
    : `${ranked ? "Ticket" : "Arrival"} order: ${order.map((ticket) => ticket.entry).join(", ")}`;

  const togglePlayback = () => {
    if (reduced || ranked || document.hidden) return;
    if (!playing) strip.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
    setPlayback(playing ? "paused" : "playing");
  };

  return (
    <details className="ticket-explainer" onToggle={(event) => {
      if (!event.currentTarget.open) setPlayback("arrival");
    }}>
      <summary>How lottery ranking works</summary>
      <p className="muted small">Conceptual illustration using an all-zero seed and example references A, B and C. Each ticket is SHA-256 of the seed bytes followed by the reference. The lowest ticket ranks first.</p>
      <ol ref={strip} className="ticket-strip" aria-label="Example tickets" role="list" data-playback={playback}
        onAnimationEnd={() => setPlayback((current) => current === "playing" || current === "paused" ? "ranked" : current)}>
        {order.map((ticket, slot) => {
          const rank = TICKET_ORDER.indexOf(ticket);
          const offset = Math.sign(slot - rank) * 32;
          return (
            <li key={ticket.entry} className="ticket" style={{ "--slot": slot, "--rank": rank, "--offset": `${offset}px` } as CSSProperties}>
              <strong>Entry {ticket.entry}</strong>
              <span className="mono"><span className="sr-only">Ticket starts with </span>{ticket.prefix}<span aria-hidden="true">…</span></span>
            </li>
          );
        })}
      </ol>
      <div className="ticket-controls">
        <button type="button" className="secondary" aria-disabled={reduced || ranked} onClick={togglePlayback}>
          {playing ? "Pause" : "Play"}
        </button>
        <button type="button" className="secondary" aria-disabled={ranked} onClick={() => setPlayback("ranked")}>Step</button>
        <button type="button" className="secondary" aria-disabled={playback === "arrival"} onClick={() => setPlayback("arrival")}>Reset</button>
      </div>
      {reduced && <p className="small muted">Reduced motion is on. Use Step to show the ticket order.</p>}
      <p className="small muted" role="status">{status}</p>
    </details>
  );
}
