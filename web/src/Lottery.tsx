import { useEffect, useState } from "react";
import { readProof } from "./api";
import { commitmentOf } from "./format";
import { usePolling } from "./hooks";
import { TicketOrder } from "./TicketOrder";
import type { DropStatus, Proof } from "./types";

type Check = "checking" | "match" | "mismatch" | "unavailable";

function useCommitmentCheck(seed: string | null, commitment: string): Check | null {
  const [result, setResult] = useState<{ seed: string; commitment: string; check: Check } | null>(null);
  useEffect(() => {
    if (!seed || !/^[0-9a-f]{64}$/i.test(seed)) return;
    let current = true;
    const complete = (check: Check) => {
      if (current) setResult({ seed, commitment, check });
    };
    void commitmentOf(seed).then(
      (digest) => complete(digest === commitment ? "match" : "mismatch"),
      () => complete("unavailable"),
    );
    return () => { current = false; };
  }, [seed, commitment]);

  if (!seed) return null;
  if (!/^[0-9a-f]{64}$/i.test(seed)) return "mismatch";
  return result?.seed === seed && result.commitment === commitment ? result.check : "checking";
}

export function Lottery({ drop, demoProof }: { drop: DropStatus; demoProof?: Proof }) {
  const revealed = drop.seed !== null;
  const proof = usePolling(revealed ? () => demoProof ? Promise.resolve(demoProof) : readProof(drop.drop_id) : null, `${drop.drop_id}:${revealed}`, 5000);
  const check = useCommitmentCheck(drop.seed, drop.seed_commitment);
  return (
    <section className="panel" aria-labelledby="lottery-title">
      <div className="panel-head">
        <h2 id="lottery-title">Lottery proof</h2>
        <span className={revealed ? "chip chip-ok" : "chip chip-muted"}>{revealed ? "Seed revealed" : "Seed sealed until the window closes"}</span>
      </div>
      <dl className="proof-steps">
        <div>
          <dt><b className="mono" aria-hidden="true">01</b> Commitment (SHA-256 of seed)</dt>
          <dd className="mono wrap">{drop.seed_commitment}</dd>
        </div>
        <div>
          <dt><b className="mono" aria-hidden="true">02</b> Seed</dt>
          <dd className={revealed ? "mono wrap" : "muted"}>{drop.seed ?? "not revealed yet"}</dd>
        </div>
        <div>
          <dt><b className="mono" aria-hidden="true">03</b> Check in this browser</dt>
          <dd><span role="status">
            {check === null && "Available once the seed is revealed."}
            {check === "checking" && "Recomputing SHA-256."}
            {check === "match" && <span className="ok-text">SHA-256(seed) equals the commitment published at creation.</span>}
            {check === "mismatch" && <span className="bad-text">Commitment mismatch. Do not trust this drop.</span>}
            {check === "unavailable" && <span className="bad-text">This browser could not verify the commitment.</span>}
          </span></dd>
        </div>
      </dl>
      {revealed && proof.loading && <p className="muted small" role="status">Loading lottery positions...</p>}
      {revealed && proof.error && (
        <p className="bad-text small" role="status">
          Lottery proof could not be refreshed ({proof.error.message}). Retrying automatically.
        </p>
      )}
      {revealed && proof.data && (proof.data.lottery.length ? (
        <details>
          <summary>Proof: {proof.data.lottery.length} lottery positions ranked by ticket</summary>
          <p className="muted small">
            Ticket = SHA-256(seed bytes followed by the UTF-8 customer reference).
            {proof.data.lottery.length > 50 && " Showing the first 50 positions."}
          </p>
          <div className="table-wrap" role="region" tabIndex={0} aria-label="Lottery proof, scrollable">
            <table>
              <thead>
                <tr>
                  <th scope="col" className="num">Position</th>
                  <th scope="col">Entry ID</th>
                  <th scope="col">Ticket</th>
                </tr>
              </thead>
              <tbody>
                {proof.data.lottery.slice(0, 50).map((line) => (
                  <tr key={line.entry_id}>
                    <td className="num">{line.position}</td>
                    <td className="mono">{line.entry_id}</td>
                    <td className="mono">{line.ticket}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </details>
      ) : <p className="muted small">No entries joined during the lottery window.</p>)}
      <TicketOrder />
    </section>
  );
}
