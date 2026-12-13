import { existsSync, readFileSync } from "node:fs";
import { sql } from "drizzle-orm";
import { catalog } from "../src/server/runs/model";
async function seed() {
  if (existsSync(".env")) process.loadEnvFile();
  const { db } = await import("../src/server/db");
  const { runs } = await import("../src/server/db/schema");
  const { provision } = await import("../src/server/runs/workspace");
  await db.transaction(async (tx) => {
    for (const statement of readFileSync("drizzle/0001_site.sql", "utf8").split(
      ";",
    ))
      if (statement.trim()) await tx.execute(sql.raw(statement));
    for (const data of catalog)
      await tx
        .insert(runs)
        .values({ id: data.id, data })
        .onConflictDoUpdate({ target: runs.id, set: { data } });
  });
  await provision("guest", true);
}
seed()
  .then(() => process.exit(0))
  .catch((e) => {
    console.error(e);
    process.exit(1);
  });
