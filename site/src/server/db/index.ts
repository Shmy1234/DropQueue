import { drizzle } from "drizzle-orm/postgres-js";
import { drizzle as neon } from "drizzle-orm/neon-serverless";
import postgres from "postgres";
import { Pool } from "@neondatabase/serverless";
import * as schema from "./schema";
const url = process.env.DATABASE_URL!;
function local() {
  return drizzle(postgres(url, { max: 3, idle_timeout: 5 }), { schema });
}
export const db = ["localhost", "127.0.0.1"].includes(new URL(url).hostname)
  ? local()
  : (neon(new Pool({ connectionString: url }), {
      schema,
    }) as unknown as ReturnType<typeof local>);
