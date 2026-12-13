import { notFound } from "next/navigation";
import Link from "next/link";
import { required } from "@/server/auth";
import { catalog, features, route, type Feature } from "@/server/runs/model";
import { findRun } from "@/server/runs/workspace";
import Picker from "@/components/library/Picker";
import Save from "@/components/library/Save";
import { Ledger, Proof, Fairness } from "@/components/library/Report";
export default async function Page({
  params,
  searchParams,
}: {
  params: Promise<{ feature: Feature; runId?: string[] }>;
  searchParams: Promise<{ row?: string }>;
}) {
  const user = await required();
  const { feature, runId } = await params;
  if (!Object.hasOwn(features, feature) || (runId && runId.length !== 1))
    notFound();
  const title = features[feature];
  const fair = feature === "fairness-harness";
  if (!runId)
    return (
      <>
        <h1>{title}</h1>
        <Picker feature={feature} />
        <h2>Simulated runs</h2>
        {catalog
          .filter((r) => "rows" in r !== fair)
          .map((r) => (
            <Link className="row item" key={r.id} href={route(r, feature)}>
              {r.name}
              <span>
                {"rows" in r ? r.units + " units" : r.seeds.length + " seeds"} →
              </span>
            </Link>
          ))}
      </>
    );
  const run = await findRun(runId[0]);
  if (!run || "rows" in run === fair) notFound();
  const row = Number((await searchParams).row);
  return (
    <>
      <Link href={"/app/" + feature}>← {title}</Link>
      <div className="row">
        <h1>{run.name}</h1>
        <Save run={run} guest={user.id === "guest"} />
      </div>
      <strong>Simulated · Pre-computed {title.toLowerCase()}</strong>
      {"rows" in run ? (
        <>
          <nav className="tools">
            {(["drops", "queue-replay", "holds-ledger"] as const).map((f) => (
              <Link
                key={f}
                aria-current={feature === f ? "page" : undefined}
                href={route(run, f)}
              >
                {features[f]}
              </Link>
            ))}
          </nav>
          {feature === "drops" ? (
            <>
              <div className="stats">
                <div>
                  Buyers<b>{run.rows.length}</b>
                </div>
                <div>
                  Units<b>{run.units}</b>
                </div>
                <div>
                  Admitted through rank<b>{run.frontier}</b>
                </div>
              </div>
              <h2>After the lottery</h2>
              <p>
                {run.rows.filter((x) => x.result === "held").length} buyers
                secured holds. Select a buyer in the ledger for the reason
                behind each decision.
              </p>
              <Proof run={run} />
            </>
          ) : (
            <Ledger
              key={run.id + row}
              run={run}
              replay={feature === "queue-replay"}
              row={run.rows.some((x) => x.position === row) ? row : 1}
            />
          )}
        </>
      ) : (
        <Fairness run={run} />
      )}
    </>
  );
}
