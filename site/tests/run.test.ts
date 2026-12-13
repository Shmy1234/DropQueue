import { it, expect } from "vitest";
import { explain, canMove } from "../src/server/runs/model";
import studio from "../data/runs/studio.json";
it("does not infer rejection from waiting", () =>
  expect(explain(studio, 7)).toContain("waiting"));
it("blocks folder cycles", () =>
  expect(canMove("a", "b", [{ id: "b", parent: "a" }])).toBe(false));
