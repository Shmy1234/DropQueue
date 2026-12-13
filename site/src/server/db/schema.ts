import {
  pgTable,
  text,
  integer,
  timestamp,
  boolean,
  jsonb,
  primaryKey,
} from "drizzle-orm/pg-core";
import type { Run } from "../runs/model";
const id = () => text().primaryKey();
const date = () => timestamp({ withTimezone: true }).notNull();
const userId = () =>
  text()
    .notNull()
    .references(() => user.id, { onDelete: "cascade" });
export const user = pgTable("site_user", {
  id: id(),
  name: text().notNull(),
  email: text().unique().notNull(),
  emailVerified: boolean().notNull(),
  image: text(),
  createdAt: date(),
  updatedAt: date(),
});
export const session = pgTable("site_session", {
  id: id(),
  token: text().unique().notNull(),
  userId: userId(),
  expiresAt: date(),
  createdAt: date(),
  updatedAt: date(),
  ipAddress: text(),
  userAgent: text(),
});
export const account = pgTable("site_account", {
  id: id(),
  userId: userId(),
  accountId: text().notNull(),
  providerId: text().notNull(),
  accessToken: text(),
  refreshToken: text(),
  idToken: text(),
  accessTokenExpiresAt: timestamp(),
  refreshTokenExpiresAt: timestamp(),
  scope: text(),
  password: text(),
  createdAt: date(),
  updatedAt: date(),
});
export const verification = pgTable("site_verification", {
  id: id(),
  identifier: text().notNull(),
  value: text().notNull(),
  expiresAt: date(),
  createdAt: date(),
  updatedAt: date(),
});
export const runs = pgTable("site_run", {
  id: id(),
  data: jsonb().$type<Run>().notNull(),
});
export const spaces = pgTable("site_workspace", {
  id: id(),
  admin: boolean().default(false).notNull(),
  reset: timestamp({ withTimezone: true }),
  revision: integer().default(0).notNull(),
});
export const items = pgTable("site_item", {
  id: id(),
  owner: text()
    .notNull()
    .references(() => spaces.id),
  name: text().notNull(),
  parent: text(),
  run: text().references(() => runs.id),
  star: boolean().default(false).notNull(),
  updated: date(),
});
export const usage = pgTable(
  "site_usage",
  {
    key: text().notNull(),
    period: text().notNull(),
    count: integer().notNull(),
  },
  (t) => [primaryKey({ columns: [t.key, t.period] })],
);
