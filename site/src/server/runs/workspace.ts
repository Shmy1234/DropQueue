import { desc, eq } from "drizzle-orm";
import { db } from "../db";
import { items, spaces, runs } from "../db/schema";
import { catalog } from "./model";
export async function provision(owner: string, reset = false) {
  const guest = owner === "guest";
  await db.transaction(async (tx) => {
    const created = await tx
      .insert(spaces)
      .values({ id: owner })
      .onConflictDoNothing()
      .returning();
    if (!created.length && !reset) return;
    const updated = new Date();
    if (reset && guest) {
      await tx
        .update(spaces)
        .set({ reset: updated })
        .where(eq(spaces.id, owner));
      await tx.delete(items).where(eq(items.owner, owner));
    }
    const parent = crypto.randomUUID();
    await tx
      .insert(items)
      .values({ id: parent, owner, name: "Getting started", updated });
    await tx
      .insert(items)
      .values(
        catalog
          .slice(0, guest ? catalog.length : 3)
          .map((r) => ({
            id: crypto.randomUUID(),
            owner,
            name: r.name,
            run: r.id,
            parent,
            updated,
          })),
      );
  });
}
export async function workspace(owner: string) {
  const read = () => db.query.spaces.findFirst({ where: eq(spaces.id, owner) });
  let space = await read();
  if (!space) {
    await provision(owner);
    space = await read();
  }
  const list = await db
    .select()
    .from(items)
    .where(eq(items.owner, owner))
    .orderBy(desc(items.updated));
  return {
    space: space!,
    entries: list.map((x) => ({ ...x, updated: x.updated.toISOString() })),
  };
}
export async function findRun(id: string) {
  return (await db.query.runs.findFirst({ where: eq(runs.id, id) }))?.data;
}
