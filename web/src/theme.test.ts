import { describe, expect, it } from "vitest";
import {
  THEME_STORAGE_KEY,
  applyTheme,
  nextTheme,
  parseTheme,
  resolveInitialTheme,
  themeToggleLabel,
} from "./theme";

describe("theme", () => {
  it("parses only dark or light theme values", () => {
    expect(parseTheme("dark")).toBe("dark");
    expect(parseTheme("light")).toBe("light");
    expect(parseTheme("system")).toBeNull();
    expect(parseTheme("")).toBeNull();
    expect(parseTheme(null)).toBeNull();
    expect(parseTheme(undefined)).toBeNull();
  });

  it("resolves initial theme with query > storage > media precedence", () => {
    expect(resolveInitialTheme("?theme=light", "dark", false)).toBe("light");
    expect(resolveInitialTheme("?theme=dark", "light", true)).toBe("dark");
    expect(resolveInitialTheme("?theme=invalid", "light", false)).toBe("light");
    expect(resolveInitialTheme("", "dark", true)).toBe("dark");
    expect(resolveInitialTheme("", null, true)).toBe("light");
    expect(resolveInitialTheme("", null, false)).toBe("dark");
  });

  it("toggles between dark and light with descriptive ARIA labels", () => {
    expect(nextTheme("dark")).toBe("light");
    expect(nextTheme("light")).toBe("dark");
    expect(themeToggleLabel("dark")).toBe("Switch to light theme");
    expect(themeToggleLabel("light")).toBe("Switch to dark theme");
  });

  it("applies theme to document and localStorage safely when available", () => {
    const dataset: Record<string, string> = {};
    const style: Record<string, string> = {};
    const stored = new Map<string, string>();
    const prevDoc = globalThis.document;
    const prevWin = globalThis.window;
    Object.defineProperty(globalThis, "document", {
      configurable: true,
      value: { documentElement: { dataset, style } },
    });
    Object.defineProperty(globalThis, "window", {
      configurable: true,
      value: {
        localStorage: {
          setItem: (key: string, value: string) => stored.set(key, value),
        },
      },
    });
    try {
      applyTheme("light");
      expect(dataset.theme).toBe("light");
      expect(style.colorScheme).toBe("light");
      expect(stored.get(THEME_STORAGE_KEY)).toBe("light");
    } finally {
      Object.defineProperty(globalThis, "document", { configurable: true, value: prevDoc });
      Object.defineProperty(globalThis, "window", { configurable: true, value: prevWin });
    }
  });
});
