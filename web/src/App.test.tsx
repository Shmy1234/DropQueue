import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { App, EmptyDrops, Kpis, LoadingBoard, Problem, phaseLabel } from "./App";
import { ApiError } from "./api";
import { AuditChip, Inventory } from "./Inventory";
import { Lottery } from "./Lottery";
import { Queue } from "./Queue";
import type { Audit, Board, BoardEntry, DropStatus } from "./types";

const SAMPLE_DROP: DropStatus = {
  drop_id: "drop-001",
  name: "Autumn Edition #42",
  units: 200,
  unit_price_minor: 4900,
  currency: "USD",
  opens_at: "2030-01-01T15:00:00Z",
  window_closes_at: "2030-01-01T15:02:00Z",
  hold_ttl_seconds: 180,
  seed_commitment: "630dcd2966c4336691125448bbb25b4ff412a49c732db2c8abc1b8581bd710dd",
  seed: "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
  phase: "fifo",
  units_total: 200,
  units_available: 40,
  units_held: 30,
  units_confirmed: 130,
  entries: 450,
  admission_frontier: 175,
};

const SAMPLE_ENTRIES: BoardEntry[] = [
  {
    customer_ref: "cust-001",
    arrival: "lottery",
    position: 1,
    status: "purchased",
    hold_state: "confirmed",
    quantity: 2,
    expires_at: null,
  },
  {
    customer_ref: "cust-002",
    arrival: "lottery",
    position: 2,
    status: "holding",
    hold_state: "held",
    quantity: 1,
    expires_at: "2030-01-01T15:05:00Z",
  },
  {
    customer_ref: "cust-003",
    arrival: "fifo",
    position: 180,
    status: "waiting",
    hold_state: null,
    quantity: null,
    expires_at: null,
  },
];

const SAMPLE_BOARD: Board = {
  drop: SAMPLE_DROP,
  entries: SAMPLE_ENTRIES,
};

