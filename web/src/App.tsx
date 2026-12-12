import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { ApiError, listDrops, readAudit, readBoard } from "./api";
import { createDemo } from "./demo";
import { clock, money, percent } from "./format";
import { useNow, usePolling } from "./hooks";
import { Inventory } from "./Inventory";
import { Lottery } from "./Lottery";
import { Queue } from "./Queue";
import { Results } from "./Results";
import { TABS, nextTabForKey, readInitialTab, type Tab } from "./tabs";
import { applyTheme, nextTheme, readInitialTheme, themeToggleLabel, type Theme } from "./theme";
import type { Board } from "./types";

function Logo() {
  return (
    <svg width="28" height="28" viewBox="0 0 32 32" aria-hidden="true">
      <rect width="32" height="32" rx="7" fill="var(--brand)" />
      <path d="M7 11h18v3a2 2 0 0 0 0 4v3H7v-3a2 2 0 0 0 0-4zM18 11v3m0 4v3" fill="none" stroke="var(--on-brand)" strokeWidth="1.5" />
    </svg>
  );
}

function ThemeIcon({ theme }: { theme: Theme }) {
  if (theme === "dark") {
    return (
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
        <circle cx="12" cy="12" r="4" />
        <path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32l1.41 1.41M2 12h2m16 0h2M4.93 19.07l1.41-1.41m11.32-11.32l1.41-1.41" />
      </svg>
    );
  }
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
      <path d="M21 12.79A9 9 0 1111.21 3a7 7 0 009.79 9.79z" />
    </svg>
  );
}

export function phaseLabel(phase: Board["drop"]["phase"]): string {
  if (phase === "sold_out") return "Sold out";
  if (phase === "fifo") return "FIFO queue";
  if (phase === "lottery") return "Lottery window";
  return "Scheduled";
}

export function Kpis({ board }: { board: Board }) {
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
          <span className={`chip phase-${drop.phase}`}>{phaseLabel(drop.phase)}</span>
        </div>
        <dl className="drop-meta">
          <div><dt>Drop ID</dt><dd className="mono wrap">{drop.drop_id}</dd></div>
          <div><dt>Opens (local)</dt><dd><time className="num" dateTime={drop.opens_at}>{clock(drop.opens_at)}</time></dd></div>
          <div><dt>Hold TTL</dt><dd className="num">{drop.hold_ttl_seconds} s</dd></div>
        </dl>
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
        {unauthorized && "Start the dashboard with OPERATOR_API_KEY set to the service's operator key."}
        {!unreachable && !unauthorized && `The API answered ${error.message}.`}
      </p>
      <button type="button" className="primary" aria-disabled={retrying} onClick={retrying ? undefined : retry}>
        {retrying ? "Retrying..." : "Try again"}
      </button>
    </div>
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
        <span className="chip chip-muted" role="status">simulated demo data</span>
        <span className="small muted">Paused snapshot. Hold deadlines stay fixed for the walkthrough.</span>
      </div>
      <Kpis board={board} />
      <Inventory drop={board.drop} audit={audit} receivedAt={receivedAt} auditReceivedAt={receivedAt} source="Simulated demo board" />
      <Queue entries={board.entries} now={now} />
      <Lottery drop={board.drop} demoProof={proof} />
    </>
  );
}

function Live() {
  const demo = typeof window !== "undefined" && new URLSearchParams(window.location.search).get("demo") === "1";
  return demo ? <DemoLive /> : <ServiceLive />;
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
    if (drops.error instanceof ApiError && (drops.error.status === 0 || drops.error.status >= 500)) return <DemoLive />;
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
          {board.error ? "Connection lost, retrying" : board.data ? "Live, refreshing every 2 s" : "Connecting to board"}
        </span>
        {drops.error && <span className="chip chip-bad" role="status">Drop list is stale. Retrying automatically.</span>}
      </div>
      {board.loading && !board.error && !board.data && <LoadingBoard message="Loading drop board..." />}
      {board.error && !board.data && <Problem error={board.error} retrying={board.loading} retry={() => {
        retrying.current = "board";
        board.retry();
      }} />}
      {board.data && (
        <>
          <Kpis board={board.data} />
          <Inventory
            drop={board.data.drop}
            audit={audit.data}
            auditError={audit.error}
            receivedAt={board.receivedAt}
            auditReceivedAt={audit.receivedAt}
            boardError={board.error}
          />
          <Queue entries={board.data.entries} now={now} />
          <Lottery drop={board.data.drop} />
        </>
      )}
    </>
  );
}

export interface AppProps {
  initialTab?: Tab;
  initialTheme?: Theme;
}

export function App({ initialTab, initialTheme }: AppProps = {}) {
  const [tab, setTab] = useState<Tab>(() => initialTab ?? readInitialTab());
  const [theme, setTheme] = useState<Theme>(() => initialTheme ?? readInitialTheme());
  const tabRefs = useRef<Record<Tab, HTMLButtonElement | null>>({ live: null, results: null });

  useEffect(() => {
    applyTheme(theme);
  }, [theme]);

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
            <button
              type="button"
              className="theme-toggle"
              aria-label={themeToggleLabel(theme)}
              aria-pressed={theme === "light"}
              onClick={() => setTheme((current) => nextTheme(current))}
            >
              <ThemeIcon theme={theme} />
              <span>{theme === "dark" ? "Light" : "Dark"}</span>
            </button>
          </div>
        </div>
      </header>
      <main id="main-content" tabIndex={-1}>
        {TABS.map((item) => (
          <div key={item.id} id={`panel-${item.id}`} className="tab-panel" role="tabpanel" aria-labelledby={`tab-${item.id}`} hidden={item.id !== tab} tabIndex={0}>
            {item.id === tab && (tab === "live" ? <Live /> : <Results />)}
          </div>
        ))}
      </main>
    </>
  );
}
