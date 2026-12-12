import { useState } from "react";
import { ApiError, request } from "./api";
import { useNow, usePolling } from "./hooks";
import { money } from "./format";
import type { DropStatus, BoardEntry } from "./types";

type Drop = DropStatus & { admission_batch: number; admission_ttl_seconds: number; max_units_per_customer: number };
type Entry = Pick<BoardEntry, "position" | "status"> & { hold_id: string | null };
type Hold = { status: string; expires_at: string; amount_minor: number; currency: string; quantity: number };

export function estimate(drop: Pick<Drop, "admission_batch" | "admission_frontier" | "admission_ttl_seconds" | "window_closes_at">, position: number | null, now: number) {
  if (position === null) return Math.max(0, Math.ceil((Date.parse(drop.window_closes_at) - now) / 1000));
  return Math.ceil(Math.max(0, position - drop.admission_frontier) / drop.admission_batch) * drop.admission_ttl_seconds;
}

export function Customer({ id }: { id: string }) {
  return <main className="waiting">
    <a href="/">Operator dashboard</a>
    <h1>Customer waiting room</h1>
    <form className="access">
      <label>Drop ID <input name="drop" defaultValue={id} required pattern="[a-zA-Z0-9_\-]+" /></label>
      <button className="primary">Open drop</button>
    </form>
    {/^[a-zA-Z0-9_-]+$/.test(id) ? <Room key={id} id={id} /> : <p>Enter the drop ID from your invitation.</p>}
  </main>;
}

function Room({ id }: { id: string }) {
  const storage = "dq-entry-" + id;
  const [token, setToken] = useState(() => sessionStorage.getItem(storage) ?? "");
  const [quantity, setQuantity] = useState(1);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  const now = useNow(1000);
  const path = "/v1/drops/" + id;
  const simulator = usePolling(() => request<boolean>("/v1/simulator", ""), "simulator", 60000);
  const poll = usePolling(async () => {
    const drop = await request<Drop>(path, "");
    const entry = token ? await request<Entry>("/v1/entries/me", token) : null;
    const hold = entry?.hold_id ? await request<Hold>("/v1/holds/" + entry.hold_id, token) : null;
    return { drop, entry, hold };
  }, id + ":" + token, 2000);

  async function submit(url: string, body: object) {
    setBusy(true);
    setFailure("");
    const slot = storage + url + JSON.stringify(body);
    try {
      const key = sessionStorage.getItem(slot) ?? crypto.randomUUID();
      sessionStorage.setItem(slot, key);
      const result = await request<{ entry_token?: string }>(url, token, body, key);
      if (result.entry_token) {
        sessionStorage.setItem(storage, result.entry_token);
        setToken(result.entry_token);
      }
      sessionStorage.removeItem(slot);
      poll.retry();
    } catch (error) {
      if (error instanceof ApiError && error.status >= 400 && error.status < 500) sessionStorage.removeItem(slot);
      setFailure(String(error) + ". Check your details and try again.");
    } finally {
      setBusy(false);
    }
  }

  const { drop, entry, hold } = poll.data ?? {};
  const remaining = hold ? Math.max(0, Math.ceil((Date.parse(hold.expires_at) - now) / 1000)) : 0;
  const endpoint = "/v1/holds/" + entry?.hold_id;
  return <section aria-label="Reservation">
    {poll.loading && <p role="status">Checking availability...</p>}
    {poll.error && <p role="alert">Unable to refresh. {poll.error.message} <button onClick={poll.retry}>Retry</button></p>}
    {failure && <p role="alert">{failure}</p>}
    {busy && <p role="status">Submitting...</p>}
    {drop && <>
      <h2>{drop.name}</h2>
      <p>{money(drop.unit_price_minor, drop.currency)} per unit &middot; {drop.units_available} available</p>
      <p role="status">{hold?.status === "confirmed" ? "Reservation confirmed" : (hold?.status ?? entry?.status ?? drop.phase).replaceAll("_", " ")}</p>
      {entry?.status === "ended" && !hold && <p>Your admission window has closed.</p>}
      {!entry && (drop.phase === "scheduled" ? <p>Opens {new Date(drop.opens_at).toLocaleString()}</p> :
        drop.phase !== "sold_out" && <form className="access" onSubmit={event => {
          event.preventDefault();
          void submit(path + "/entries", { customer_ref: new FormData(event.currentTarget).get("customer") });
        }}>
          <label>Customer reference <input name="customer" required maxLength={64} pattern="[A-Za-z0-9._\-]+" aria-describedby="reference-help" /></label>
          <span id="reference-help">Use letters, numbers, periods, underscores or hyphens.</span>
          <button className="primary" disabled={busy}>Join queue</button>
        </form>)}
      {entry?.status === "waiting" && <p>Position {entry.position ?? "pending lottery"} &middot; Estimated wait {estimate(drop, entry.position, now)} s {entry.position === null ? "until the draw" : "based on admission batches"}. Availability may change.</p>}
      {entry?.status === "admitted" && <form className="access" onSubmit={event => {
        event.preventDefault();
        void submit("/v1/holds", { quantity });
      }}>
        <label>Quantity <input type="number" required min={1} max={drop.max_units_per_customer} value={quantity || ""} onChange={event => setQuantity(Number(event.target.value))} /></label>
        <button className="primary" disabled={busy || !!poll.error}>Reserve units</button>
      </form>}
      {hold && <p>{hold.quantity} units &middot; {money(hold.amount_minor, hold.currency)} &middot; Reference {entry?.hold_id}</p>}
      {hold?.status === "held" && <>
        <p role="timer">{remaining} seconds left to pay</p>
        <p role="status">{remaining === 0 ? "Payment window closed. Checking reservation status." : remaining <= 10 ? "Your hold is about to expire." : ""}</p>
        {simulator.data ? <button className="primary" disabled={busy || !!poll.error || !remaining} onClick={() => void submit(endpoint + "/simulate", {})}>Simulate payment</button> : <p>Waiting for payment confirmation from the provider.</p>}
        <button disabled={busy || !!poll.error || !remaining} onClick={() => void submit(endpoint + "/release", {})}>Release hold</button>
      </>}
    </>}
  </section>;
}
