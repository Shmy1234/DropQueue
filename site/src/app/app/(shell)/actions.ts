"use server";
import { cookies, headers } from "next/headers";
import { redirect } from "next/navigation";
import { revalidatePath } from "next/cache";
import { and, eq, sql } from "drizzle-orm";
import { auth, required } from "@/server/auth";
import { db } from "@/server/db";
import { items, spaces } from "@/server/db/schema";
import { catalog, canMove, type Entry } from "@/server/runs/model";
import { workspace } from "@/server/runs/workspace";
export async function leave() {
  const h = await headers();
  if (await auth.api.getSession({ headers: h }))
    await auth.api.signOut({ headers: h });
  (await cookies()).delete("dq-demo");
  redirect("/sign-in");
}
export async function edit(
  action: "create" | "star" | "rename" | "move",
  item: Entry,
) {
  const { id: owner } = await required();
  if (owner === "guest") throw Error("Read-only demo");
  await db.transaction(async (tx) => {
    await tx
      .update(spaces)
      .set({ revision: sql`${spaces.revision}+1` })
      .where(eq(spaces.id, owner));
    const list = await tx.select().from(items).where(eq(items.owner, owner));
    const { id, run, parent, star } = item;
    const name = item.name.trim().slice(0, 80);
    const updated = new Date();
    if (
      !name ||
      !id ||
      !canMove(id, parent, list) ||
      (parent !== null && !list.some((x) => x.id === parent && x.run === null))
    )
      throw Error("Invalid folder");
    if (action === "create") {
      if (run !== null && !catalog.some((r) => r.id === run))
        throw Error("Unknown run");
      await tx
        .insert(items)
        .values({ id: crypto.randomUUID(), run, name, parent, owner, updated });
    } else {
      if (!list.some((x) => x.id === id)) throw Error("Not found");
      const change =
        action === "rename"
          ? { name }
          : action === "star"
            ? { star }
            : { parent };
      await tx
        .update(items)
        .set({ ...change, updated })
        .where(and(eq(items.owner, owner), eq(items.id, id)));
    }
  });
  revalidatePath("/app", "layout");
}
export async function duplicate(run: string) {
  (await cookies()).delete("dq-demo");
  const user = await auth.api.getSession({ headers: await headers() });
  if (!user) redirect("/sign-up?copy=" + encodeURIComponent(run));
  await workspace(user.user.id);
  const data = catalog.find((x) => x.id === run);
  if (!data) redirect("/app/library");
  await edit("create", {
    id: crypto.randomUUID(),
    name: data.name,
    run,
    parent: null,
    star: false,
    updated: "",
  });
  redirect("/app/library");
}
export async function clearDemo() {
  (await cookies()).delete("dq-demo");
}
