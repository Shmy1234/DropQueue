import { renderToStaticMarkup } from "react-dom/server";
import { expect, it, vi } from "vitest";
import { Customer, estimate } from "./Customer";
import { request, setOperator } from "./api";

it("offers a labelled customer entry point without a drop", () => {
  const html = renderToStaticMarkup(<Customer id="" />);
  expect(html).toContain("<h1>Customer waiting room</h1>");
  expect(html).toContain("<label>Drop ID");
  expect(html).toContain("invitation");
});

it("estimates draw time separately from remaining admission batches", () => {
  const drop = { admission_frontier: 3, admission_batch: 2, admission_ttl_seconds: 30, window_closes_at: new Date(5000).toISOString() };
  expect(estimate(drop, null, 1000)).toBe(4);
  expect(estimate(drop, null, 6000)).toBe(0);
  expect(estimate(drop, 3, 0)).toBe(0);
  expect(estimate(drop, 6, 0)).toBe(60);
});

it("keeps operator credentials out of public and customer requests", async () => {
  const fetcher = vi.fn(async (_path: string, _init: RequestInit) => new Response("{}"));
  vi.stubGlobal("fetch", fetcher);
  try {
    setOperator("operator");
    await request("/v1/drops");
    await request("/v1/drops/sample", "");
    await request("/v1/holds", "entry", { quantity: 1 }, "retry-key");
    const headers = fetcher.mock.calls.map(([, init]) => new Headers(init.headers));
    expect(headers.map(h => h.get("Authorization"))).toEqual(["Bearer operator", null, "Bearer entry"]);
    expect(headers[2].get("Idempotency-Key")).toBe("retry-key");
  } finally {
    setOperator("");
    vi.unstubAllGlobals();
  }
});
