import { useEffect, useState } from "react";
import { readProof } from "./api";
import { commitmentOf } from "./format";
import { usePolling } from "./hooks";
import type { DropStatus } from "./types";

type Check = "checking" | "match" | "mismatch";

function useCommitmentCheck(seed: string | null, commitment: string): Check | null {
  const [check, setCheck] = useState<Check | null>(null);
  useEffect(() => {
    if (!seed) {
      setCheck(null);
      return;
    }
    setCheck("checking");
    void commitmentOf(seed).then((digest) => setCheck(digest === commitment ? "match" : "mismatch"));
  }, [seed, commitment]);
  return check;
}

export function Lottery({ drop }: { drop: DropStatus }) {
  const revealed = drop.seed !== null;
  const proof = usePolling(revealed ? () => readProof(drop.drop_id) : null, `${drop.drop_id}:${revealed}`, 5000);
  const check = useCommitmentCheck(drop.seed, drop.seed_commitment);
  return (
    <section className="panel" aria-labelledby="lottery-title">
      <div className="panel-head">
        <h2 id="lottery-title">Lottery</h2>
        <span className={revealed ? "chip chip-ok" : "chip chip-muted"}>{revealed ? "Seed revealed" : "Seed sealed until the window closes"}</span>
      </div>
      <dl className="facts">
        <dt>Commitment (SHA-256 of seed)</dt>
        <dd className="mono wrap">{drop.seed_commitment}</dd>
        <dt>Seed</dt>
        <dd className="mono wrap">{drop.seed ?? "not revealed yet"}</dd>
        <dt>Check in this browser</dt>
        <dd>
          {check === null && "Available once the seed is revealed."}
          {check === "checking" && "Recomputing SHA-256."}
          {check === "match" && <span className="ok-text">SHA-256(seed) equals the commitment published at creation.</span>}
          {check === "mismatch" && <span className="bad-text">Commitment mismatch. Do not trust this drop.</span>}
        </dd>
      </dl>
      {revealed && proof.error && !proof.data && (
        <p className="muted small" role="status">
          Lottery proof could not be loaded ({proof.error.message}). Retrying automatically.
        </p>
      )}
      {revealed && proof.data && (
        <details>
          <summary>
            Proof: {proof.data.lottery.length} lottery positions ranked by ticket = SHA-256(seed bytes, customer reference)
          </summary>
          <div className="table-wrap" tabIndex={0} aria-label="Lottery proof, scrollable">
            <table>
              <thead>
                <tr>
                  <th scope="col">Position</th>
                  <th scope="col">Entry id</th>
                  <th scope="col">Ticket</th>
                </tr>
              </thead>
              <tbody>
                {proof.data.lottery.slice(0, 50).map((line) => (
                  <tr key={line.entry_id}>
                    <td className="num">{line.position}</td>
                    <td className="mono">{line.entry_id.slice(0, 8)}</td>
                    <td className="mono">{line.ticket.slice(0, 16)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </details>
      )}
    </section>
  );
}
