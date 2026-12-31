// Checks what a migration does to a database that is in use. Uses the SQLite in Node.js, the engine
// behind D1.

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";

const MIGRATIONS = new URL("../migrations/", import.meta.url);

test("a campaign from before the galaxy still opens, without its old planets", () => {
  const database = new DatabaseSync(":memory:");
  const files = readdirSync(MIGRATIONS).sort();
  const last = files.findIndex((file) => file.startsWith("0015"));
  const apply = (names) => names.forEach((file) => database.exec(readFileSync(new URL(file, MIGRATIONS), "utf8")));
  apply(files.slice(0, last));
  database.exec(`
    INSERT INTO users VALUES ('ansel', '1', 'Ansel', 1), ('bram', '2', 'Bram', 1);
    INSERT INTO campaigns (id, name, template, created_at) VALUES ('war', 'Ember war', 'conquest', 1);
    INSERT INTO memberships VALUES ('war', 'ansel', 1), ('war', 'bram', 1);
    INSERT INTO factions VALUES ('one', 'war', 'One', '#ffffff'), ('other', 'war', 'Other', '#000000');
    INSERT INTO systems VALUES ('star', 'war', 'Star', 0, 0, 0), ('end', 'war', 'End', 1, 0, 0);
    INSERT INTO routes VALUES ('war', 'end', 'star');
    INSERT INTO teams (id, campaign_id, faction_id, owner_id, name, kind, story, created_at) VALUES
      ('lamps', 'war', 'one', 'ansel', 'The Lamplighters', '', '', 1), ('cogs', 'war', 'other', 'bram', 'Ninth Cog', '', '', 1);
    INSERT INTO planets VALUES ('planet', 'war', 'star', 'one', 'Hoarfall', 'ice', 1, 0, 0, 1, 1, 'lamps');
    INSERT INTO next_games (id, campaign_id, planet_id, side_a_id, side_b_id, team_a_id, team_b_id) VALUES
      ('next', 'war', 'planet', 'one', 'other', 'lamps', 'cogs');
    INSERT INTO battles (id, campaign_id, planet_id, side_a_id, side_b_id, outcome, story, reported_by_id, reported_at) VALUES
      ('game', 'war', 'planet', 'one', 'other', 'draw', 'First', 'ansel', 5);
    INSERT INTO changes (id, campaign_id, user_id, made_at, kind, thing_id, new) VALUES
      ('change', 'war', 'ansel', 5, 'battle', 'game', '{}');
    INSERT INTO lore_entries (id, campaign_id, author_id, kind, title, body, visibility, links, created_at, updated_at) VALUES
      ('tale', 'war', 'ansel', 'story', 'Tale', 'Text', 'public', '[{"kind":"planet","id":"planet"},{"kind":"team","id":"lamps"}]', 1, 1);
  `);
  apply(files.slice(last));
  const all = (table) => database.prepare(`SELECT * FROM ${table} ORDER BY rowid`).all();
  assert.deepEqual(all("teams").map(({ name }) => name), ["The Lamplighters", "Ninth Cog"]);
  // Each faction keeps the sign that it had by its place in the list.
  assert.deepEqual(all("factions").map(({ sign }) => sign), ["flame", "lantern"]);
  assert.deepEqual(JSON.parse(all("lore_entries")[0].links), [{ kind: "team", id: "lamps" }]);
  for (const table of ["next_games", "battles", "changes"]) assert.deepEqual(all(table), [], table);
  assert.deepEqual(all("galaxy_entries").map(({ deed }) => JSON.parse(deed)), [{ type: "begin", system: "DBBJ-009P-P00E" }]);
  assert.deepEqual(database.prepare("PRAGMA foreign_key_check").all(), []);
});

test("each campaign from before Wars gets one of its own, with its players", () => {
  const database = new DatabaseSync(":memory:");
  const files = readdirSync(MIGRATIONS).sort();
  const last = files.findIndex((file) => file.startsWith("0022"));
  const apply = (names) => names.forEach((file) => database.exec(readFileSync(new URL(file, MIGRATIONS), "utf8")));
  apply(files.slice(0, last));
  database.exec(`
    INSERT INTO users VALUES ('ansel', '1', 'Ansel', 1), ('bram', '2', 'Bram', 1);
    INSERT INTO campaigns (id, name, template, description, created_at) VALUES
      ('ember', 'Ember war', 'conquest', 'For the gate', 1), ('ice', 'Ice war', 'conquest', '', 2);
    INSERT INTO memberships VALUES ('ember', 'ansel', 1), ('ember', 'bram', 3), ('ice', 'bram', 2);
  `);
  // Only this one, because later ones can change what it made.
  apply([files[last]]);
  const all = (sql) => database.prepare(sql).all().map((row) => ({ ...row }));
  assert.deepEqual(all("SELECT campaigns.name, description, wars.name AS war, wars.created_at FROM campaigns JOIN wars ON wars.id = war_id ORDER BY campaigns.id"), [
    { name: "Ember war", description: "For the gate", war: "Ember war", created_at: 1 },
    { name: "Ice war", description: "", war: "Ice war", created_at: 2 },
  ]);
  assert.deepEqual(all("SELECT campaigns.id, user_id, joined_at FROM war_players JOIN campaigns USING (war_id) ORDER BY campaigns.id, joined_at"), [
    { id: "ember", user_id: "ansel", joined_at: 1 }, { id: "ember", user_id: "bram", joined_at: 3 }, { id: "ice", user_id: "bram", joined_at: 2 },
  ]);
  assert.deepEqual(all("PRAGMA foreign_key_check"), []);
});

