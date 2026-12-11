import { describe, expect, it } from "vitest";
import { clock, commitmentOf, hexToBytes, money, percent, secondsUntil, signedPoints, tally } from "./format";

describe("format", () => {
  it("formats minor units as currency", () => {
    expect(money(4900, "USD")).toBe("$49.00");
  });

  it("formats shares as percentages with one decimal", () => {
    expect(percent(0.3333)).toBe("33.3%");
  });

  it("formats signed percentage point deltas cleanly", () => {
    expect(signedPoints(0.5795)).toBe("+58.0 pp");
    expect(signedPoints(-0.0045)).toBe("-0.4 pp");
    expect(signedPoints(0.0001)).toBe("0.0 pp");
  });

  it("computes clamped seconds remaining and null clock fallback", () => {
    const base = Date.parse("2030-01-01T00:00:00Z");
    expect(secondsUntil("2030-01-01T00:01:30Z", base)).toBe(90);
    expect(secondsUntil("2029-12-31T23:59:00Z", base)).toBe(0);
    expect(secondsUntil(null, base)).toBeNull();
    expect(clock(null)).toBe("none");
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
