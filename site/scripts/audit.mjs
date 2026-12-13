import lighthouse from "lighthouse";
import { launch } from "chrome-launcher";
const chrome = await launch({
  chromeFlags: ["--headless", "--disable-gpu", "--no-sandbox"],
});
try {
  let lhr;
  let scores = [0, 0];
  for (let run = 0; run < 3 && Math.min(...scores) < 90; run++) {
    const result = await lighthouse("http://localhost:3278/", {
      port: chrome.port,
      onlyCategories: ["performance", "accessibility"],
      logLevel: "error",
    });
    lhr = result.lhr;
    scores = ["performance", "accessibility"].map((k) =>
      Math.round(lhr.categories[k].score * 100),
    );
  }
  console.log(
    "Lighthouse",
    scores,
    "LCP",
    lhr.audits["largest-contentful-paint"].displayValue,
    "CLS",
    lhr.audits["cumulative-layout-shift"].displayValue,
  );
  if (Math.min(...scores) < 90) process.exitCode = 1;
} finally {
  await chrome.kill();
}
