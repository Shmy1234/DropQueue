import { commitmentOf } from "./format";
import type { Audit, Board, BoardEntry, Proof } from "./types";

const SEED = "00".repeat(32);
const COMMITMENT = "66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925";

export async function createDemo(now: number) {
  const iso = (offset: number) => new Date(now + offset * 1000).toISOString();
  const tickets = await Promise.all(Array.from({ length: 8 }, async (_, index) => {
    const customer = `customer-${String(index + 1).padStart(3, "0")}`;
    const reference = Array.from(new TextEncoder().encode(customer), (byte) => byte.toString(16).padStart(2, "0")).join("");
    return { customer, ticket: await commitmentOf(SEED + reference) };
  }));
  tickets.sort((left, right) => left.ticket.localeCompare(right.ticket));
  const entries: BoardEntry[] = tickets.map(({ customer }, index) => ({
    customer_ref: customer,
    arrival: "lottery",
    position: index + 1,
    status: index < 3 ? "purchased" : index < 5 ? "holding" : index === 5 ? "admitted" : "waiting",
    hold_state: index < 3 ? "confirmed" : index < 5 ? "held" : null,
    quantity: index < 5 ? 1 : null,
    expires_at: index === 3 ? iso(145) : index === 4 ? iso(112) : null,
  }));
  const board: Board = {
    drop: {
      drop_id: "demo-studio-edition",
      name: "Studio Edition #42",
      units: 10,
      unit_price_minor: 4900,
      currency: "USD",
      opens_at: iso(-180),
      window_closes_at: iso(-60),
      hold_ttl_seconds: 180,
      seed_commitment: COMMITMENT,
      seed: SEED,
      phase: "fifo",
      units_total: 10,
      units_available: 5,
      units_held: 2,
      units_confirmed: 3,
      entries: entries.length,
      admission_frontier: 6,
    },
    entries,
  };
  const audit: Audit = {
    drop_id: board.drop.drop_id,
    units_total: 10,
    available: 5,
    held: 2,
    confirmed: 3,
    late_payments: 0,
    violations: [],
  };
  const proof: Proof = {
    seed: SEED,
    seed_commitment: COMMITMENT,
    lottery: tickets.map(({ customer, ticket }, index) => ({ position: index + 1, entry_id: customer, ticket })),
  };
  return { board, audit, proof, now, receivedAt: iso(0) };
}
