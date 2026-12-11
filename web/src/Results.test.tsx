import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { FairnessCard, FaultsCard, LoadCard, ResultsView } from "./Results";
import type { FairnessReport, FaultsReport, LoadReport } from "./types";

const FAIRNESS_REPORT: FairnessReport = {
  kind: "fairness",
  label: "simulated",
  git_commit: "e25977754dce4e9e45bb79d858d8f4ceabd604e1",
  machine: "windows x86_64, 16 logical CPUs",
  seeds: Array.from({ length: 30 }, (_, index) => index + 1),
  customers: 2000,
  units: 200,
  population_share: { fast: 0.3335, medium: 0.3335, slow: 0.333 },
  win_share: {
    fifo: { fast: 0.913, medium: 0.087, slow: 0.0 },
    lottery: { fast: 0.3328333333333333, medium: 0.329, slow: 0.3381666666666667 },
  },
};

const FAULTS_REPORT: FaultsReport = {
  kind: "faults",
  label: "measured",
  git_commit: "e25977754dce4e9e45bb79d858d8f4ceabd604e1",
  machine: "linux x86_64, 4 logical CPUs",
  seeds: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
  runs: 10,
  injected: { kills: 20, duplicate_deliveries: 45, delayed_webhooks: 90, late_webhooks: 9 },
  violations: { oversell: 0, double_confirmation: 0, idempotency_mismatch: 0, lost_confirmation: 0 },
  recovery_ms: { p50: 42, p95: 95 },
  violation_rate_95_upper_bound: 0.3,
};

const LOAD_REPORT: LoadReport = {
  kind: "load",
  label: "measured",
  git_commit: "e25977754dce4e9e45bb79d858d8f4ceabd604e1",
  machine: "linux x86_64, 4 logical CPUs",
  seeds: [],
  customers: 300,
  units: 30,
  concurrency: 32,
  confirmed_units: 30,
  goodput_units_per_second: 18.4,
  elapsed_seconds: 1.63,
  latency_ms: { hold: { p50: 12.4, p95: 28.9, p99: 41.2 } },
  errors: 0,
  violations: { oversell: 0, double_confirmation: 0, idempotency_mismatch: 0, lost_confirmation: 0 },
};

describe("Results cards and fairness visualization", () => {
  it("renders fairness comparison metrics, accessible meters, and simulated provenance", () => {
    const html = renderToStaticMarkup(<FairnessCard report={FAIRNESS_REPORT} />);
    expect(html).toContain("91.3%");
    expect(html).toContain("33.3%");
    expect(html).toContain("+58.0 pp");
    expect(html).toContain("-0.1 pp");
    expect(html).toContain("First come first served");
    expect(html).toContain("Lottery window");
    expect(html).toContain('role="meter"');
    expect(html).toContain('aria-valuenow="91.3"');
    expect(html).toContain("simulated");
    expect(html).toContain("30 seeds");
    expect(html).toContain("e2597775");
  });

  it("renders fault and load cards with measured provenance and missing-report fallbacks", () => {
    const faultsHtml = renderToStaticMarkup(<FaultsCard report={FAULTS_REPORT} />);
    expect(faultsHtml).toContain("No oversell, double confirmation or lost confirmation");
    expect(faultsHtml).toContain("42 ms");
    expect(faultsHtml).toContain("30.0%");
    expect(faultsHtml).toContain("measured");

    const loadHtml = renderToStaticMarkup(<LoadCard report={LOAD_REPORT} />);
    expect(loadHtml).toContain("18.4");
    expect(loadHtml).toContain("12.4");
    expect(loadHtml).toContain("41.2");

    expect(renderToStaticMarkup(<FaultsCard report={null} />)).toContain("No fault run report yet");
    expect(renderToStaticMarkup(<LoadCard report={null} />)).toContain("No load report yet");
    expect(renderToStaticMarkup(<FairnessCard report={null} />)).toContain("No fairness report yet");
  });

  it("renders loading state and partial results layout when DB reports are absent", () => {
    const loadingHtml = renderToStaticMarkup(
      <ResultsView faults={null} load={null} fairness={null} ready={false} />,
    );
    expect(loadingHtml).toContain('aria-busy="true"');
    expect(loadingHtml).toContain("Loading harness reports...");

    const partialHtml = renderToStaticMarkup(
      <ResultsView
        faults={null}
        load={null}
        fairness={FAIRNESS_REPORT}
        ready={true}
        onRefresh={() => undefined}
      />,
    );
    expect(partialHtml).toContain("Reload reports");
    expect(partialHtml).toContain("Requires PostgreSQL");
    expect(partialHtml).toContain("Fairness: latency advantage");
    expect(partialHtml).toContain("91.3%");

    const errorHtml = renderToStaticMarkup(
      <ResultsView
        faults={null}
        load={null}
        fairness={FAIRNESS_REPORT}
        ready={true}
        failedReports={["fairness"]}
        onRefresh={() => undefined}
      />,
    );
    expect(errorHtml).toContain('role="alert"');
    expect(errorHtml).toContain("Could not load fairness");
    expect(errorHtml).toContain("91.3%");
  });
});
