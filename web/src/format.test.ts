import { describe, expect, it } from "vitest";
import { commitmentOf, hexToBytes, money, percent, tally } from "./format";

describe("format", () => {
  it("formats minor units as currency", () => {
    expect(money(4900, "USD")).toBe("$49.00");
  });

  it("formats shares as percentages with one decimal", () => {
    expect(percent(0.3333)).toBe("33.3%");
  });

  it("decodes hex into bytes", () => {
    expect(Array.from(hexToBytes("00ff10"))).toEqual([0, 255, 16]);
  });

  it("recomputes the published seed commitment", async () => {
    const seed = "00".repeat(32);
    expect(await commitmentOf(seed)).toBe(
      "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925",
    );
  });

  it("counts items by key", () => {
    expect(tally(["a", "b", "a"], (item) => item)).toEqual({ a: 2, b: 1 });
  });
});
