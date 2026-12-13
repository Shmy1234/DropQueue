import { headers } from "next/headers";
import { eq } from "drizzle-orm";
import { required, auth } from "@/server/auth";
import { used, cap } from "@/server/ai/limits";
import { db } from "@/server/db";
import { spaces } from "@/server/db/schema";
import { workspace } from "@/server/runs/workspace";
import { Theme } from "@/components/ui/controls";
import { leave } from "../actions";
export default async function Page() {
  const u = await required();
  const { space } = await workspace(u.id);
  const accounts =
    u.id === "guest"
      ? []
      : await auth.api.listUserAccounts({ headers: await headers() });
  const guest = space.admin
    ? await db.query.spaces.findFirst({ where: eq(spaces.id, "guest") })
    : null;
  return (
    <>
      <h1>Settings</h1>
      <h2>{u.name}</h2>
      <p>{u.email || "Read-only guest workspace"}</p>
      <p>
        Linked accounts ·{" "}
        {accounts.map((x) => x.providerId).join(", ") || "None"}
      </p>
      <p>
        {Math.max(0, cap(u.id) - (await used(u.id)))} questions left today ·
        resets at midnight UTC
      </p>
      <div className="tools">
        Theme <Theme />
      </div>
      {guest && (
        <section>
          <h2>Administration</h2>
          <p>Last guest reset · {guest.reset?.toISOString()}</p>
          <p>Guest requests today · {await used("guest")}</p>
        </section>
      )}
      <form action={leave}>
        <button>Sign out</button>
      </form>
    </>
  );
}
