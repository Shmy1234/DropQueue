import { it, expect } from "vitest";
import { catalog, explain, canMove, route } from "../src/server/runs/model";
import { commitmentOf } from "../src/components/library/proof";
import studio from "../data/runs/studio.json";
it("distinguishes inventory failure from waiting for admission", () => {
  expect(explain(studio, 7)).toContain("waiting");
  expect(explain(studio, 3)).toContain("too few units");
  expect(explain(studio, 1)).toContain("needs payment");
});
it("rejects direct and indirect folder cycles", () => {
  expect(canMove("a", "a", [])).toBe(false);
  expect(
    canMove("a", "b", [
      { id: "b", parent: "c" },
      { id: "c", parent: "a" },
    ]),
  ).toBe(false);
  expect(canMove("a", "b", [{ id: "b", parent: null }])).toBe(true);
});
for (const r of catalog) {
  if ("rows" in r) {
    it("recomputes ticket order and stock for " + r.id, async () => {
      expect(await commitmentOf(r.seed)).toBe(r.commitment);
      const tickets = await Promise.all(
        r.rows.map((x) =>
          commitmentOf(r.seed + Buffer.from(x.buyer).toString("hex")),
        ),
      );
      expect(tickets).toEqual([...tickets].sort());
      expect(
        r.rows.reduce((s, x) => s + (x.result === "held" ? x.quantity : 0), 0),
      ).toBe(r.units);
      expect(
        r.rows
          .filter((x) => x.result === "not_admitted")
          .every((x) => x.position > r.frontier),
      ).toBe(true);
    });
  } else
    it("keeps all winners in the report for " + r.id, () => {
      expect(route(r)).toContain("fairness-harness");
      for (const shares of Object.values(r.win_share))
        expect(Object.values(shares).reduce((s, x) => s + x, 0)).toBeCloseTo(1);
    });
}
