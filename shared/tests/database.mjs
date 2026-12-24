// Applies the migrations to an empty SQLite database, the engine behind D1, then runs the
// statements it gets as JSON. Prints one result for each: its rows, or the error.

import { readdirSync, readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";

const migrations = new URL("../../api/migrations/", import.meta.url);
const database = new DatabaseSync(":memory:");
for (const file of readdirSync(migrations).sort()) {
  database.exec(readFileSync(new URL(file, migrations), "utf8"));
}

const results = JSON.parse(readFileSync(0, "utf8")).map(({ sql, values }) => {
  try {
    return { rows: database.prepare(sql).all(...values) };
  } catch (error) {
    return { error: error.message };
  }
});
console.log(JSON.stringify(results));
