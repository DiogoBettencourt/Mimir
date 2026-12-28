// Checks that what is in the database stays when a migration makes a table anew. Uses the SQLite in
// Node.js, the engine behind D1.

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";

const MIGRATIONS = new URL("../migrations/", import.meta.url);

test("games from before there were kill teams stay as they were", () => {
  const database = new DatabaseSync(":memory:");
  const files = readdirSync(MIGRATIONS).sort();
  const first = files.findIndex((file) => file.startsWith("0007"));
  const apply = (names) => names.forEach((file) => database.exec(readFileSync(new URL(file, MIGRATIONS), "utf8")));
  apply(files.slice(0, first));
  database.exec(`
    INSERT INTO users VALUES ('ansel', '1', 'Ansel', 1), ('bram', '2', 'Bram', 1);
    INSERT INTO campaigns (id, name, template, created_at) VALUES ('war', 'Ember war', 'conquest', 1);
    INSERT INTO memberships VALUES ('war', 'ansel', 1), ('war', 'bram', 1);
    INSERT INTO factions VALUES ('one', 'war', 'One', '#ffffff'), ('other', 'war', 'Other', '#000000');
    INSERT INTO systems VALUES ('star', 'war', 'Star', 0, 0, 0);
    INSERT INTO planets VALUES ('planet', 'war', 'star', 'one', 'Hoarfall', 'ice', 1, 0, 0, 1, 1);
    INSERT INTO next_games VALUES ('next', 'war', 'planet', 'one', 'other');
    INSERT INTO battles VALUES
      ('z', 'war', 'planet', 'one', 'other', 'side_a', 'one', 'First', 'ansel', 5, 'bram', 6),
      ('a', 'war', 'planet', 'other', 'one', 'draw', NULL, 'Second', 'bram', 5, NULL, NULL);
  `);
  const all = () => ["planets", "next_games", "battles"].map((table) =>
    database.prepare(`SELECT * FROM ${table} ORDER BY rowid`).all());
  const before = all();
  apply(files.slice(first));
  all().forEach((rows, table) => {
    assert.equal(rows.length, before[table].length);
    rows.forEach((row, index) => {
      const old = before[table][index];
      // The same, in the same order, and nothing in the new columns.
      for (const [column, value] of Object.entries(row)) assert.equal(value, old[column] ?? null, column);
      assert.deepEqual(Object.keys(old).filter((column) => !(column in row)), []);
    });
  });
  assert.deepEqual(database.prepare("PRAGMA foreign_key_check").all(), []);
});

test("changes of teams can still be undone without the links that they had", () => {
  const database = new DatabaseSync(":memory:");
  const files = readdirSync(MIGRATIONS).sort();
  const last = files.findIndex((file) => file.startsWith("0011"));
  const apply = (names) => names.forEach((file) => database.exec(readFileSync(new URL(file, MIGRATIONS), "utf8")));
  apply(files.slice(0, last));
  const team = { id: "lamps", campaign_id: "war", faction_id: "one", owner_id: "ansel", name: "Lamps", kind: "", ktdash: "https://example.org", story: "", created_at: 1, sheet_id: null };
  database.exec(`
    INSERT INTO users VALUES ('ansel', '1', 'Ansel', 1);
    INSERT INTO campaigns (id, name, template, created_at) VALUES ('war', 'Ember war', 'conquest', 1);
    INSERT INTO memberships VALUES ('war', 'ansel', 1);
    INSERT INTO factions VALUES ('one', 'war', 'One', '#ffffff');
  `);
  const names = Object.keys(team);
  database.prepare(`INSERT INTO teams (${names}) VALUES (${names.map(() => "?")})`).run(...Object.values(team));
  const log = database.prepare("INSERT INTO changes (id, campaign_id, user_id, made_at, kind, thing_id, old, new) VALUES (?, 'war', 'ansel', 1, ?, 'thing', ?, ?)");
  log.run("added", "team", null, JSON.stringify(team));
  log.run("removed", "team", JSON.stringify(team), null);
  log.run("other", "planet", '{"name":"Hoarfall"}', '{"name":"Rime"}');
  apply(files.slice(last));
  const { ktdash, ...rest } = team;
  assert.deepEqual({ ...database.prepare("SELECT * FROM teams").get() }, rest);
  const changes = database.prepare("SELECT old, new FROM changes ORDER BY number").all();
  assert.deepEqual(changes.map(({ old, new: now }) => [JSON.parse(old), JSON.parse(now)]), [
    [null, rest], [rest, null], [{ name: "Hoarfall" }, { name: "Rime" }],
  ]);
});
