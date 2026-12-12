import { createHash } from "node:crypto";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { createDemo } from "./demo";
import { commitmentOf } from "./format";
import { Queue } from "./Queue";

describe("local demo", () => {
  it("reveals a valid commitment and ranks real customer tickets", async () => {
    const { board, proof } = await createDemo(Date.parse("2030-01-01T15:03:00Z"));
    expect(await commitmentOf(proof.seed)).toBe(board.drop.seed_commitment);
    expect(proof.lottery.map((line) => line.ticket)).toEqual(proof.lottery.map((line) => line.ticket).sort());
    for (const line of proof.lottery) {
      expect(line.ticket).toBe(createHash("sha256").update(Buffer.from(proof.seed, "hex")).update(line.entry_id).digest("hex"));
      expect(board.entries.find((entry) => entry.customer_ref === line.entry_id)?.position).toBe(line.position);
    }
  });

  it("balances the ledger and shows both held deadlines through the queue filter", async () => {
    const { board, audit, now } = await createDemo(Date.parse("2030-01-01T15:03:00Z"));
    expect(audit.available + audit.held + audit.confirmed).toBe(audit.units_total);
    expect(board.entries.filter((entry) => entry.status === "holding")).toHaveLength(audit.held);
    expect(board.entries.filter((entry) => entry.status === "purchased")).toHaveLength(audit.confirmed);
    const holding = renderToStaticMarkup(<Queue drop={board.drop} entries={board.entries} now={now} initialFilter="holding" />);
    expect(holding).toContain("Showing 2 of 8 queue entries");
    expect(holding).toContain("145 s");
    expect(holding).toContain("112 s");
    const all = renderToStaticMarkup(<Queue drop={board.drop} entries={board.entries} now={now} />);
    expect(all).toContain("Showing 8 of 8 queue entries");
  });
});
