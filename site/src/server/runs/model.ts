import studio from "../../../data/runs/studio.json";
import archive from "../../../data/runs/archive.json";
import fair from "../../../data/runs/fair-200.json";
import medium from "../../../data/runs/fair-500.json";
import large from "../../../data/runs/fair-1000.json";
export const catalog = [studio, fair, archive, medium, large];
export type Drop = typeof studio;
export type Fair = typeof fair;
export type Run = Drop | Fair;
export const features = {
  drops: "Drops",
  "queue-replay": "Queue replay",
  "fairness-harness": "Fairness harness",
  "holds-ledger": "Holds ledger",
};
export type Feature = keyof typeof features;
export const route = (r: Run, f: Feature = "drops") =>
  "/app/" + ("rows" in r ? f : "fairness-harness") + "/" + r.id;
export const percent = (v: number) => (v * 100).toFixed(1) + "%";
export function explain(r: Run, n: number) {
  if (!("rows" in r))
    return (
      "Fast connections won " +
      percent(r.win_share.fifo.fast) +
      " of units under FIFO and " +
      percent(r.win_share.lottery.fast) +
      " in the lottery. They made up " +
      percent(r.population_share.fast) +
      " of buyers. FIFO rewards early arrival. The lottery ranks tickets by hash."
    );
  const row = r.rows.find((x) => x.position === n);
  if (!row) return "Select a ledger row to inspect its outcome.";
  const reason =
    row.result === "held"
      ? "The requested stock was available when this buyer was admitted. A hold still needs payment."
      : row.result === "not_admitted"
        ? "The buyer was still waiting beyond the admission frontier at rank " +
          r.frontier +
          "."
        : "Earlier holds left too few units for this request.";
  return (
    "Row " +
    n +
    " · " +
    row.buyer +
    " · " +
    row.result.replaceAll("_", " ") +
    ". " +
    reason
  );
}
export type Entry = {
  id: string;
  name: string;
  parent: string | null;
  run: string | null;
  star: boolean;
  updated: string;
};
export function canMove(
  id: string,
  parent: string | null,
  items: { id: string; parent: string | null }[],
) {
  const seen = new Set([id]);
  while (parent) {
    if (seen.has(parent)) return false;
    seen.add(parent);
    parent = items.find((x) => x.id === parent)?.parent ?? null;
  }
  return true;
}
