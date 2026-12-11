import { useEffect, useState } from "react";
import { readReport } from "./api";
import { percent } from "./format";
import type { FairnessReport, FaultsReport, LoadReport, ReportEnvelope, Shares } from "./types";

function Provenance({ report }: { report: ReportEnvelope }) {
  return (
    <p className="muted small">
      <span className={`chip chip-${report.label}`}>{report.label}</span> commit <span className="mono">{report.git_commit.slice(0, 8)}</span>, {report.machine}
    </p>
  );
}

function Missing({ name, command }: { name: string; command: string }) {
  return (
    <p className="empty">
      No {name} report yet. Generate it with <code>{command}</code>.
    </p>
  );
}

function FaultsCard({ report }: { report: FaultsReport | null }) {
  if (!report) return <Missing name="fault run" command="scripts/demo.ps1 -Seeds 200" />;
  const total = Object.values(report.violations).reduce((sum, value) => sum + value, 0);
  return (
    <>
      <p className={total === 0 ? "headline ok-text" : "headline bad-text"}>
        {total === 0 ? "No oversell, double confirmation or lost confirmation" : `${total} violations found`} across <span className="num">{report.runs}</span> seeded runs
      </p>
      <div className="two">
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
      <p className="small">
        Recovery after kill: p50 <b className="num">{report.recovery_ms.p50} ms</b>, p95 <b className="num">{report.recovery_ms.p95} ms</b>.
        {report.violation_rate_95_upper_bound !== undefined && ` Zero violations bound the per-run rate below ${percent(report.violation_rate_95_upper_bound)} at 95% confidence; it is not a proof.`}
      </p>
      <Provenance report={report} />
    </>
  );
}

function LoadCard({ report }: { report: LoadReport | null }) {
  if (!report) return <Missing name="load" command="dropqueue-harness load --customers 500 --units 50 --concurrency 32" />;
  const latency = report.latency_ms.hold;
  return (
    <>
      <p className="headline">
        <span className="num">{report.goodput_units_per_second.toFixed(1)}</span> confirmed units per second, <span className="num">{report.confirmed_units}</span> of <span className="num">{report.units}</span> units sold
      </p>
      <table>
        <caption>Hold latency (milliseconds), {report.customers} customers at concurrency {report.concurrency}</caption>
        <thead>
          <tr>
            <th scope="col">p50</th>
            <th scope="col">p95</th>
            <th scope="col">p99</th>
            <th scope="col">errors</th>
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
      <p className="small muted">Service, harness and PostgreSQL share one machine.</p>
      <Provenance report={report} />
    </>
  );
}

const GROUPS: (keyof Shares)[] = ["fast", "medium", "slow"];
const LATENCY: Record<keyof Shares, string> = { fast: "10 ms", medium: "60 ms", slow: "250 ms" };

function ShareBars({ title, shares, population }: { title: string; shares: Shares; population: Shares }) {
  return (
    <figure className="bars">
      <figcaption>{title}</figcaption>
      {GROUPS.map((group) => (
        <div className="bar-row" key={group}>
          <span className="bar-label">
            {group} <span className="muted">({LATENCY[group]})</span>
          </span>
          <span className="bar-track" role="img" aria-label={`${group} group wins ${percent(shares[group])} of units, ${percent(population[group])} of arrivals`}>
            <span className="bar-fill" style={{ width: `${shares[group] * 100}%` }} />
            <span className="bar-mark" style={{ left: `${population[group] * 100}%` }} />
          </span>
          <span className="num bar-value">{percent(shares[group])}</span>
        </div>
      ))}
    </figure>
  );
}

function FairnessCard({ report }: { report: FairnessReport | null }) {
  if (!report) return <Missing name="fairness" command="dropqueue-harness fairness --seeds 1-30 --customers 2000 --units 200 --report web/public/data/fairness.json" />;
  return (
    <>
      <p className="headline">
        Share of units won by latency group, {report.customers} customers competing for {report.units} units. The tick marks each group's share of arrivals.
      </p>
      <div className="two">
        <ShareBars title="First come first served" shares={report.win_share.fifo} population={report.population_share} />
        <ShareBars title="Lottery window" shares={report.win_share.lottery} population={report.population_share} />
      </div>
      <Provenance report={report} />
    </>
  );
}

export function Results() {
  const [faults, setFaults] = useState<FaultsReport | null>(null);
  const [load, setLoad] = useState<LoadReport | null>(null);
  const [fairness, setFairness] = useState<FairnessReport | null>(null);
  const [ready, setReady] = useState(false);
  useEffect(() => {
    void Promise.all([readReport<FaultsReport>("faults"), readReport<LoadReport>("load"), readReport<FairnessReport>("fairness")]).then(([a, b, c]) => {
      setFaults(a);
      setLoad(b);
      setFairness(c);
      setReady(true);
    });
  }, []);
  if (!ready) return <p className="muted" role="status">Loading harness reports.</p>;
  return (
    <div className="results">
      <section className="panel" aria-labelledby="faults-title">
        <h2 id="faults-title">Correctness under injected faults</h2>
        <FaultsCard report={faults} />
      </section>
      <section className="panel" aria-labelledby="load-title">
        <h2 id="load-title">Load smoke test</h2>
        <LoadCard report={load} />
      </section>
      <section className="panel wide" aria-labelledby="fair-title">
        <h2 id="fair-title">Fairness: latency advantage</h2>
        <FairnessCard report={fairness} />
      </section>
    </div>
  );
}
