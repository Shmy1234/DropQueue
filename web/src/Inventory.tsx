import { clock, percent } from "./format";
import type { Audit, DropStatus } from "./types";

export function Inventory({ drop, audit, auditError, receivedAt, auditReceivedAt, boardError, source = "Service board", simulated = false }: {
  drop: DropStatus;
  audit: Audit | null;
  auditError?: Error | null;
  receivedAt?: string | null;
  auditReceivedAt?: string | null;
  boardError?: Error | null;
  source?: string;
  simulated?: boolean;
}) {
  const total = Math.max(drop.units_total, 1);
  const parts = [
    { key: "confirmed", label: "Confirmed", value: drop.units_confirmed },
    { key: "held", label: "Held", value: drop.units_held },
    { key: "available", label: "Available", value: drop.units_available },
  ];
  return (
    <section className="panel inventory-panel" aria-labelledby="inventory-title">
      <div className="panel-head">
        <h2 id="inventory-title">Inventory</h2>
        <p className="small muted inventory-source">
          {source}
          {receivedAt && <> · Received <time dateTime={receivedAt}>{clock(receivedAt)}</time> local</>}
          {boardError && <> · <span className="bad-text">Stale, retrying</span></>}
        </p>
      </div>
      <dl className="ledger">
        {[...parts].reverse().map((part) => (
          <div key={part.key}>
            <dt><span className={`swatch seg-${part.key}`} aria-hidden="true" />{part.label}</dt>
            <dd><strong className="num">{part.value}</strong><span className="muted small num">{percent(part.value / total)}</span></dd>
          </div>
        ))}
        <div><dt>Total inventory</dt><dd><strong className="num">{drop.units_total}</strong><span className="muted small">units</span></dd></div>
      </dl>
      <div className="stack-bar" role="img" aria-label={parts.map((part) => `${part.value} units ${part.label.toLowerCase()}`).join(", ")}>
        {parts.map((part) => (
          <span key={part.key} className={`seg seg-${part.key}`} style={{ width: `${(part.value / total) * 100}%` }} />
        ))}
      </div>
      <div className="audit-line">
        <span className="eyebrow">{simulated ? "Simulated inventory audit" : "Inventory audit"}</span>
        {auditError ? (
          <span className="chip chip-bad" role="status">{audit ? "Audit refresh failed. Last available audit shown." : "Audit unavailable."} Retrying automatically.</span>
        ) : null}
        {(audit || !auditError) && <AuditChip audit={audit} />}
        {audit && auditReceivedAt && (
          <span className="small muted">
            Audit received <time dateTime={auditReceivedAt}>{clock(auditReceivedAt)}</time> local
          </span>
        )}
      </div>
      {audit && audit.violations.length > 0 && (
        <ul className="violation-list" role="alert" aria-label="Audit violations">
          {audit.violations.map((item) => (
            <li key={item} className="bad-text small">
              {item}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export function AuditChip({ audit }: { audit: Audit | null }) {
  if (!audit) return <span className="chip chip-muted" role="status">Audit pending</span>;
  const clean = audit.violations.length === 0;
  const oversold = Math.max(0, audit.confirmed + audit.held - audit.units_total);
  return (
    <span className={clean ? "chip chip-ok" : "chip chip-bad"} role="status">
      <span>{clean ? `Oversell = ${oversold} units. Audit clean` : `${audit.violations.length} audit violations`}</span>
      <span className="muted">{audit.late_payments} late payments flagged for refund</span>
    </span>
  );
}
