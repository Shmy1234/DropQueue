# DropQueue walkthrough notes

## Demo command

Zero-Postgres video path (Node and installed web dependencies only):

```powershell
cd web; npm run dev
```

Open http://localhost:5173/?demo=1&tab=results at a 1440 px viewport. If dependencies are not installed yet, run `npm install` in `web` once. All five steps below work without Rust, Python, PostgreSQL or a running service. The Live drop tab also falls back automatically when the service is unreachable or returns a server error.

Live drop is clearly labeled `simulated demo data`: a paused snapshot with eight customers, ten inventory units, fixed hold deadlines and a simulated audit receipt. The revealed seed and ranked customer tickets use real SHA-256 hashes, verified in the browser. This is a walkthrough fixture, not a measured service run. Harness results still come exclusively from the report files.

Service path (needs Rust, Node and PostgreSQL 16):

```powershell
$env:DATABASE_URL = "postgresql://postgres:postgres@localhost:5432/dropqueue"
scripts/demo.ps1
```

The script writes the three harness reports, starts the service, seeds a live drop with simulated customers for about two minutes, and opens http://localhost:5173.

Use the normal URL without `demo=1` to display a running service instead of the local snapshot.

## Click path

1. **Harness results** tab. Point at the `simulated` chip, the FIFO and lottery bars for the 10, 60 and 250 ms groups, and the thin marks at each group's population share. The fault and load panels show `Requires PostgreSQL` until `scripts/demo.ps1` has run.
2. **Live drop** tab. Point at `simulated demo data`, then read the drop KPIs, the queue ledger, the event stream and the inventory panel (available, held, confirmed) with the simulated audit chip and its receipt time.
3. Queue: select the `holding` filter to show entries with a hold deadline, then `all`.
4. Select **Open lottery proof** beside the drop name. The side sheet shows the commitment, the revealed seed and the passing in-browser `SHA-256(seed)` check, because the demo window is already closed.
5. In the sheet, open **How lottery ranking works**, select Play, then Reset and Step. Close the sheet with **Close proof** or Escape. This is the "how it works" visual.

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
