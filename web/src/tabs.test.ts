import { describe, expect, it } from "vitest";
import { TABS, nextTabForKey, resolveInitialTab } from "./tabs";

describe("tabs", () => {
  it("resolves initial tab from query string", () => {
    expect(resolveInitialTab("")).toBe("live");
    expect(resolveInitialTab("?tab=live")).toBe("live");
    expect(resolveInitialTab("?tab=results")).toBe("results");
    expect(resolveInitialTab("?tab=other")).toBe("live");
  });

  it("navigates tabs with ArrowRight, ArrowLeft, Home, and End", () => {
    expect(TABS.map((item) => item.id)).toEqual(["live", "results"]);
    expect(nextTabForKey("live", "ArrowRight")).toBe("results");
    expect(nextTabForKey("results", "ArrowRight")).toBe("live");
    expect(nextTabForKey("live", "ArrowLeft")).toBe("results");
    expect(nextTabForKey("results", "ArrowLeft")).toBe("live");
    expect(nextTabForKey("results", "Home")).toBe("live");
    expect(nextTabForKey("live", "End")).toBe("results");
  });

  it("ignores keys outside horizontal tablist navigation", () => {
    expect(nextTabForKey("live", "Enter")).toBeNull();
    expect(nextTabForKey("live", "Tab")).toBeNull();
    expect(nextTabForKey("results", "ArrowDown")).toBeNull();
  });
});
