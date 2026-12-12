import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { ApiError, connected, setOperator, listDrops, readAudit, readBoard } from "./api";
import { createDemo } from "./demo";
import { clock, money, percent } from "./format";
import { useNow, usePolling } from "./hooks";
import { Inventory } from "./Inventory";
import { EventStream } from "./EventStream";
import { Lottery } from "./Lottery";
import { Queue } from "./Queue";
import { Results } from "./Results";
import { TABS, nextTabForKey, readInitialTab, type Tab } from "./tabs";
import type { Board, Proof } from "./types";

function Logo() {
  return (
    <svg width="28" height="28" viewBox="0 0 28 28" aria-hidden="true">
      <path d="M2 8h24v3a3 3 0 0 0 0 6v3H2v-3a3 3 0 0 0 0-6zM18 8v3m0 2v2m0 2v3" fill="none" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function phaseLabel(phase: Board["drop"]["phase"]): string {
  if (phase === "sold_out") return "Sold out";
  if (phase === "fifo") return "FIFO queue";
  if (phase === "lottery") return "Lottery window";
  return "Scheduled";
}

export function Kpis({ board, onProof }: { board: Board; onProof?: () => void }) {
  const { drop } = board;
  const waiting = board.entries.filter((entry) => entry.status === "waiting").length;
  const admitted = board.entries.filter((entry) => entry.status === "admitted" || entry.status === "holding").length;
  const committed = drop.units_total > 0 ? (drop.units_confirmed + drop.units_held) / drop.units_total : 0;
  const items = [
    { label: "Queue depth", value: String(waiting), unit: `${admitted} active` },
    { label: "Admission frontier", value: String(drop.admission_frontier), unit: "position" },
    { label: "Entries", value: String(drop.entries), unit: "joined" },
    { label: "Committed", value: percent(committed), unit: `${drop.units_confirmed + drop.units_held}/${drop.units_total} units` },
    { label: "Price", value: money(drop.unit_price_minor, drop.currency), unit: `TTL ${drop.hold_ttl_seconds}s` },
    { label: "Window closes", value: clock(drop.window_closes_at), unit: "local time" },
  ];
  return (
    <section className="status-block" aria-labelledby="drop-status-heading">
      <div className="drop-banner">
        <div className="drop-title-row">
          <div>
            <p className="eyebrow">Active drop</p>
            <h2 id="drop-status-heading" className="drop-name">{drop.name}</h2>
          </div>
          {onProof && <button type="button" className="primary" aria-haspopup="dialog" onClick={onProof}>Open lottery proof <span aria-hidden="true">&rarr;</span></button>}
        </div>
        <div className="drop-context">
          <span className={`chip phase-${drop.phase}`}>{phaseLabel(drop.phase)}</span>
          <dl className="drop-meta">
          <div><dt>Drop ID</dt><dd className="mono wrap">{drop.drop_id}</dd></div>
          <div><dt>Opens (local)</dt><dd><time className="num" dateTime={drop.opens_at}>{clock(drop.opens_at)}</time></dd></div>
          <div><dt>Hold TTL</dt><dd className="num">{drop.hold_ttl_seconds} s</dd></div>
          </dl>
        </div>
      </div>
      <dl className="kpis" aria-label="Drop status metrics">
        {items.map((item) => (
          <div key={item.label} className="kpi">
            <dt>{item.label}</dt>
            <dd>
              <span className="num">{item.value}</span> <span className="muted small">{item.unit}</span>
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

export function LoadingBoard({ message }: { message: string }) {
  return (
    <section className="panel loading-panel">
      <p className="muted" role="status">{message}</p>
      <div className="skeleton-grid" aria-busy="true" aria-hidden="true">
        <span className="skeleton-card" />
        <span className="skeleton-card" />
        <span className="skeleton-card" />
      </div>
      <span className="skeleton-bar" aria-hidden="true" />
    </section>
  );
}

export function EmptyDrops({ retry }: { retry: () => void }) {
  return (
    <section className="panel empty-state" aria-labelledby="empty-drops-title">
      <h2 id="empty-drops-title">No drops yet</h2>
      <p>Create one through the API, or run the seeded demo to watch a drop sell out with simulated customers.</p>
      <pre className="mono">scripts/demo.ps1</pre>
      <button type="button" className="secondary" onClick={retry}>
        Check again
      </button>
    </section>
  );
}

export function Problem({ error, retry, retrying = false }: { error: Error; retry: () => void; retrying?: boolean }) {
  const unreachable = error instanceof ApiError && error.status === 0;
  const unauthorized = error instanceof ApiError && error.status === 401;
  return (
    <div className="panel problem" role="alert">
      <h2>{unreachable ? "The service is not reachable" : unauthorized ? "The operator key was refused" : "Something went wrong"}</h2>
      <p>
        {unreachable && "Start the service and the dashboard together with scripts/demo.ps1, or point DROPQUEUE_URL at a running service."}
        {unauthorized && "Enter the service operator key above. In development, set OPERATOR_API_KEY on the dashboard proxy."}
        {!unreachable && !unauthorized && `The API answered ${error.message}.`}
      </p>
      <button type="button" className="primary" aria-disabled={retrying} onClick={retrying ? undefined : retry}>
        {retrying ? "Retrying..." : "Try again"}
      </button>
    </div>
  );
}

function DropOperations({ board, now, inventory, demoProof }: {
  board: Board;
  now: number;
  inventory: Omit<Parameters<typeof Inventory>[0], "drop">;
  demoProof?: Proof;
}) {
  const sheet = useRef<HTMLDialogElement>(null);
  const [proofOpen, setProofOpen] = useState(false);
  const showProof = () => {
    sheet.current?.showModal();
    setProofOpen(true);
  };

  return (
    <>
      <Kpis board={board} onProof={showProof} />
      <div className="operations">
        <Queue entries={board.entries} now={now} />
        <aside className="operations-rail" aria-label="Drop activity and inventory">
          <EventStream drop={board.drop} receivedAt={inventory.receivedAt} auditReceivedAt={inventory.auditReceivedAt} />
          <Inventory drop={board.drop} {...inventory} />
        </aside>
      </div>
      <dialog ref={sheet} className="proof-sheet" aria-labelledby="lottery-title" onClose={() => setProofOpen(false)}>
        <div className="sheet-inner">
          <form method="dialog" className="sheet-actions">
            <button type="submit" className="secondary" autoFocus>Close proof</button>
          </form>
          <Lottery drop={board.drop} demoProof={demoProof} showReplay={proofOpen} />
        </div>
      </dialog>
    </>
  );
}

function DemoLive() {
  const demo = usePolling(() => createDemo(Date.now()), "local-demo", 3600000);
  if (demo.error) return <Problem error={demo.error} retry={demo.retry} />;
  if (!demo.data) return <LoadingBoard message="Preparing simulated demo data..." />;
  const { board, audit, proof, now, receivedAt } = demo.data;
  return (
    <>
      <div className="toolbar">
        <span className="chip chip-simulated" role="status">simulated demo data</span>
        <span className="small muted">Paused snapshot. Hold deadlines stay fixed for the walkthrough.</span>
      </div>
      <DropOperations
        board={board}
        now={now}
        inventory={{ audit, receivedAt, auditReceivedAt: receivedAt, source: "Simulated demo board", simulated: true }}
        demoProof={proof}
      />
    </>
  );
}

function Live() {
  const demo = typeof window !== "undefined" && new URLSearchParams(window.location.search).get("demo") === "1";
  const [session, change] = useState(0);
  if (demo) return <DemoLive />;
  return <>
    <div className="toolbar">
      <a href="?drop=">Customer waiting room</a>
      {!import.meta.env.DEV && <form className="access" onSubmit={event => {
        event.preventDefault();
        setOperator(String(new FormData(event.currentTarget).get("key") ?? ""));
        event.currentTarget.reset();
        change(value => value + 1);
      }}>
        <label>Operator key <input name="key" type="password" required autoComplete="off" /></label>
        <button className="primary">Connect</button>
        <button type="button" disabled={!connected()} onClick={() => { setOperator(""); change(value => value + 1); }}>Disconnect</button>
      </form>}
    </div>
    {import.meta.env.DEV || connected() ? <ServiceLive key={session} /> : <p role="status">Connect to view live inventory, queue and audit results.</p>}
  </>;
}

function ServiceLive() {
  const now = useNow(1000);
  const drops = usePolling(listDrops, "drops", 5000);
  const [chosen, setChosen] = useState<string | null>(null);
  const active = chosen ?? drops.data?.drops[0]?.drop_id ?? null;
  const board = usePolling(active ? () => readBoard(active) : null, `board:${active}`, 2000);
  const audit = usePolling(active ? () => readAudit(active) : null, `audit:${active}`, 2000);
  const dropPicker = useRef<HTMLSelectElement>(null);
  const retrying = useRef<"list" | "board" | null>(null);

  useEffect(() => {
    if (chosen && drops.data && !drops.data.drops.some((item) => item.drop_id === chosen)) setChosen(null);
  }, [chosen, drops.data]);

  useEffect(() => {
    if (!retrying.current || !(retrying.current === "list" ? drops.data : board.data)) return;
    retrying.current = null;
    if (document.activeElement === document.body) {
      (dropPicker.current ?? document.getElementById("panel-live"))?.focus();
    }
  }, [board.data, drops.data]);

  if (drops.error && !drops.data) {

    return <Problem error={drops.error} retrying={drops.loading} retry={() => {
      retrying.current = "list";
      drops.retry();
    }} />;
  }
  if (drops.loading) return <LoadingBoard message="Loading drops..." />;
  if (drops.data && drops.data.drops.length === 0) {
    return <EmptyDrops retry={drops.retry} />;
  }
  return (
    <>
      <div className="toolbar">
        <div className="drop-picker">
          <label htmlFor="drop-select">Drop</label>
          <select ref={dropPicker} id="drop-select" value={active ?? ""} onChange={(event) => {
            retrying.current = null;
            setChosen(event.target.value);
          }}>
            {drops.data?.drops.map((item) => (
              <option key={item.drop_id} value={item.drop_id}>
                {item.name}
              </option>
            ))}
          </select>
        </div>
        <span className={board.error ? "chip chip-bad" : board.data ? "chip chip-live" : "chip chip-muted"} role="status">
          {board.error ? "Connection lost, retrying" : board.data ? "Measured live, refreshing every 2 s" : "Connecting to board"}
        </span>
        {active && <a href={"?drop=" + encodeURIComponent(active)}>Open customer link</a>}
        {drops.error && <span className="chip chip-bad" role="status">Drop list is stale. Retrying automatically.</span>}
      </div>
      {board.loading && !board.error && !board.data && <LoadingBoard message="Loading drop board..." />}
      {board.error && !board.data && <Problem error={board.error} retrying={board.loading} retry={() => {
        retrying.current = "board";
        board.retry();
      }} />}
      {board.data && (
        <DropOperations
          key={board.data.drop.drop_id}
          board={board.data}
          now={now}
          inventory={{
            audit: audit.data,
            auditError: audit.error,
            receivedAt: board.receivedAt,
            auditReceivedAt: audit.receivedAt,
            boardError: board.error,
          }}
        />
      )}
    </>
  );
}

export interface AppProps {
  initialTab?: Tab;
}

export function App({ initialTab }: AppProps = {}) {
  const [tab, setTab] = useState<Tab>(() => initialTab ?? readInitialTab());
  const tabRefs = useRef<Record<Tab, HTMLButtonElement | null>>({ live: null, results: null });

  const handleTabKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    const next = nextTabForKey(tab, event.key);
    if (!next) return;
    event.preventDefault();
    setTab(next);
    tabRefs.current[next]?.focus();
  };

  return (
    <>
      <a className="skip-link" href="#main-content">
        Skip to content
      </a>
      <header className="top">
        <div className="top-inner">
          <div className="brand">
            <Logo />
            <div>
              <h1>DropQueue</h1>
              <p className="muted small">Operator dashboard</p>
            </div>
          </div>
          <div className="top-controls">
            <div className="tabs" role="tablist" aria-label="Dashboard views">
              {TABS.map((item) => {
                const selected = tab === item.id;
                return (
                  <button
                    key={item.id}
                    ref={(node) => {
                      tabRefs.current[item.id] = node;
                    }}
                    id={`tab-${item.id}`}
                    type="button"
                    role="tab"
                    className={selected ? "tab on" : "tab"}
                    aria-selected={selected}
                    aria-controls={`panel-${item.id}`}
                    tabIndex={selected ? 0 : -1}
                    onClick={() => setTab(item.id)}
                    onKeyDown={handleTabKeyDown}
                  >
                    {item.label}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </header>
      <main id="main-content" tabIndex={-1}>
        {TABS.map((item) => (
          <div key={item.id} id={`panel-${item.id}`} className="tab-panel" role="tabpanel" aria-labelledby={`tab-${item.id}`} hidden={item.id !== tab} tabIndex={0}>
            {item.id === tab && (tab === "live" ? (
              <>
                <div className="view-heading"><h2>Drop operations</h2></div>
                <Live />
              </>
            ) : <Results />)}
          </div>
        ))}
      </main>
    </>
  );
}
