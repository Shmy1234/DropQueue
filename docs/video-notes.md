# DropQueue walkthrough notes

## Demo command

Full path (service, live drop and dashboard; needs Rust, Node 20+ and PostgreSQL 16):

```powershell
$env:DATABASE_URL = "postgresql://postgres:postgres@localhost:5432/dropqueue"
scripts/demo.ps1
```

The script writes the three harness reports, starts the service, seeds a live drop with simulated customers for about two minutes, and opens http://localhost:5173.

Results only (no database): `cd web; npm install; npm run dev`, then open http://localhost:5173/?tab=results. The Live drop tab shows "The service is not reachable" in this mode.

## Click path

1. **Harness results** tab. Point at the `simulated` chip, the FIFO and lottery bars for the 10, 60 and 250 ms groups, and the thin marks at each group's population share. The fault and load panels show `Requires PostgreSQL` until `scripts/demo.ps1` has run.
2. **Live drop** tab. Read the drop KPIs, the inventory ledger (available, held, confirmed) and the audit chip with its receipt time.
3. Queue: select the `holding` filter to show entries with a hold deadline, then `all`.
4. Lottery proof: after the window closes, the three numbered steps show the commitment, the revealed seed and the in-browser `SHA-256(seed)` check.
5. Open **How lottery ranking works**, select Play, then Reset and Step. This is the "how it works" visual.

## Numbers to quote

All come from `web/public/data/fairness.json`, produced by `dropqueue-harness fairness --seeds 1-30 --customers 2000 --units 200`. The model uses one-way latency of 10, 60 and 250 ms and a reaction delay uniform in 0 to 200 ms.

| Number | Label | Source field |
|---|---|---|
| 91.3% of units go to the 10 ms group under first come, first served | simulated | `win_share.fifo.fast` |
| 0.0% of units go to the 250 ms group under first come, first served | simulated | `win_share.fifo.slow` |
| 33.3% of units go to the 10 ms group with the lottery window, against a 33.4% population share | simulated | `win_share.lottery.fast`, `population_share.fast` |
| 30 seeds, 2,000 customers and 200 units per seed | simulated workload | `seeds`, `customers`, `units` |

Do not quote oversell, fault or latency numbers: those harness runs need PostgreSQL and have not been run for the README.

## Highlight

The operator publishes `SHA-256(seed)` before the sale and reveals the seed after the lottery window closes. The dashboard recomputes the commitment in the browser, and the ticket replay shows entrants moving from arrival order to hash order. The replay is a conceptual illustration with fixed inputs, not a recorded transaction.
