import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = readFileSync(new URL("./styles.css", import.meta.url), "utf-8");
const html = readFileSync(new URL("../index.html", import.meta.url), "utf-8");

function token(name: string): string {
  const match = css.match(new RegExp(`--${name}:\\s*(#[0-9a-fA-F]{6})`));
  if (!match) throw new Error(`missing token ${name}`);
  return match[1];
}

function luminance(hex: string): number {
  const channels = [1, 3, 5].map((start) => parseInt(hex.slice(start, start + 2), 16) / 255);
  const [r, g, b] = channels.map((value) => (value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(first: string, second: string): number {
  const [light, dark] = [luminance(first), luminance(second)].sort((a, b) => b - a);
  return (light + 0.05) / (dark + 0.05);
}

describe("fixed palette", () => {
  it("defines a single palette with no theme selectors", () => {
    expect(css).not.toMatch(/data-theme/);
    expect(css.match(/^:root\s*\{/gm)).toHaveLength(1);
  });

  it("has no prefers-color-scheme branches", () => {
    expect(css).not.toMatch(/prefers-color-scheme/);
    expect(html).not.toMatch(/prefers-color-scheme/);
  });

  it("declares a light-only color scheme in the document", () => {
    expect(html).toContain('<meta name="color-scheme" content="light" />');
    expect(css).toMatch(/color-scheme:\s*light;/);
  });

  it("keeps body and status text at 4.5:1 or better on page and panel surfaces", () => {
    const text = ["text", "text-secondary", "text-muted", "brand", "success", "warning", "danger", "info"];
    for (const surface of ["canvas", "surface"]) {
      for (const name of text) {
        expect(contrast(token(name), token(surface)), `${name} on ${surface}`).toBeGreaterThanOrEqual(4.5);
      }
    }
    expect(contrast(token("on-brand"), token("brand"))).toBeGreaterThanOrEqual(4.5);
    for (const tone of ["success", "warning", "danger", "info"]) {
      expect(contrast(token(tone), token(`${tone}-subtle`)), `${tone} chip`).toBeGreaterThanOrEqual(4.5);
    }
    expect(contrast(token("brand-hover"), token("brand-subtle"))).toBeGreaterThanOrEqual(4.5);
  });
});
