import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { readFileSync } from "node:fs";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import Loading from "../src/app/app/(shell)/loading";

const css = readFileSync("src/theme/tokens.css", "utf8").replace(
  '@import "tailwindcss";',
  "",
);
const markup = renderToStaticMarkup(createElement(Loading));

for (const theme of ["light", "dark"]) {
  test(`workspace loading contrast in ${theme} mode`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "no-preference" });
    await page.route("http://localhost/loading", (route) =>
      route.fulfill({
        contentType: "text/html",
        body: `<!doctype html><html data-theme="${theme}"><style>${css}</style><body><main>${markup}</main></body></html>`,
      }),
    );
    await page.goto("http://localhost/loading");
    const status = page.getByRole("status");
    await expect(status).toBeVisible();
    const backgrounds = new Set<string>();
    for (const ms of [0, 400, 800]) {
      const sample = await status.evaluate((element, time) => {
        const [animation] = element.getAnimations();
        animation.pause();
        animation.currentTime = time;
        const style = getComputedStyle(element);
        const probe = document.createElement("span");
        probe.style.backgroundColor = "var(--wash)";
        element.append(probe);
        const wash = getComputedStyle(probe).backgroundColor;
        probe.remove();
        return {
          wash,
          opacity: style.opacity,
          color: style.color,
          ink: getComputedStyle(document.body).color,
          background: style.backgroundColor,
        };
      }, ms);
      expect.soft(sample.opacity, String(ms)).toBe("1");
      expect.soft(sample.color).toBe(sample.ink);
      if (ms === 0) expect(sample.background).toBe(sample.wash);
      backgrounds.add(sample.background);
      const audit = await new AxeBuilder({ page })
        .include(".skeleton")
        .withRules(["color-contrast"])
        .analyze();
      expect.soft(audit.violations, String(ms)).toEqual([]);
    }
    expect(backgrounds.size).toBe(3);
    await page.emulateMedia({ reducedMotion: "reduce" });
    await expect(status).toHaveCSS("animation-name", "none");
    await expect(status).toHaveCSS("opacity", "1");
  });
}
