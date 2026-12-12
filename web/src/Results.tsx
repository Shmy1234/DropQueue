import { useCallback, useEffect, useRef, useState } from "react";
import { readReport } from "./api";
import { percent, signedPoints } from "./format";
import type { FairnessReport, FaultsReport, LoadReport, ReportEnvelope, Shares } from "./types";

function Provenance({ report }: { report: ReportEnvelope }) {
  return (
    <p className="muted small provenance">
      <span className={`chip chip-${report.label}`}>{report.label}</span>
      <span>
        commit <span className="mono">{report.git_commit.slice(0, 8)}</span>, {report.machine}
        {report.seeds.length > 0 ? `, ${report.seeds.length} seeds` : ""}
      </span>
    </p>
  );
}

function Missing({ name, command }: { name: string; command: string }) {
  return (
    <p className="empty wrap">
      No {name} report yet. Generate it with <code className="wrap">{command}</code>.
    </p>
  );
}

export function FaultsCard({ report }: { report: FaultsReport | null }) {
  if (!report) return <Missing name="fault run" command="scripts/demo.ps1 -Seeds 200" />;
  const total = Object.values(report.violations).reduce((sum, value) => sum + value, 0);
  return (
    <>
      <p className={total === 0 ? "headline ok-text" : "headline bad-text"}>
        {total === 0 ? "No oversell, double confirmation or lost confirmation" : `${total} violations found`} across <span className="num">{report.runs}</span> seeded runs
      </p>
      <div className="two">
        <div className="mini-table-wrap">
          <table>
            <caption>Faults injected (count)</caption>
            <tbody>
              {Object.entries(report.injected).map(([name, value]) => (
                <tr key={name}>
                  <th scope="row">{name.replaceAll("_", " ")}</th>
                  <td className="num">{value}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div className="mini-table-wrap">
          <table>
            <caption>Violations (count)</caption>
            <tbody>
              {Object.entries(report.violations).map(([name, value]) => (
                <tr key={name}>
                  <th scope="row">{name.replaceAll("_", " ")}</th>
                  <td className="num">{value}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
      <p className="small">
        Recovery after kill: p50 <b className="num">{report.recovery_ms.p50} ms</b>, p95 <b className="num">{report.recovery_ms.p95} ms</b>.
        {report.violation_rate_95_upper_bound !== undefined && ` Zero violations bound the per-run rate below ${percent(report.violation_rate_95_upper_bound)} at 95% confidence; it is not a proof.`}
      </p>
      <Provenance report={report} />
    </>
  );
}

export function LoadCard({ report }: { report: LoadReport | null }) {
  if (!report) return <Missing name="load" command="dropqueue-harness load --customers 500 --units 50 --concurrency 32" />;
  const latency = report.latency_ms.hold;
  return (
    <>
      <p className="headline">
        <span className="num">{report.goodput_units_per_second.toFixed(1)}</span> confirmed units per second, <span className="num">{report.confirmed_units}</span> of <span className="num">{report.units}</span> units sold
      </p>
      <div className="mini-table-wrap">
        <table>
          <caption>Hold latency (milliseconds), {report.customers} customers at concurrency {report.concurrency}</caption>
          <thead>
            <tr>
              <th scope="col" className="num">p50</th>
              <th scope="col" className="num">p95</th>
              <th scope="col" className="num">p99</th>
              <th scope="col" className="num">errors</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td className="num">{latency.p50.toFixed(1)}</td>
              <td className="num">{latency.p95.toFixed(1)}</td>
              <td className="num">{latency.p99.toFixed(1)}</td>
              <td className="num">{report.errors}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p className="small muted">Service, harness and PostgreSQL share one machine.</p>
      <Provenance report={report} />
    </>
  );
}

const GROUPS: (keyof Shares)[] = ["fast", "medium", "slow"];
const LATENCY: Record<keyof Shares, string> = { fast: "10 ms", medium: "60 ms", slow: "250 ms" };

function ShareBars({
  title,
  tone,
  shares,
  population,
}: {
  title: string;
  tone: "skew" | "fair";
  shares: Shares;
  population: Shares;
}) {
  return (
    <figure className="bars">
      <figcaption><span className={`series-key bar-fill-${tone}`} aria-hidden="true" />{title}</figcaption>
      <div className="bar-row scale-row" aria-hidden="true">
        <span>Latency group</span>
        <span className="bar-scale"><span>0%</span><span>50%</span><span>100%</span></span>
        <span>Win share</span>
      </div>
      {GROUPS.map((group) => {
        const share = shares[group];
        const target = population[group];
        const delta = share - target;
        const pct = Math.round(share * 1000) / 10;
        return (
          <div className="bar-row" key={group}>
            <span className="bar-label">
              {group} <span className="muted">({LATENCY[group]})</span>
            </span>
            <span
              className="bar-track"
              role="meter"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={pct}
              aria-label={`${title}, ${group} group (${LATENCY[group]}): ${percent(share)} of units won versus ${percent(target)} arrival share (${signedPoints(delta)})`}
            >
              <span className={`bar-fill bar-fill-${tone}`} style={{ width: `${Math.min(100, share * 100)}%` }} />
              <span className="bar-mark" style={{ left: `${Math.min(100, target * 100)}%` }} />
            </span>
            <span className="bar-numbers">
              <span className="num bar-value">{percent(share)}</span>
              <span className="num muted small bar-delta">{signedPoints(delta)}</span>
            </span>
          </div>
        );
      })}
    </figure>
  );
}

export function FairnessCard({ report }: { report: FairnessReport | null }) {
  if (!report) {
    return (
      <Missing
        name="fairness"
        command="cargo run --bin dropqueue-harness -- fairness --seeds 1-30 --customers 2000 --units 200 --report web/public/data/fairness.json"
      />
    );
  }
  const fifoFast = report.win_share.fifo.fast;
  const lotteryFast = report.win_share.lottery.fast;
  const arrivalFast = report.population_share.fast;
  const maxLotteryDrift = Math.max(...GROUPS.map((group) => Math.abs(report.win_share.lottery[group] - report.population_share[group])));
  return (
    <>
      <p className="headline">
        Across <span className="num">{report.seeds.length}</span> seeds, <span className="num">{report.customers.toLocaleString("en-US")}</span> simulated customers competed for <span className="num">{report.units}</span> units per seed. The bars show each latency group’s share of units won.
      </p>
      <dl className="fairness-summary" aria-label="Fairness summary metrics">
        <div className="fairness-stat">
          <dt>Fast group · FIFO</dt>
          <dd><strong className="num">{percent(fifoFast)}</strong><span className="muted small num">{signedPoints(fifoFast - arrivalFast)} vs arrivals</span></dd>
        </div>
        <div className="fairness-stat">
          <dt>Fast group · Lottery</dt>
          <dd><strong className="num">{percent(lotteryFast)}</strong><span className="muted small num">{signedPoints(lotteryFast - arrivalFast)} vs arrivals</span></dd>
        </div>
        <div className="fairness-stat">
          <dt>Max lottery drift</dt>
          <dd><strong className="num">{percent(maxLotteryDrift)}</strong><span className="muted small">across {GROUPS.length} latency groups</span></dd>
        </div>
      </dl>
      <div className="two fairness-comparison">
        <ShareBars title="First come first served" tone="skew" shares={report.win_share.fifo} population={report.population_share} />
        <ShareBars title="Lottery window" tone="fair" shares={report.win_share.lottery} population={report.population_share} />
      </div>
      <p className="small muted bar-legend">
        <span className="mark-sample" aria-hidden="true" /> Vertical tick = arrival population share ({percent(arrivalFast)} fast, {percent(report.population_share.medium)} medium, {percent(report.population_share.slow)} slow)
      </p>
      <Provenance report={report} />
    </>
  );
}

export interface ResultsViewProps {
  faults: FaultsReport | null;
  load: LoadReport | null;
  fairness: FairnessReport | null;
  ready: boolean;
  onRefresh?: () => void;
  failedReports?: string[];
}

export function ResultsView({ faults, load, fairness, ready, onRefresh, failedReports = [] }: ResultsViewProps) {
  return (
    <>
      <div className="view-heading">
        <div>
          <h2>Harness results</h2>
          <p className="muted">Compare queue admission policies and inspect recorded service runs.</p>
        </div>
        {onRefresh && (
          <button type="button" className="secondary" aria-disabled={!ready} onClick={ready ? onRefresh : undefined}>
            {ready ? "Reload reports" : "Loading reports…"}
          </button>
        )}
      </div>
      {!ready && <p className="sr-only" role="status">Loading harness reports...</p>}
      {ready && failedReports.length > 0 && (
        <p className="panel problem report-error" role="alert">
          Could not load {failedReports.join(", ")}. Reload reports to try again. Any previous results are still shown.
        </p>
      )}
      {!ready && !fairness && !faults && !load ? (
        <section className="panel loading-panel" aria-busy="true">
          <p className="muted">Loading harness reports...</p>
          <div className="skeleton-grid" aria-hidden="true"><span className="skeleton-card" /><span className="skeleton-card" /></div>
        </section>
      ) : <div className="results" aria-busy={!ready}>
        <section className="panel fairness-panel wide" aria-labelledby="fair-title">
          <div className="panel-head">
            <h3 id="fair-title">Fairness: latency advantage</h3>
            {fairness && <span className={`chip chip-${fairness.label}`}>{fairness.label}</span>}
          </div>
          {fairness || !failedReports.includes("fairness") ? <FairnessCard report={fairness} /> : <p className="empty">Fairness report unavailable.</p>}
        </section>
        <section className="panel" aria-labelledby="faults-title">
          <div className="panel-head">
            <h3 id="faults-title">Correctness under injected faults</h3>
            {faults ? <span className={`chip chip-${faults.label}`}>{faults.label}</span> : <span className="chip chip-muted">Requires PostgreSQL</span>}
          </div>
          {faults || !failedReports.includes("faults") ? <FaultsCard report={faults} /> : <p className="empty">Fault report unavailable.</p>}
        </section>
        <section className="panel" aria-labelledby="load-title">
          <div className="panel-head">
            <h3 id="load-title">Load smoke test</h3>
            {load ? <span className={`chip chip-${load.label}`}>{load.label}</span> : <span className="chip chip-muted">Requires PostgreSQL</span>}
          </div>
          {load || !failedReports.includes("load") ? <LoadCard report={load} /> : <p className="empty">Load report unavailable.</p>}
        </section>
      </div>}
    </>
  );
}

export function Results() {
  const [faults, setFaults] = useState<FaultsReport | null>(null);
  const [load, setLoad] = useState<LoadReport | null>(null);
  const [fairness, setFairness] = useState<FairnessReport | null>(null);
  const [ready, setReady] = useState(false);
  const [failedReports, setFailedReports] = useState<string[]>([]);
  const latestRequest = useRef(0);
  const mounted = useRef(true);

  const fetchReports = useCallback(() => {
    const requestId = latestRequest.current + 1;
    latestRequest.current = requestId;
    setReady(false);
    void Promise.allSettled([
      readReport<FaultsReport>("faults"),
      readReport<LoadReport>("load"),
      readReport<FairnessReport>("fairness"),
    ]).then(([a, b, c]) => {
      if (!mounted.current || latestRequest.current !== requestId) return;
      if (a.status === "fulfilled") setFaults(a.value);
      if (b.status === "fulfilled") setLoad(b.value);
      if (c.status === "fulfilled") setFairness(c.value);
      setFailedReports([
        ...(a.status === "rejected" ? ["faults"] : []),
        ...(b.status === "rejected" ? ["load"] : []),
        ...(c.status === "rejected" ? ["fairness"] : []),
      ]);
      setReady(true);
    });
  }, []);

  useEffect(() => {
    mounted.current = true;
    fetchReports();
    return () => {
      mounted.current = false;
    };
  }, [fetchReports]);

  return <ResultsView faults={faults} load={load} fairness={fairness} ready={ready} onRefresh={fetchReports} failedReports={failedReports} />;
}
