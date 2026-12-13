import Link from "next/link";
import { workspace } from "@/server/runs/workspace";
import { catalog, route } from "@/server/runs/model";
import { required } from "@/server/auth";
import Save from "@/components/library/Save";
import Picker from "@/components/library/Picker";
export default async function Page({
  searchParams,
}: {
  searchParams: Promise<{ copy?: string }>;
}) {
  const user = await required();
  const { entries } = await workspace(user.id);
  const saved = entries.filter((x) => x.run);
  const copy = (await searchParams).copy;
  const selected = catalog.find((x) => x.id === copy);
  const first = catalog.find(
    (r) => "rows" in r && saved.some((x) => x.run === r.id),
  );
  return (
    <>
      <h1>Dashboard</h1>
      <p>
        {user.id === "guest" ? "Guest demo · Read only" : user.name} · Simulated
        data
      </p>
      {selected && (
        <section>
          <h2>Copy {selected.name}</h2>
          <Save run={selected} guest={user.id === "guest"} />
        </section>
      )}
      <div className="stats">
        <div>
          Saved runs<b>{saved.length}</b>
        </div>
        {first && "rows" in first && (
          <div>
            Holds · {first.name}
            <b>{first.rows.filter((x) => x.result === "held").length}</b>
          </div>
        )}
        <div>
          Last library activity
          <b>{entries[0]?.updated.slice(0, 10) || "None yet"}</b>
        </div>
      </div>
      <Picker />
      <h2>Recent</h2>
      {saved.slice(0, 5).map((x) => (
        <Link
          className="row item"
          key={x.id}
          href={route(catalog.find((r) => r.id === x.run)!)}
        >
          {x.name}
          <span>Open →</span>
        </Link>
      ))}
      <Link href="/app/library">All library items</Link>
    </>
  );
}
