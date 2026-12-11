export type Phase = "scheduled" | "lottery" | "fifo" | "sold_out";

export interface DropStatus {
  drop_id: string;
  name: string;
  units: number;
  unit_price_minor: number;
  currency: string;
  opens_at: string;
  window_closes_at: string;
  hold_ttl_seconds: number;
  seed_commitment: string;
  seed: string | null;
  phase: Phase;
  units_total: number;
  units_available: number;
  units_held: number;
  units_confirmed: number;
  entries: number;
  admission_frontier: number;
}

export interface BoardEntry {
  customer_ref: string;
  arrival: "lottery" | "fifo";
  position: number | null;
  status: "waiting" | "admitted" | "holding" | "purchased" | "ended" | "sold_out";
  hold_state: string | null;
  quantity: number | null;
  expires_at: string | null;
}

export interface Board {
  drop: DropStatus;
  entries: BoardEntry[];
}

export interface Audit {
  drop_id: string;
  units_total: number;
  available: number;
  held: number;
  confirmed: number;
  late_payments: number;
  violations: string[];
}

export interface ProofLine {
  position: number;
  entry_id: string;
  ticket: string;
}

export interface Proof {
  seed: string;
  seed_commitment: string;
  lottery: ProofLine[];
}

export interface DropSummary {
  drop_id: string;
  name: string;
}

export interface ReportEnvelope {
  kind: string;
  label: "measured" | "simulated" | "modeled" | "estimated";
  git_commit: string;
  machine: string;
  seeds: number[];
}

export interface FaultsReport extends ReportEnvelope {
  runs: number;
  injected: Record<string, number>;
  violations: Record<string, number>;
  recovery_ms: { p50: number; p95: number };
  violation_rate_95_upper_bound?: number;
}

export interface LoadReport extends ReportEnvelope {
  customers: number;
  units: number;
  concurrency: number;
  confirmed_units: number;
  goodput_units_per_second: number;
  elapsed_seconds: number;
  latency_ms: { hold: { p50: number; p95: number; p99: number } };
  errors: number;
  violations: Record<string, number>;
}

export type Shares = { fast: number; medium: number; slow: number };

export interface FairnessReport extends ReportEnvelope {
  customers: number;
  units: number;
  population_share: Shares;
  win_share: { fifo: Shares; lottery: Shares };
}