describe("App shell and live board components", () => {
  it("renders accessible view tabs and skip navigation in the fixed palette", () => {
    const liveHtml = renderToStaticMarkup(<App initialTab="live" />);
    expect(liveHtml).toContain('href="#main-content"');
    expect(liveHtml).toContain('role="tablist"');
    expect(liveHtml).toContain('id="tab-live"');
    expect(liveHtml).toContain('aria-selected="true"');
    expect(liveHtml).toContain('aria-controls="panel-live"');
    expect(liveHtml).toContain('role="tabpanel"');
    expect(liveHtml).not.toContain("theme-toggle");

    const resultsHtml = renderToStaticMarkup(<App initialTab="results" />);
    expect(resultsHtml).toContain('id="panel-results"');
    expect(resultsHtml).toContain('aria-labelledby="tab-results"');
  });

  it("renders drop status banner and KPI metrics for all phases", () => {
    expect(phaseLabel("scheduled")).toBe("Scheduled");
    expect(phaseLabel("lottery")).toBe("Lottery window");
    expect(phaseLabel("fifo")).toBe("FIFO queue");
    expect(phaseLabel("sold_out")).toBe("Sold out");

    const html = renderToStaticMarkup(<Kpis board={SAMPLE_BOARD} />);
    expect(html).toContain("Autumn Edition #42");
    expect(html).toContain("FIFO queue");
    expect(html).toContain("80.0%");
    expect(html).toContain("160/200 units");
    expect(html).toContain("$49.00");
    expect(html).not.toContain("Admission frontier");
  });

  it("renders inventory segments, clean audit status, pending status, and violations", () => {
    const cleanAudit: Audit = {
      drop_id: "drop-001",
      units_total: 200,
      available: 40,
      held: 30,
      confirmed: 130,
      late_payments: 2,
      violations: [],
    };
    const cleanHtml = renderToStaticMarkup(<Inventory drop={SAMPLE_DROP} audit={cleanAudit} />);
    expect(cleanHtml).toContain('role="img"');
    expect(cleanHtml).toContain("130 units confirmed, 30 units held, 40 units available");
    expect(cleanHtml).toContain("Oversell = 0 units. Audit clean");
    expect(cleanHtml).toContain("2 late payments flagged for refund");
    expect(cleanHtml).toContain("65.0%");

    const pendingHtml = renderToStaticMarkup(<AuditChip audit={null} />);
    expect(pendingHtml).toContain("Audit pending");

    const badAudit: Audit = { ...cleanAudit, violations: ["unit oversold"] };
    const badHtml = renderToStaticMarkup(<Inventory drop={SAMPLE_DROP} audit={badAudit} />);
    expect(badHtml).toContain("1 audit violations");
    expect(badHtml).toContain('role="alert"');
    expect(badHtml).toContain("unit oversold");

    const staleHtml = renderToStaticMarkup(
      <Inventory
        drop={SAMPLE_DROP}
        audit={cleanAudit}
        auditError={new ApiError(503, "unavailable")}
        boardError={new ApiError(0, "unreachable")}
        receivedAt="2030-01-01T15:02:30Z"
        auditReceivedAt="2030-01-01T15:02:28Z"
      />,
    );
    expect(staleHtml).toContain('dateTime="2030-01-01T15:02:30Z"');
    expect(staleHtml).toContain('dateTime="2030-01-01T15:02:28Z"');
    expect(staleHtml).toContain("Stale, retrying");
    expect(staleHtml).toContain("Audit refresh failed. Last available audit shown.");
  });

  it("renders lottery commitment in both sealed and revealed states", () => {
    const sealedHtml = renderToStaticMarkup(<Lottery drop={{ ...SAMPLE_DROP, seed: null }} />);
    expect(sealedHtml).toContain("Seed sealed until the window closes");
    expect(sealedHtml).toContain("not revealed yet");
    expect(sealedHtml).toContain(SAMPLE_DROP.seed_commitment);

    const revealedHtml = renderToStaticMarkup(<Lottery drop={SAMPLE_DROP} />);
    expect(revealedHtml).toContain("Seed revealed");
    expect(revealedHtml).toContain(SAMPLE_DROP.seed ?? "");
    expect(revealedHtml).toContain("How lottery ranking works");
    expect(revealedHtml).toContain("Conceptual illustration");
    expect(revealedHtml).toContain(">Play</button>");
    expect(revealedHtml).toContain(">Step</button>");
    expect(revealedHtml).toContain("Arrival order: A, B, C");
  });

  it("renders queue entries, empty queue state, and filtered empty state recovery", () => {
    const now = Date.parse("2030-01-01T15:03:00Z");
    const fullHtml = renderToStaticMarkup(<Queue drop={SAMPLE_DROP} entries={SAMPLE_ENTRIES} now={now} />);
    expect(fullHtml).toContain("Queue depth 1 (1 active)");
    expect(fullHtml).toContain("Admission frontier 175");
    expect(fullHtml).toContain("Entries 450");
    expect(fullHtml).toContain("cust-001");
    expect(fullHtml).toContain("cust-002");
    expect(fullHtml).toContain("120 s");
    expect(fullHtml).toContain("15:05:00 UTC");
    expect(fullHtml).toContain('dateTime="2030-01-01T15:05:00Z"');
    expect(fullHtml).toContain('role="group"');
    expect(fullHtml).toContain('aria-label="Filter by status"');

    const emptyHtml = renderToStaticMarkup(<Queue drop={SAMPLE_DROP} entries={[]} now={now} />);
    expect(emptyHtml).toContain("Nobody has joined this drop yet");

    const filteredEmpty = renderToStaticMarkup(
      <Queue drop={SAMPLE_DROP} entries={SAMPLE_ENTRIES} now={now} initialFilter="sold_out" />,
    );
    expect(filteredEmpty).toContain("Show all 3 entries");
    expect(filteredEmpty).toContain('role="status"');
  });

  it("renders accessible loading, empty drops, and error recovery views", () => {
    const loadingHtml = renderToStaticMarkup(<LoadingBoard message="Loading drops..." />);
    expect(loadingHtml).toContain('role="status"');
    expect(loadingHtml).toContain('aria-busy="true"');
    expect(loadingHtml).toContain("Loading drops...");

    const emptyHtml = renderToStaticMarkup(<EmptyDrops retry={() => undefined} />);
    expect(emptyHtml).toContain("No drops yet");
    expect(emptyHtml).toContain("Check again");

    const unreachableHtml = renderToStaticMarkup(
      <Problem error={new ApiError(0, "unreachable")} retry={() => undefined} />,
    );
    expect(unreachableHtml).toContain('role="alert"');
    expect(unreachableHtml).toContain("The service is not reachable");
    expect(unreachableHtml).toContain("Try again");

    const authHtml = renderToStaticMarkup(
      <Problem error={new ApiError(401, "unauthenticated")} retry={() => undefined} />,
    );
    expect(authHtml).toContain("The operator key was refused");

    const serverHtml = renderToStaticMarkup(
      <Problem error={new ApiError(503, "unavailable")} retry={() => undefined} />,
    );
    expect(serverHtml).toContain("503 unavailable");

    const retryingHtml = renderToStaticMarkup(
      <Problem error={new ApiError(0, "unreachable")} retrying retry={() => undefined} />,
    );
    expect(retryingHtml).toContain('aria-disabled="true"');
    expect(retryingHtml).toContain("Retrying...");
    expect(retryingHtml).not.toContain("Try again");
  });
});
