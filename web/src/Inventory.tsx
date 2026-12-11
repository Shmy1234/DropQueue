import { percent } from "./format";
import type { Audit, DropStatus } from "./types";

export function Inventory({ drop, audit }: { drop: DropStatus; audit: Audit | null }) {
  const total = Math.max(drop.units_total, 1);
  const parts = [
    { key: "confirmed", label: "Confirmed", value: drop.units_confirmed },
    { key: "held", label: "Held", value: drop.units_held },
    { key: "available", label: "Available", value: drop.units_available },
  ];
  return (
    <section className="panel" aria-labelledby="inventory-title">
      <div className="panel-head">
        <h2 id="inventory-title">Inventory</h2>
        <AuditChip audit={audit} />
      </div>
      <div className="stack-bar" role="img" aria-label={parts.map((part) => `${part.value} units ${part.label.toLowerCase()}`).join(", ")}>
        {parts.map((part) => (
          <span key={part.key} className={`seg seg-${part.key}`} style={{ width: `${(part.value / total) * 100}%` }} />
        ))}
      </div>
      <ul className="legend">
        {parts.map((part) => (
          <li key={part.key}>
            <span className={`swatch seg-${part.key}`} aria-hidden="true" />
            {part.label} <b className="num">{part.value}</b>{" "}
            <span className="muted small num">({percent(part.value / total)})</span>
          </li>
        ))}
        <li>
          Total <b className="num">{drop.units_total}</b> <span className="muted small">units</span>
        </li>
      </ul>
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