test("the galaxy of a campaign becomes that of its War, after the start of the campaign", () => {
  const database = new DatabaseSync(":memory:");
  const files = readdirSync(MIGRATIONS).sort();
  const last = files.findIndex((file) => file.startsWith("0023"));
  const apply = (names) => names.forEach((file) => database.exec(readFileSync(new URL(file, MIGRATIONS), "utf8")));
  apply(files.slice(0, last));
  const setting = (home) => JSON.stringify({ type: "setting", setting: {
    name: "Own", home, landmarks: [{ name: "Elsewhere", address: "DBBJ-009P-P001" }, { name: "Hearth", address: "DBBJ-009P-P002" }],
  } });
  const row = (id, number, deed) => JSON.stringify({ id, campaign_id: "ember", number, player_id: "bram", made_at: 5, deed });
  const warp = '{"type":"warp","on":true}';
  database.exec(`
    INSERT INTO users VALUES ('ansel', '1', 'Ansel', 1), ('bram', '2', 'Bram', 1);
    INSERT INTO wars VALUES ('fire', 'Fire', 1), ('ice', 'Ice', 2);
    INSERT INTO campaigns (id, war_id, name, template, created_at) VALUES
      ('ember', 'fire', 'Ember', 'conquest', 1), ('frost', 'ice', 'Frost', 'conquest', 2);
    INSERT INTO memberships VALUES ('ember', 'ansel', 3), ('ember', 'bram', 1), ('frost', 'ansel', 2);
    INSERT INTO galaxy_entries (id, campaign_id, number, player_id, made_at, deed) VALUES
      ('a', 'ember', 1, 'bram', 5, '${setting("Elsewhere")}'), ('b', 'ember', 2, 'bram', 5, '${setting("Hearth")}'),
      ('c', 'ember', 4, 'bram', 5, '${warp}'), ('d', 'frost', 1, 'ansel', 6, '${warp}');
    INSERT INTO changes (id, campaign_id, user_id, made_at, kind, thing_id, old, new) VALUES
      ('added', 'ember', 'bram', 5, 'deed', 'c', NULL, '${row("c", 4, warp)}'),
      ('removed', 'ember', 'bram', 5, 'deed', 'gone', '${row("gone", 3, warp)}', NULL),
      ('team', 'ember', 'bram', 5, 'team', 'x', NULL, '{"number":4}');
  `);
  apply([files[last]]);
  const all = (sql) => database.prepare(sql).all().map((row) => ({ ...row }));
  const entries = all("SELECT war_id, campaign_id, number, player_id, made_at, deed FROM galaxy_entries ORDER BY campaign_id, number");
  const about = entries.map(({ deed, ...rest }) => [...Object.values(rest), JSON.parse(deed).system ?? JSON.parse(deed).type]);
  assert.deepEqual(about, [
    ["fire", "ember", 1, "bram", 1, "DBBJ-009P-P002"], ["fire", "ember", 2, "bram", 5, "setting"],
    ["fire", "ember", 3, "bram", 5, "setting"], ["fire", "ember", 5, "bram", 5, "warp"],
    ["ice", "frost", 1, "ansel", 2, "DBBJ-009P-P00E"], ["ice", "frost", 2, "ansel", 6, "warp"],
  ]);
  // The log agrees with the table, which an undo compares.
  const [added, removed, team] = all("SELECT old, new FROM changes ORDER BY rowid");
  assert.equal(added.old, null);
  assert.deepEqual(JSON.parse(added.new), all("SELECT * FROM galaxy_entries WHERE id = 'c'")[0]);
  assert.equal(removed.new, null);
  assert.deepEqual([JSON.parse(removed.old).number, JSON.parse(removed.old).war_id], [4, "fire"]);
  assert.deepEqual(team, { old: null, new: '{"number":4}' });
  assert.throws(() => database.exec("INSERT INTO campaigns (id, name, template, created_at) VALUES ('lost', 'Lost', 'conquest', 1)"), /needs a War/);
  assert.throws(() => database.exec("UPDATE campaigns SET war_id = NULL"), /needs a War/);
  assert.deepEqual(all("PRAGMA foreign_key_check"), []);
});
