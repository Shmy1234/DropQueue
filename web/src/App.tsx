import { useEffect, useState } from "react";
import { ApiError, listDrops, readAudit, readBoard } from "./api";
import { clock, money } from "./format";
import { useNow, usePolling } from "./hooks";
import { Inventory } from "./Inventory";
import { Lottery } from "./Lottery";
import { Queue } from "./Queue";
import { Results } from "./Results";
import type { Board } from "./types";

type Tab = "live" | "results";

function Logo() {
  return (
    <svg width="28" height="28" viewBox="0 0 32 32" aria-hidden="true">
      <rect width="32" height="32" rx="7" fill="var(--accent)" />
      <path d="M9 9h8a7 7 0 010 14H9z" fill="none" stroke="var(--on-accent)" strokeWidth="3" />
    </svg>
  );
}

function Kpis({ board }: { board: Board }) {
  const { drop } = board;
  const waiting = board.entries.filter((entry) => entry.status === "waiting").length;
  const items = [
    { label: "Phase", value: drop.phase.replace("_", " "), unit: "" },
    { label: "Queue depth", value: String(waiting), unit: "waiting" },
    { label: "Admission frontier", value: String(drop.admission_frontier), unit: "position" },
    { label: "Entries", value: String(drop.entries), unit: "joined" },
    { label: "Price", value: money(drop.unit_price_minor, drop.currency), unit: "per unit" },
    { label: "Window closes", value: clock(drop.window_closes_at), unit: "local time" },
  ];
  return (
    <dl className="kpis">
      {items.map((item) => (
        <div key={item.label} className="kpi">
          <dt>{item.label}</dt>
          <dd>
            <span className="num">{item.value}</span> <span className="muted small">{item.unit}</span>
          </dd>
        </div>
      ))}
    </dl>
  );
}

function Problem({ error, retry }: { error: Error; retry: () => void }) {
  const unreachable = error instanceof ApiError && error.status === 0;
  const unauthorized = error instanceof ApiError && error.status === 401;
  return (
    <div className="panel problem" role="alert">
      <h2>{unreachable ? "The service is not reachable" : unauthorized ? "The operator key was refused" : "Something went wrong"}</h2>
      <p>
        {unreachable && "Start the service and the dashboard together with scripts/demo.ps1, or point DROPQUEUE_URL at a running service."}
        {unauthorized && "Start the dashboard with OPERATOR_API_KEY set to the service's operator key."}
        {!unreachable && !unauthorized && `The API answered ${error.message}.`}
      </p>
      <button type="button" className="primary" onClick={retry}>
        Try again
      </button>
    </div>
  );
}

function Live() {
  const now = useNow(1000);
  const drops = usePolling(listDrops, "drops", 5000);
  const [chosen, setChosen] = useState<string | null>(null);
  const active = chosen ?? drops.data?.drops[0]?.drop_id ?? null;
  const board = usePolling(active ? () => readBoard(active) : null, `board:${active}`, 2000);
  const audit = usePolling(active ? () => readAudit(active) : null, `audit:${active}`, 2000);

  useEffect(() => {
    if (chosen && drops.data && !drops.data.drops.some((item) => item.drop_id === chosen)) setChosen(null);
  }, [chosen, drops.data]);

  if (drops.loading) return <p className="muted" role="status">Loading drops.</p>;
  if (drops.error && !drops.data) return <Problem error={drops.error} retry={drops.retry} />;
  if (drops.data && drops.data.drops.length === 0) {
    return (
      <div className="panel empty-state">
        <h2>No drops yet</h2>
        <p>Create one through the API, or run the seeded demo to watch a drop sell out with simulated customers.</p>
        <pre className="mono">scripts/demo.ps1</pre>
      </div>
    );
  }
  return (
    <>
      <div className="toolbar">
        <label>
          Drop
          <select value={active ?? ""} onChange={(event) => setChosen(event.target.value)}>
            {drops.data?.drops.map((item) => (
              <option key={item.drop_id} value={item.drop_id}>
                {item.name}
              </option>
            ))}
          </select>
        </label>
        <span className={board.error ? "chip chip-bad" : "chip chip-live"} role="status">
          {board.error ? "Connection lost, retrying" : "Live, refreshing every 2 s"}
        </span>
      </div>
      {board.loading && !board.data && <p className="muted" role="status">Loading drop.</p>}
      {board.error && !board.data && <Problem error={board.error} retry={board.retry} />}
      {board.data && (
        <>
          <Kpis board={board.data} />
          <Inventory drop={board.data.drop} audit={audit.data} />
          <Lottery drop={board.data.drop} />
          <Queue entries={board.data.entries} now={now} />
        </>
      )}
    </>
  );
}

export function App() {
  const [tab, setTab] = useState<Tab>("live");
  return (
    <>
      <header className="top">
        <div className="brand">
          <Logo />
          <div>
            <h1>DropQueue</h1>
            <p className="muted small">Operator dashboard</p>
          </div>
        </div>
        <nav aria-label="Views">
          <button type="button" className={tab === "live" ? "tab on" : "tab"} aria-current={tab === "live"} onClick={() => setTab("live")}>
            Live drop
          </button>
          <button type="button" className={tab === "results" ? "tab on" : "tab"} aria-current={tab === "results"} onClick={() => setTab("results")}>
            Harness results
          </button>
        </nav>
      </header>
      <main>{tab === "live" ? <Live /> : <Results />}</main>
    </>
  );
}
