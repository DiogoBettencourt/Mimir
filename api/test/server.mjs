// Builds the server and checks it in Cloudflare's local runtime, with an empty database and a
// stand-ins for the built web app and for Discord.

import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createTestHarness, experimental_readRawConfig } from "wrangler";
import { CLIENT, agree, broken, install } from "./discord.mjs";

const PAGE = "<!doctype html><title>Web app</title>";
const SCRIPT = "export {};";
const SETUP_CODE = "a long setup code";
const SESSION = "__Host-session";
const ATTEMPT = "__Host-sign-in";
const DAY = 24 * 60 * 60;

let web;
let server;
let database;

before(async () => {
  delete process.env.MIMIR_DEBUG_LOGIN;
  install();
  web = await mkdtemp(join(tmpdir(), "mimir-web-"));
  await writeFile(join(web, "index.html"), PAGE);
  await writeFile(join(web, "app.js"), SCRIPT);

  // The real settings, except for the folder of the web app and the secrets.
  const root = fileURLToPath(new URL("../", import.meta.url));
  const { rawConfig } = experimental_readRawConfig({ config: join(root, "wrangler.toml") });
  const config = {
    ...rawConfig,
    assets: { ...rawConfig.assets, directory: web },
  };
  // These replace the real ones in `.dev.vars`, if there are any.
  const secrets = { ...CLIENT, SETUP_CODE };
  server = createTestHarness({ root, workers: [{ config, secrets }] });
  await server.listen();
  database = (await server.getWorker().getEnv()).DB;
});

after(async () => {
  await server?.close();
  await rm(web, { recursive: true, force: true });
});

/** A request from a page of the app itself, unless the headers say otherwise. */
function post(path, { headers, ...options } = {}) {
  return server.fetch(path, {
    method: "POST",
    redirect: "manual",
    headers: { "sec-fetch-site": "same-origin", ...headers },
    ...options,
  });
}

/** The cookies that a response sets, by name, with their rules. */
function cookies(response) {
  return Object.fromEntries(
    response.headers.getSetCookie().map((cookie) => {
      const [, name, value, rules] = cookie.match(/^([^=]+)=([^;]*); (.*)$/);
      return [name, { value, rules }];
    }),
  );
}

/** Presses the button on the sign-in screen. */
async function leave(invite = "") {
  const response = await post("/api/auth/discord", { body: new URLSearchParams({ invite }) });
  assert.equal(response.status, 303);
  return {
    page: response.headers.get("location"),
    cookie: `${ATTEMPT}=${cookies(response)[ATTEMPT].value}`,
  };
}

function comeBack(address, cookie) {
  return server.fetch(address, { redirect: "manual", headers: cookie ? { cookie } : {} });
}

/** Signs in, and returns the response that ends it. */
async function signIn(person, invite) {
  const { page, cookie } = await leave(invite);
  return comeBack(agree(page, person), cookie);
}

/** The session cookie from a response that signed someone in. */
function session(response) {
  assert.equal(response.status, 303);
  assert.equal(response.headers.get("location"), "/");
  return `${SESSION}=${cookies(response)[SESSION].value}`;
}

const me = (cookie) => server.fetch("/api/me", { headers: cookie ? { cookie } : {} });

/** Checks that nobody was signed in, and that the sign-in screen can say why. */
function assertRefused(response, problem) {
  assert.equal(response.status, 303);
  assert.equal(response.headers.get("location"), `/sign-in?problem=${problem}`);
  const set = cookies(response);
  assert.deepEqual(Object.keys(set), [ATTEMPT]);
  assert.match(set[ATTEMPT].rules, /Max-Age=0/);
}

const count = async (table) =>
  (await database.prepare(`SELECT count(*) AS count FROM ${table}`).first()).count;

const hash = (text) => createHash("sha256").update(text).digest("base64url");
const now = () => Math.floor(Date.now() / 1000);

/** Has a player create an invite code, which leads into a War if there is one. */
async function invite(cookie, war) {
  const path = war ? `/api/wars/${war}/invites` : "/api/invites";
  const response = await post(path, { headers: { cookie } });
  assert.equal(response.status, 200);
  const { code, expires_at } = await response.json();
  assert.match(code, /^([0-9A-HJKMNP-TV-Z]{4}-){3}[0-9A-HJKMNP-TV-Z]{4}$/);
  assert.ok(Math.abs(expires_at - now() - 30 * DAY) < 60);
  return code;
}

async function openInvites(cookie) {
  const response = await server.fetch("/api/invites", { headers: { cookie } });
  assert.equal(response.status, 200);
  return response.json();
}

const cancel = (id, cookie) =>
  post(`/api/invites/${id}`, { method: "DELETE", headers: cookie ? { cookie } : {} });

/** As if an hour passed, so that people can try codes again. */
const forgetGuesses = () => database.prepare("DELETE FROM invite_guesses").run();

const ANSEL = { id: "1234567890123456789", username: "ansel", global_name: "Ansel" };
const BRAM = { id: "1234567890123456790", username: "bram", global_name: null };
const CATO = { id: "1234567890123456791", username: "cato", global_name: "Cato" };
const DARA = { id: "1234567890123456792", username: "dara", global_name: "Dara" };

/** Checks that the response is an error in the format of `ApiError` in `shared`. */
async function assertError(response, status, code) {
  assert.equal(response.status, status);
  assert.equal(response.headers.get("content-type"), "application/json");
  const body = await response.json();
  assert.deepEqual(Object.keys(body).sort(), ["code", "message"]);
  assert.equal(body.code, code);
  assert.ok(body.message);
  return body;
}

test("the debug sign-in is not part of the server", async () => {
  // This is what `wrangler deploy` would send too. The tests in debug.mjs find the text.
  const built = await readFile(new URL("../build/index_bg.wasm", import.meta.url));
  assert.ok(!built.includes("debug sign-in"));
  assert.ok(!built.includes("Debug code"));
  // The same answer as for any other address that does not exist.
  await assertError(await server.fetch("/api/auth/debug"), 401, "signed_out");
});

test("a fault is reported without its details", async () => {
  // The tables do not exist yet.
  const { message } = await assertError(await server.fetch("/api/health"), 500, "internal");
  assert.doesNotMatch(message, /users|table|SQL/i);
});

test("the migrations apply to a D1 database", async () => {
  await server.getWorker().applyD1Migrations("DB");
  const response = await server.fetch("/api/health");
  assert.equal(response.status, 200);
  assert.deepEqual(await response.json(), { ok: true });
});

test("the database refuses rows that point to nothing", async () => {
  const insert = database
    .prepare("INSERT INTO war_players (war_id, user_id, joined_at) VALUES (?, ?, ?)")
    .bind("no-war", "no-user", 0);
  await assert.rejects(insert.run(), /FOREIGN KEY/);
});

test("without an account, unknown API addresses are like all others", async () => {
  await assertError(await server.fetch("/api/"), 401, "signed_out");
  await assertError(await server.fetch("/api/nothing/here"), 401, "signed_out");
  await assertError(await post("/api/health"), 401, "signed_out");
});

test("other addresses give the web files, or else the web app", async () => {
  assert.equal(await (await server.fetch("/app.js")).text(), SCRIPT);
  for (const address of ["/", "/planets/some-planet"]) {
    const response = await server.fetch(address);
    assert.equal(response.status, 200);
    assert.equal(await response.text(), PAGE);
  }
});

test("requests from other websites cannot change anything", async () => {
  for (const site of ["cross-site", "same-site", "none", ""]) {
    for (const path of ["/api/auth/discord", "/api/auth/sign-out"]) {
      const response = await post(path, { headers: { "sec-fetch-site": site } });
      assert.deepEqual(cookies(response), {});
      await assertError(response, 403, "forbidden");
    }
  }
  await assertError(await server.fetch("/api/auth/sign-out", { method: "POST" }), 403, "forbidden");
});

test("a new account needs an invite code", async () => {
  assertRefused(await signIn(ANSEL), "invite_needed");
  assertRefused(await signIn(ANSEL, "a wrong code"), "invite_refused");
  assert.equal(await count("users"), 0);
});

test("the setup code admits only the first account", async () => {
  const cookie = session(await signIn(ANSEL, ` ${SETUP_CODE} `));
  const response = await me(cookie);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("cache-control"), "no-store");
  const { id, created_at, ...user } = await response.json();
  assert.deepEqual(user, { discord_id: ANSEL.id, name: "Ansel" });
  assert.match(id, /^[\w-]{43}$/);
  assert.ok(Math.abs(created_at - now()) < 60);

  assertRefused(await signIn(BRAM, SETUP_CODE), "invite_refused");
  assert.equal(await count("users"), 1);
});

test("an account can sign in again without a code, and keeps up with its name", async () => {
  const cookie = session(await signIn({ ...ANSEL, global_name: "Ansel the Grey" }));
  assert.equal((await (await me(cookie)).json()).name, "Ansel the Grey");
  assert.equal(await count("users"), 1);
});

test("an invite code admits one account", async () => {
  const code = await invite(session(await signIn(ANSEL)));
  // As typed on a phone.
  const cookie = session(await signIn(BRAM, code.toLowerCase().replaceAll("-", " ")));
  // Without a name of their own choice, players have their username.
  assert.equal((await (await me(cookie)).json()).name, "bram");
  assertRefused(await signIn(CATO, code), "invite_refused");
});

test("an account does not use up an invite code", async () => {
  const cookie = session(await signIn(ANSEL));
  const code = await invite(cookie);
  session(await signIn(BRAM, code));
  assert.equal((await openInvites(cookie)).length, 1);
});

test("an invite code expires", async () => {
  const cookie = session(await signIn(ANSEL));
  const code = await invite(cookie);
  await database.prepare("UPDATE invites SET expires_at = ?").bind(now()).run();
  assertRefused(await signIn(CATO, code), "invite_refused");
  assert.deepEqual(await openInvites(cookie), []);
});

test("a hash from a backup does not work as an invite code", async () => {
  const code = await invite(session(await signIn(ANSEL)));
  const stored = hash(code.replaceAll("-", ""));
  assert.ok(await database.prepare("SELECT 1 FROM invites WHERE code_hash = ?").bind(stored).first());
  assertRefused(await signIn(CATO, stored), "invite_refused");
  const { page, cookie } = await leave();
  assertRefused(await comeBack(agree(page, CATO), cookie + stored), "expired");
  assertRefused(await comeBack(agree(page, CATO), cookie + Buffer.from(stored).toString("base64url")), "invite_refused");
});

test("every player can see and cancel the open invite codes", async () => {
  await database.prepare("DELETE FROM invites WHERE used_by_id IS NULL").run();
  const [ansel, bram] = [session(await signIn(ANSEL)), session(await signIn(BRAM))];
  const code = await invite(ansel);
  const [open, ...others] = await openInvites(bram);
  assert.equal(others.length, 0);
  assert.deepEqual(Object.keys(open).sort(), ["created_by", "expires_at", "hint", "id"]);
  assert.equal(open.created_by, "Ansel");
  assert.equal(open.hint, code.slice(0, 4));

  assert.equal((await cancel(open.id, bram)).status, 204);
  assert.deepEqual(await openInvites(ansel), []);
  assertRefused(await signIn(CATO, code), "invite_refused");
  await assertError(await cancel(open.id, bram), 404, "not_found");
});

test("a used invite code cannot be cancelled", async () => {
  const { id } = await database.prepare("SELECT id FROM invites WHERE used_at > 0").first();
  await assertError(await cancel(id, session(await signIn(ANSEL))), 404, "not_found");
});

test("invite codes are only for players", async () => {
  await assertError(await server.fetch("/api/invites"), 401, "signed_out");
  await assertError(await post("/api/invites"), 401, "signed_out");
  await assertError(await cancel("any"), 401, "signed_out");
});

test("wrong guesses are limited for each person", async () => {
  await forgetGuesses();
  const code = await invite(session(await signIn(ANSEL)));
  const tries = await Promise.all(Array.from({ length: 7 }, () => signIn(CATO, "a wrong code")));
  const count = (problem) =>
    tries.filter((response) => response.headers.get("location").endsWith(problem)).length;
  assert.equal(count("invite_refused"), 5);
  assert.equal(count("too_many_guesses"), 2);
  // Not even the right one works now, or guessing would go on.
  assertRefused(await signIn(CATO, code), "too_many_guesses");
  assertRefused(await signIn(DARA, "a wrong code"), "invite_refused");
  // Players do not need a code.
  session(await signIn(BRAM, "a wrong code"));

  await database.prepare("UPDATE invite_guesses SET guessed_at = guessed_at - 3600").run();
  assertRefused(await signIn(CATO, "a wrong code"), "invite_refused");
  await forgetGuesses();
});

test("a code that is too long is refused", async () => {
  const response = await post("/api/auth/discord", {
    body: new URLSearchParams({ invite: "x".repeat(201) }),
  });
  assertRefused(response, "invite_refused");
});

test("two people cannot use the same invite code at the same time", async () => {
  const code = await invite(session(await signIn(ANSEL)));
  const before = await count("users");
  const responses = await Promise.all([CATO, DARA].map((person) => signIn(person, code)));
  const places = responses.map((response) => response.headers.get("location")).sort();
  assert.deepEqual(places, ["/", "/sign-in?problem=invite_refused"]);
  assert.equal(await count("users"), before + 1);
});

test("only the browser that started to sign in can finish it", async () => {
  const mine = await leave();
  const other = await leave();
  const back = agree(mine.page, ANSEL);
  assertRefused(await comeBack(back), "expired");
  assertRefused(await comeBack(back, other.cookie), "expired");
  assertRefused(await comeBack(back, `${ATTEMPT}=`), "expired");
  assertRefused(await comeBack(back, `${ATTEMPT}=..`), "expired");

  const without = new URL(back);
  without.searchParams.delete("state");
  assertRefused(await comeBack(without, mine.cookie), "expired");
  assertRefused(await comeBack(without, `${ATTEMPT}=..`), "expired");

  // None of this used up the real one, which then works once.
  session(await comeBack(back, mine.cookie));
  assertRefused(await comeBack(back, mine.cookie), "failed");
});

test("every attempt has its own secrets", async () => {
  const values = [await leave(), await leave()].flatMap(({ page, cookie }) => {
    const { state, code_challenge } = Object.fromEntries(new URL(page).searchParams);
    const [ours, verifier] = cookie.split("=")[1].split(".");
    assert.equal(ours, state);
    assert.equal(hash(verifier), code_challenge);
    assert.ok(!page.includes(verifier));
    return [state, verifier];
  });
  assert.equal(new Set(values).size, 4);
  for (const value of values) assert.match(value, /^[\w-]{43}$/);
});

test("Discord does not see the invite code", async () => {
  const { page } = await leave("bram's code");
  assert.doesNotMatch(decodeURIComponent(page), /bram|YnJhbS/);
});

test("saying no at Discord leads back to the sign-in screen", async () => {
  const { page, cookie } = await leave();
  const { redirect_uri, state } = Object.fromEntries(new URL(page).searchParams);
  const refuse = (error) =>
    comeBack(`${redirect_uri}?${new URLSearchParams({ error, state })}`, cookie);
  assertRefused(await refuse("access_denied"), "cancelled");
  assertRefused(await refuse("invalid_scope"), "failed");
});

test("a fault at Discord leads back to the sign-in screen", async () => {
  broken.push(new Response("Down", { status: 503 }));
  assertRefused(await signIn(ANSEL), "failed");
  broken.push(new Response("<html>"));
  assertRefused(await signIn(ANSEL), "failed");
  assert.equal(broken.length, 0);
});

test("the cookies are out of reach of scripts and other websites", async () => {
  const started = await post("/api/auth/discord", { body: new URLSearchParams() });
  const rules = "Path=/; Secure; HttpOnly; SameSite=Lax";
  assert.equal(cookies(started)[ATTEMPT].rules, `Max-Age=600; ${rules}`);

  const set = cookies(await signIn(ANSEL));
  assert.equal(set[SESSION].rules, `Max-Age=${30 * DAY}; ${rules}`);
  assert.equal(set[ATTEMPT].rules, `Max-Age=0; ${rules}`);
});

test("the database has only hashes of the secrets", async () => {
  const cookie = session(await signIn(ANSEL));
  const token = cookie.split("=")[1];
  const { results } = await database.prepare("SELECT token_hash FROM sessions").all();
  const hashes = results.map(({ token_hash }) => token_hash);
  assert.ok(hashes.includes(hash(token)));
  assert.ok(!hashes.includes(token));
  // A hash from a backup is not a way in.
  await assertError(await me(`${SESSION}=${hash(token)}`), 401, "signed_out");
});

test("only a session gives access", async () => {
  await assertError(await me(), 401, "signed_out");
  await assertError(await me(`${SESSION}=`), 401, "signed_out");
  await assertError(await me(`${SESSION}=made-up`), 401, "signed_out");
});

test("a session expires, and is removed when someone signs in", async () => {
  const cookie = session(await signIn(ANSEL));
  assert.equal((await me(cookie)).status, 200);
  const token = hash(cookie.split("=")[1]);
  await database
    .prepare("UPDATE sessions SET expires_at = ? WHERE token_hash = ?")
    .bind(now(), token)
    .run();
  await assertError(await me(cookie), 401, "signed_out");

  session(await signIn(BRAM));
  const left = database.prepare("SELECT 1 FROM sessions WHERE token_hash = ?").bind(token);
  assert.equal(await left.first(), null);
});

test("signing out ends the session of this browser only", async () => {
  const [here, elsewhere] = [session(await signIn(ANSEL)), session(await signIn(ANSEL))];
  const response = await post("/api/auth/sign-out", { headers: { cookie: here } });
  assert.equal(response.status, 204);
  assert.match(cookies(response)[SESSION].rules, /Max-Age=0/);
  // The cookie would no longer work if someone had copied it.
  await assertError(await me(here), 401, "signed_out");
  assert.equal((await me(elsewhere)).status, 200);
  assert.equal((await post("/api/auth/sign-out")).status, 204);
});

/** Adds a row to a table. */
const add = (table, row) =>
  database
    .prepare(
      `INSERT INTO ${table} (${Object.keys(row)}) VALUES (${Object.keys(row).map(() => "?")})`,
    )
    .bind(...Object.values(row))
    .run();

/** Ansel, Bram and Dara play in "ours", and Cato in "theirs". Returns their session cookies. */
async function campaigns() {
  const people = { ansel: ANSEL, bram: BRAM, cato: CATO, dara: DARA };
  const cookies = {};
  const ids = {};
  for (const [name, person] of Object.entries(people)) {
    // Only one of Cato and Dara has an account by now.
    const code = cookies.ansel ? await invite(cookies.ansel) : "";
    cookies[name] = session(await signIn(person, code));
    ids[name] = (await (await me(cookies[name])).json()).id;
  }
  if (await database.prepare("SELECT 1 FROM campaigns").first()) return { cookies, ids };

  for (const id of ["ours", "theirs"]) {
    await add("wars", { id: `${id}-war`, name: `The ${id} war`, created_at: 1 });
    await add("campaigns", { id, war_id: `${id}-war`, name: `The ${id} war`, template: "conquest", created_at: 1 });
    await add("factions", { id: `${id}-faction`, war_id: `${id}-war`, name: "Guard", colour: "#ffb040" });
  }
  for (const [name, id] of Object.entries(ids)) {
    const campaign_id = name === "cato" ? "theirs" : "ours";
    await add("war_players", { war_id: `${campaign_id}-war`, user_id: id, joined_at: 1 });
    await add("memberships", { campaign_id, user_id: id, joined_at: 1 });
  }
  const entry = (id, campaign_id, author_id, visibility, shared_with_id = null) =>
    add("lore_entries", {
      id, campaign_id, author_id, visibility, shared_with_id,
      kind: "relic", title: `Title of ${id}`, body: `Text of ${id}`, created_at: 1, updated_at: 1,
    });
  await entry("public", "ours", ids.ansel, "public");
  await entry("private", "ours", ids.ansel, "private");
  await entry("shared", "ours", ids.ansel, "private", ids.bram);
  // Cato is not in the campaign, whatever an entry says.
  await entry("leaked", "ours", ids.ansel, "private", ids.cato);
  await entry("elsewhere", "theirs", ids.cato, "public");
  return { cookies, ids };
}

const get = (path, cookie) => server.fetch(`/api/${path}`, { headers: cookie ? { cookie } : {} });

async function read(path, cookie) {
  const response = await get(path, cookie);
  assert.equal(response.status, 200, path);
  return response.json();
}

const CAMPAIGN_ADDRESSES = ["", "/galaxy", "/lore", "/lore/public", "/lore/private"];

test("campaigns are only for players who are signed in", async () => {
  await campaigns();
  for (const path of ["wars", "wars/ours-war", ...CAMPAIGN_ADDRESSES.map((rest) => `campaigns/ours${rest}`)]) {
    await assertError(await get(path), 401, "signed_out");
  }
});

test("a War or a campaign of others looks like one that does not exist", async () => {
  const { cookies } = await campaigns();
  for (const rest of CAMPAIGN_ADDRESSES) {
    const theirs = await assertError(await get(`campaigns/ours${rest}`, cookies.cato), 404, "not_found");
    const none = await assertError(await get(`campaigns/none${rest}`, cookies.cato), 404, "not_found");
    assert.deepEqual(theirs, none);
  }
  for (const rest of ["", "/invites"]) {
    const theirs = await assertError(await get(`wars/ours-war${rest}`, cookies.cato), 404, "not_found");
    assert.deepEqual(theirs, await assertError(await get(`wars/none${rest}`, cookies.cato), 404, "not_found"));
  }
  assert.deepEqual((await read("wars", cookies.cato)).map(({ war }) => war.id), ["theirs-war"]);
});

test("a member sees the campaign and its players, and nothing of others", async () => {
  const { cookies, ids } = await campaigns();
  assert.deepEqual((await read("wars", cookies.dara)).map(({ war }) => war.id), ["ours-war"]);

  const { campaign, players, war_players, factions } = await read("campaigns/ours", cookies.dara);
  assert.equal(campaign.name, "The ours war");
  assert.deepEqual(players, [
    { id: ids.ansel, name: "Ansel" },
    { id: ids.dara, name: "Dara" },
    { id: ids.bram, name: "bram" },
  ]);
  assert.deepEqual(war_players, players);

  assert.deepEqual(factions.map(({ id }) => id), ["ours-faction"]);
});

test("private lore is only for its author and the player it is shared with", async () => {
  const { cookies } = await campaigns();
  const visible = {
    ansel: ["leaked", "private", "public", "shared"],
    bram: ["public", "shared"],
    dara: ["public"],
  };
  for (const [name, expected] of Object.entries(visible)) {
    const list = await read("campaigns/ours/lore", cookies[name]);
    assert.deepEqual(list.map(({ id }) => id).sort(), expected, name);
    for (const id of expected) {
      const entry = await read(`campaigns/ours/lore/${id}`, cookies[name]);
      assert.equal(entry.body, `Text of ${id}`);
    }
  }
});

test("a hidden entry looks like one that does not exist", async () => {
  const { cookies } = await campaigns();
  const none = await assertError(await get("campaigns/ours/lore/none", cookies.dara), 404, "not_found");
  for (const id of ["private", "shared", "leaked", "elsewhere"]) {
    const response = await get(`campaigns/ours/lore/${id}`, cookies.dara);
    assert.deepEqual(await assertError(response, 404, "not_found"), none);
  }
});

test("unknown addresses and methods are errors for players too", async () => {
  const { cookies } = await campaigns();
  for (const path of ["", "nothing/here", "campaigns/ours/nothing", "campaigns/ours/lore/public/more"]) {
    await assertError(await get(path, cookies.ansel), 404, "not_found");
  }
  const headers = { cookie: cookies.ansel };
  await assertError(await post("/api/campaigns/ours/lore/public", { headers }), 404, "not_found");
});

const undo = (id, cookie) =>
  post(`/api/campaigns/ours/changes/${id}/undo`, { headers: { cookie } });

const rename = (name, cookie, campaign = "ours") =>
  post(`/api/campaigns/${campaign}`, {
    method: "PATCH",
    headers: { cookie },
    body: JSON.stringify({ name }),
  });

const log = (cookie, query = "") => read(`campaigns/ours/changes${query}`, cookie);
const nameOf = async (cookie) => (await read("campaigns/ours", cookie)).campaign.name;
const row = (table, id) => database.prepare(`SELECT * FROM ${table} WHERE id = ?`).bind(id).first();

/** Logs a change as the server does, for things that cannot be changed through it yet. */
let logged = 0;
async function record(kind, thing_id, user_id, old, now_) {
  const id = `change-${(logged += 1)}`;
  const text = (value) => value && JSON.stringify(value);
  await add("changes", {
    id, campaign_id: "ours", user_id, made_at: 1, kind, thing_id,
    old: text(old) ?? null, new: text(now_) ?? null,
  });
  return id;
}

test("a change is logged with who made it, and can be undone and redone", async () => {
  const { cookies, ids } = await campaigns();
  assert.deepEqual(await log(cookies.ansel), []);
  assert.equal((await rename("  The long war ", cookies.ansel)).status, 204);
  // Nothing changes, so there is nothing to log.
  assert.equal((await rename("The long war", cookies.bram)).status, 204);
  const [change, ...others] = await log(cookies.dara);
  assert.equal(others.length, 0);
  const { id, made_at, ...rest } = change;
  assert.ok(Math.abs(made_at - now()) < 60);
  assert.deepEqual(rest, {
    user_id: ids.ansel, kind: "campaign", thing_id: "ours", name: "The long war",
    action: "edited", fields: ["name"], is_undo: false,
  });

  // Any player can undo it.
  assert.equal((await undo(id, cookies.bram)).status, 204);
  assert.equal(await nameOf(cookies.bram), "The ours war");
  const [first] = await log(cookies.dara);
  assert.equal(first.user_id, ids.bram);
  assert.equal(first.is_undo, true);
  await assertError(await undo(id, cookies.bram), 409, "conflict");

  assert.equal((await undo(first.id, cookies.dara)).status, 204);
  assert.equal(await nameOf(cookies.bram), "The long war");
});

test("a change that was changed again cannot be undone before the later one", async () => {
  const { cookies } = await campaigns();
  await rename("One", cookies.ansel);
  await rename("Two", cookies.bram);
  const [two, one] = await log(cookies.ansel);
  await assertError(await undo(one.id, cookies.ansel), 409, "conflict");
  assert.equal(await nameOf(cookies.ansel), "Two");
  assert.equal((await undo(two.id, cookies.ansel)).status, 204);
  assert.equal((await undo(one.id, cookies.ansel)).status, 204);
  assert.equal(await nameOf(cookies.ansel), "The long war");
});

test("two players undoing the same change at once undo it once", async () => {
  const { cookies } = await campaigns();
  await rename("Brief", cookies.ansel);
  const [{ id }, ...before] = await log(cookies.ansel);
  const statuses = await Promise.all([cookies.ansel, cookies.bram].map((c) => undo(id, c)));
  assert.deepEqual(statuses.map(({ status }) => status).sort(), [204, 409]);
  assert.equal((await log(cookies.ansel)).length, before.length + 2);
});

test("a name must be usable", async () => {
  const { cookies } = await campaigns();
  for (const name of ["", "  ", "x".repeat(101), 5]) {
    await assertError(await rename(name, cookies.ansel), 400, "invalid");
  }
});

test("only members can see, make and undo changes", async () => {
  const { cookies } = await campaigns();
  const [{ id }] = await log(cookies.ansel);
  await assertError(await get("campaigns/ours/changes", cookies.cato), 404, "not_found");
  await assertError(await rename("Mine", cookies.cato), 404, "not_found");
  await assertError(await undo(id, cookies.cato), 404, "not_found");
  const elsewhere = await post(`/api/campaigns/theirs/changes/${id}/undo`, {
    headers: { cookie: cookies.cato },
  });
  await assertError(elsewhere, 404, "not_found");
});

test("undo keeps later edits of other fields", async () => {
  const { cookies, ids } = await campaigns();
  const old = await row("factions", "ours-faction");
  const id = await record("faction", old.id, ids.ansel, { ...old, name: "Watch" }, old);
  await database.prepare("UPDATE factions SET colour = '#000000' WHERE id = 'ours-faction'").run();
  assert.equal((await undo(id, cookies.dara)).status, 204);
  assert.deepEqual(await row("factions", old.id), { ...old, name: "Watch", colour: "#000000" });
});

test("something that was added or removed can be undone", async () => {
  const { cookies, ids } = await campaigns();
  const faction = { id: "new", war_id: "ours-war", name: "Pilgrims", colour: "#ffffff", sign: "moon", icon: null };
  await add("factions", faction);
  const added = await record("faction", "new", ids.ansel, null, faction);
  assert.equal((await undo(added, cookies.bram)).status, 204);
  assert.equal(await row("factions", "new"), null);
  const [removal] = await log(cookies.bram);
  assert.equal(removal.action, "removed");
  assert.equal(removal.name, "Pilgrims");
  assert.equal((await undo(removal.id, cookies.bram)).status, 204);
  assert.deepEqual(await row("factions", "new"), faction);
});

test("something in use is not removed by an undo, and nothing is logged", async () => {
  const { cookies, ids } = await campaigns();
  await add("teams", {
    id: "guards", war_id: "ours-war", faction_id: "ours-faction", owner_id: ids.ansel,
    name: "Guards", kind: "", story: "", created_at: 1,
  });
  const id = await record("faction", "ours-faction", ids.ansel, null, await row("factions", "ours-faction"));
  const before = await log(cookies.ansel);
  await assertError(await undo(id, cookies.ansel), 409, "conflict");
  assert.ok(await row("factions", "ours-faction"));
  assert.deepEqual(await log(cookies.ansel), before);
});

test("the log hides what the player may not see", async () => {
  const { cookies, ids } = await campaigns();
  const entry = (visibility, body, shared_with_id = null) => ({
    id: "tale", campaign_id: "ours", author_id: ids.ansel, kind: "event", title: `Tale: ${body}`,
    body, visibility, shared_with_id, created_at: 1, updated_at: 1,
  });
  const states = [
    null, entry("private", "draft"), entry("private", "for bram", ids.bram),
    entry("public", "published"), entry("public", "corrected"),
  ];
  const changes = [];
  for (const [index, state] of states.slice(1).entries()) {
    changes.push(await record("lore_entry", "tale", ids.ansel, states[index], state));
  }
  const [added, shared, published, corrected] = changes;
  const seen = async (cookie) =>
    (await log(cookie)).map(({ id }) => id).filter((id) => changes.includes(id)).reverse();
  assert.deepEqual(await seen(cookies.ansel), changes);
  assert.deepEqual(await seen(cookies.bram), [published, corrected]);
  assert.deepEqual(await seen(cookies.dara), [corrected]);
  assert.doesNotMatch(JSON.stringify(await log(cookies.dara)), /draft|for bram|published/);

  // What is hidden cannot be undone either, and looks like it does not exist.
  await add("lore_entries", states.at(-1));
  const none = await assertError(await undo("none", cookies.dara), 404, "not_found");
  for (const id of [added, shared, published]) {
    assert.deepEqual(await assertError(await undo(id, cookies.dara), 404, "not_found"), none);
  }

  // Once the entry is private again, its past is too, even after it is gone.
  changes.push(await record("lore_entry", "tale", ids.ansel, states.at(-1), entry("private", "hidden")));
  assert.deepEqual(await seen(cookies.dara), []);
  assert.deepEqual(await seen(cookies.bram), []);
  changes.push(await record("lore_entry", "tale", ids.ansel, entry("private", "hidden"), null));
  assert.deepEqual(await seen(cookies.dara), []);
  assert.deepEqual(await seen(cookies.ansel), changes);
});

test("undoing an edit of lore updates its time", async () => {
  const { cookies, ids } = await campaigns();
  const old = await row("lore_entries", "public");
  const id = await record("lore_entry", "public", ids.ansel, { ...old, title: "Before" }, old);
  assert.equal((await undo(id, cookies.dara)).status, 204);
  const { title, updated_at } = await row("lore_entries", "public");
  assert.equal(title, "Before");
  assert.ok(Math.abs(updated_at - now()) < 60);
  assert.deepEqual((await log(cookies.dara))[0].fields, ["title"]);
});

test("the log comes in pages", async () => {
  const { cookies, ids } = await campaigns();
  const faction = await row("factions", "ours-faction");
  for (let index = 0; index < 60; index += 1) {
    await record("faction", faction.id, ids.ansel, { ...faction, name: `Guard ${index}` }, faction);
  }
  const first = await log(cookies.ansel);
  assert.equal(first.length, 50);
  const second = await log(cookies.ansel, `?before=${first.at(-1).id}`);
  assert.ok(second.length > 10);
  assert.equal(new Set([...first, ...second].map(({ id }) => id)).size, first.length + second.length);
  assert.ok(!JSON.stringify(first).includes("number"));
});

/** Starts a War with its first campaign. They have the same name unless told otherwise. */
const start = (campaign, cookie, name = campaign.name) =>
  post("/api/wars", { headers: cookie ? { cookie } : {}, body: JSON.stringify({ name, campaign }) });

const enter = (code, cookie) =>
  post("/api/join", { headers: cookie ? { cookie } : {}, body: JSON.stringify({ code }) });

const joinCampaign = (id, cookie) => post(`/api/campaigns/${id}/join`, { headers: { cookie } });

/** Brings a player into a War with a code of another one, and into one of its campaigns. */
async function bring(cookie, war, campaign, from) {
  assert.equal((await enter(await invite(from, war), cookie)).status, 200);
  assert.equal((await joinCampaign(campaign, cookie)).status, 204);
}

const warOf = async (id, cookie) => (await read(`campaigns/${id}`, cookie)).campaign.war_id;

/** The IDs of those who play in the War of a campaign, the first one first. */
const warPlayers = async (campaign) => {
  const found = await database
    .prepare("SELECT user_id FROM war_players JOIN campaigns USING (war_id) WHERE campaigns.id = ? ORDER BY war_players.rowid")
    .bind(campaign).all();
  return found.results.map(({ user_id }) => user_id);
};

/** Starts a campaign and returns its ID. */
async function started(name, cookie) {
  const response = await start({ name }, cookie);
  assert.equal(response.status, 200);
  return (await response.json()).id;
}

const playersOf = async (id, cookie) =>
  (await read(`campaigns/${id}`, cookie)).players.map(({ name }) => name);

test("a player starts a campaign with the ready-made factions, in an untouched galaxy", async () => {
  const { cookies, ids } = await campaigns();
  const response = await start({ name: " Ember war ", description: " For\nthe gate " }, cookies.ansel, " The Long War ");
  assert.equal(response.status, 200);
  const campaign = await response.json();
  assert.equal(campaign.name, "Ember war");
  assert.equal(campaign.description, "For\nthe gate");
  assert.equal(campaign.template, "conquest");
  const { factions, ...rest } = await read(`campaigns/${campaign.id}`, cookies.ansel);
  assert.deepEqual(rest, {
    campaign, players: [{ id: ids.ansel, name: "Ansel" }], war_players: [{ id: ids.ansel, name: "Ansel" }], teams: [], operatives: [], next_games: [], battles: [],
  });
  const war = { id: campaign.war_id, name: "The Long War", created_at: campaign.created_at };
  const whole = { war, players: rest.players, campaigns: [{ campaign, joined: [ids.ansel] }] };
  assert.deepEqual((await read("wars", cookies.ansel))[0], whole);
  assert.deepEqual(await read(`wars/${war.id}`, cookies.ansel), whole);
  // Nothing happened there, except that the campaign began.
  assert.deepEqual(await read(`campaigns/${campaign.id}/galaxy`, cookies.ansel), [{
    number: 1, campaign: campaign.id, player: ids.ansel, at: campaign.created_at, deed: { type: "begin", system: HOME },
  }]);
  assert.deepEqual(factions.map(({ sign }) => sign), ["flame", "lantern", "cog", "thorns"]);
  assert.deepEqual(factions.map(({ name }) => name), ["Ashen Concord", "Lantern Host", "Rust Synod", "Thornborn"]);
  // A second War gets things of its own.
  const other = await read(`campaigns/${await started("Another", cookies.ansel)}`, cookies.ansel);
  assert.notEqual(other.campaign.war_id, campaign.war_id);
  assert.deepEqual(await warPlayers(campaign.id), [ids.ansel]);
  assert.ok(!factions.some(({ id }) => other.factions.some((faction) => faction.id === id)));
});

test("a War that cannot be started leaves nothing behind", async () => {
  const { cookies } = await campaigns();
  const before = [await count("campaigns"), await count("wars")];
  for (const body of [{}, { name: " " }, { name: "x".repeat(101) }, { name: "x", description: "x".repeat(1001) }]) {
    await assertError(await start(body, cookies.ansel), 400, "invalid");
  }
  await assertError(await start({ name: "x" }, cookies.ansel, " "), 400, "invalid");
  await assertError(await start({ name: "x" }), 401, "signed_out");
  assert.deepEqual([await count("campaigns"), await count("wars")], before);
});

test("the settings can be edited one by one, and each edit undone", async () => {
  const { cookies } = await campaigns();
  const id = await started("Settings", cookies.ansel);
  const edit = (body) => post(`/api/campaigns/${id}`, {
    method: "PATCH", headers: { cookie: cookies.ansel }, body: JSON.stringify(body),
  });
  assert.equal((await edit({ description: "First" })).status, 204);
  assert.equal((await edit({ name: "Renamed" })).status, 204);
  await assertError(await edit({ description: "x".repeat(1001) }), 400, "invalid");
  const [, described] = await read(`campaigns/${id}/changes`, cookies.ansel);
  assert.deepEqual(described.fields, ["description"]);
  const undone = await post(`/api/campaigns/${id}/changes/${described.id}/undo`, {
    headers: { cookie: cookies.ansel },
  });
  assert.equal(undone.status, 204);
  const { campaign } = await read(`campaigns/${id}`, cookies.ansel);
  assert.deepEqual([campaign.name, campaign.description], ["Renamed", ""]);
});

const playersIn = async (id, cookie) => (await read(`campaigns/${id}`, cookie)).players;

/** Adds a kill team for each faction and player. */
async function teamsFor(id, cookie, wanted) {
  const teams = [];
  for (const [index, [faction, owner_id]] of wanted.entries()) {
    const body = JSON.stringify({ name: `Team ${index + 1}`, faction_id: faction.id, owner_id });
    const response = await post(`/api/campaigns/${id}/teams`, { headers: { cookie }, body });
    assert.equal(response.status, 200);
    teams.push(await response.json());
  }
  return teams;
}

/** Where everyone starts, and one of its planets. */
const HOME = "DBBJ-009P-P00E";
const at = (planet) => `${HOME}.${planet}`;

/** A campaign of its own for Ansel and Bram, with what they need to plan and report games in it. */
async function played(name) {
  const { cookies, ids } = await campaigns();
  const id = await started(name, cookies.ansel);
  const { campaign: { war_id }, factions: [one, two, three] } = await read(`campaigns/${id}`, cookies.ansel);
  await bring(cookies.bram, war_id, id, cookies.ansel);
  const send = (method, path, body, cookie) => post(`/api/campaigns/${id}/${path}`, {
    method, headers: { cookie }, body: body && JSON.stringify(body),
  });
  // Two teams of each player. The last two fight for the same faction.
  const teams = await teamsFor(id, cookies.ansel, [[one, ids.ansel], [two, ids.bram], [three, ids.ansel], [three, ids.bram]]);
  const details = () => read(`campaigns/${id}`, cookies.ansel);
  /** What happened in the galaxy after the campaign began, which is the first entry. */
  const galaxy = async () => (await read(`campaigns/${id}/galaxy`, cookies.ansel)).slice(1);
  const deed = async (deed, cookie = cookies.ansel, known) =>
    send("POST", "galaxy", { known: known ?? (await galaxy()).at(-1)?.number ?? 1, deed }, cookie);
  const report = {
    place: at(1), team_a_id: teams[0].id, team_b_id: teams[1].id, outcome: "side_b", story: " They held\nthe door. ",
  };
  const add = async (body = report, cookie = cookies.ansel) => {
    const response = await send("POST", "battles", body, cookie);
    assert.equal(response.status, 200, await response.clone().text());
    return response.json();
  };
  const confirm = (battle, cookie) => send("PUT", `battles/${battle.id}/confirmation`, battle, cookie);
  const unconfirm = (battle, cookie) => send("DELETE", `battles/${battle.id}/confirmation`, undefined, cookie);
  const changes = () => read(`campaigns/${id}/changes`, cookies.ansel);
  const undoLast = async () =>
    send("POST", `changes/${(await changes())[0].id}/undo`, undefined, cookies.ansel);
  /** The IDs of the games that count in the galaxy. */
  const counted = async () => (await galaxy()).filter(({ deed }) => deed.type === "fight").map(({ deed }) => deed.battle);
  return { ...cookies, id, war_id, ids, one, two, three, teams, send, details, galaxy, deed, counted, report, add, confirm, unconfirm, changes, undoLast };
}

/** A second campaign in the War of a campaign, with some of the players. Not possible in the app yet. */
async function another(war, id, names, start = HOME) {
  const { war_id } = war;
  await add("campaigns", { id, war_id, name: id, template: "conquest", created_at: 2 });
  for (const name of names) {
    const user_id = war.ids[name];
    await database.prepare("INSERT INTO war_players VALUES (?, ?, 2) ON CONFLICT DO NOTHING").bind(war_id, user_id).run();
    await add("memberships", { campaign_id: id, user_id, joined_at: 2 });
  }
  await database
    .prepare(`INSERT INTO galaxy_entries (id, war_id, campaign_id, number, player_id, made_at, deed)
      SELECT ?1, ?2, ?3, max(number) + 1, ?4, 2, ?5 FROM galaxy_entries WHERE war_id = ?2`)
    .bind(`${id}-begin`, war_id, id, war.ids[names[0]], JSON.stringify({ type: "begin", system: start }))
    .run();
  const send = (method, path, body, cookie) => post(`/api/campaigns/${id}/${path}`, {
    method, headers: { cookie }, body: body && JSON.stringify(body),
  });
  return { id, send, details: (cookie = war[names[0]]) => read(`campaigns/${id}`, cookie) };
}

test("two players plan their next game, change it and call it off", async () => {
  const war = await played("Planned");
  await bring(war.dara, war.war_id, war.id, war.ansel);
  const [first, second, third, fourth] = war.teams;
  const plan = (body, cookie = war.ansel) => war.send("PUT", "next-games", body, cookie);
  const callOff = (id, cookie) => war.send("DELETE", `next-games/${id}`, undefined, cookie);
  const next = async () => (await war.details()).next_games;
  await assertError(await callOff("none", war.ansel), 404, "not_found");

  const game = { place: at(2), team_a_id: first.id, team_b_id: second.id };
  const elsewhere = await started("Other", war.ansel);
  const [stranger] = await teamsFor(elsewhere, war.ansel, [[(await read(`campaigns/${elsewhere}`, war.ansel)).factions[0], war.ids.ansel]]);
  for (const wrong of [
    {}, { ...game, team_b_id: first.id }, { ...game, team_b_id: "nobody" }, { ...game, team_a_id: stranger.id },
    { ...game, place: "nowhere" }, { ...game, place: HOME }, { ...game, place: at(99) },
    // Two teams of the same player.
    { ...game, team_b_id: third.id },
  ]) await assertError(await plan(wrong), 400, "invalid");
  await assertError(await plan(game, war.cato), 404, "not_found");
  await assertError(await plan(game, war.dara), 400, "invalid");
  assert.deepEqual(await next(), []);

  assert.equal((await plan(game)).status, 204);
  const sides = [{ player: war.ids.ansel, team: first.id }, { player: war.ids.bram, team: second.id }];
  sides.sort((one, other) => (one.player < other.player ? -1 : 1));
  const [planned] = await next();
  assert.deepEqual(planned, {
    id: planned.id, war_id: war.war_id, campaign_id: war.id, place: at(2),
    player_a_id: sides[0].player, team_a_id: sides[0].team, player_b_id: sides[1].player, team_b_id: sides[1].team,
    mission_id: null,
  });
  // Two players have only one, so another plan changes it.
  assert.equal((await plan({ place: at(3), team_a_id: fourth.id, team_b_id: first.id }, war.bram)).status, 204);
  const [changed, ...more] = await next();
  assert.deepEqual([changed.id, changed.place, more], [planned.id, at(3), []]);
  assert.deepEqual([changed.team_a_id, changed.team_b_id].sort(), [first.id, fourth.id].sort());
  assert.deepEqual((await war.changes()).slice(0, 2).map(({ kind, action }) => [kind, action]), [
    ["next_game", "edited"], ["next_game", "added"],
  ]);
  // Others can have one at the same time.
  const [lamp] = await teamsFor(war.id, war.dara, [[war.one, war.ids.dara]]);
  assert.equal((await plan({ place: at(2), team_a_id: lamp.id, team_b_id: first.id }, war.dara)).status, 204);
  assert.equal((await next()).length, 2);

  await assertError(await callOff(changed.id, war.cato), 404, "not_found");
  assert.equal((await callOff(changed.id, war.dara)).status, 204);
  assert.equal((await next()).length, 1);
  assert.equal((await war.undoLast()).status, 204);
  assert.deepEqual((await next()).find(({ id }) => id === changed.id), changed);
});

test("whoever is behind chooses where two players fight next", async () => {
  const war = await played("Behind");
  await war.confirm(await war.add(), war.bram);
  const plan = { place: at(2), team_a_id: war.teams[0].id, team_b_id: war.teams[1].id };
  await assertError(await war.send("PUT", "next-games", plan, war.bram), 400, "invalid");
  assert.equal((await war.send("PUT", "next-games", plan, war.ansel)).status, 204);
});

test("a reported game counts in the galaxy once another player confirms it", async () => {
  const war = await played("Reported");
  const battle = await war.add();
  const { id, reported_at, ...rest } = battle;
  assert.ok(Math.abs(reported_at - now()) < 60);
  assert.deepEqual(rest, {
    war_id: war.war_id, campaign_id: war.id, place: at(1), player_a_id: war.ids.ansel, team_a_id: war.teams[0].id,
    player_b_id: war.ids.bram, team_b_id: war.teams[1].id, outcome: "side_b", story: "They held\nthe door.", fighters: null, reported_by_id: war.ids.ansel, confirmed_by_id: null, confirmed_at: null, mission_name: null,
  });
  assert.deepEqual((await war.details()).battles, [battle]);
  assert.deepEqual(await war.galaxy(), []);

  await assertError(await war.confirm(battle, war.ansel), 409, "conflict");
  await assertError(await war.confirm(battle, war.cato), 404, "not_found");
  assert.equal((await war.confirm(battle, war.bram)).status, 204);
  const [confirmed] = (await war.details()).battles;
  assert.ok(Math.abs(confirmed.confirmed_at - now()) < 60);
  assert.deepEqual(confirmed, { ...battle, confirmed_by_id: war.ids.bram, confirmed_at: confirmed.confirmed_at });
  const [{ at: time, ...counted }, ...more] = await war.galaxy();
  assert.ok(Math.abs(time - now()) < 60);
  assert.deepEqual([counted, more], [{
    number: 2, campaign: war.id, player: war.ids.bram, deed: {
      type: "fight", battle: id, place: at(1), winner: 1,
      sides: [{ player: war.ids.ansel, team: war.teams[0].id }, { player: war.ids.bram, team: war.teams[1].id }],
    },
  }, []]);

  // Once more has no effect.
  const before = await war.changes();
  assert.equal((await war.confirm(battle, war.bram)).status, 204);
  assert.deepEqual(await war.changes(), before);
});

test("a confirmation can be taken back, and given again", async () => {
  const war = await played("Taken back");
  const battle = await war.add();
  await assertError(await war.unconfirm(battle, war.bram), 409, "conflict");
  await war.confirm(battle, war.bram);
  // The galaxy itself does not take a game back, because its report would still count.
  await assertError(await war.send("DELETE", "galaxy/2", undefined, war.bram), 409, "conflict");
  assert.equal((await war.unconfirm(battle, war.ansel)).status, 204);
  assert.deepEqual(await war.galaxy(), []);
  assert.deepEqual((await war.details()).battles, [battle]);
  // Undoing either half of that brings both back.
  assert.equal((await war.undoLast()).status, 204);
  assert.deepEqual(await war.counted(), [battle.id]);
  assert.equal((await war.details()).battles[0].confirmed_by_id, war.ids.bram);

  // A later game counts without it too.
  const later = await war.add({ ...war.report, place: at(2) });
  await war.confirm(later, war.bram);
  assert.equal((await war.unconfirm(battle, war.ansel)).status, 204);
  assert.deepEqual(await war.counted(), [later.id]);
  assert.equal((await war.confirm(battle, war.bram)).status, 204);
  assert.deepEqual(await war.counted(), [later.id, battle.id]);
});

test("a game stays while something that happened later needs it", async () => {
  const war = await played("Needed");
  const battle = await war.add({ ...war.report, outcome: "side_a" });
  await war.confirm(battle, war.bram);
  const design = { type: "design", place: at(1), name: "Lantern Hold", kind: "ice", seed: 1, radius: 1 };
  assert.equal((await war.deed(design)).status, 204);
  const before = await war.changes();
  await assertError(await war.unconfirm(battle, war.bram), 409, "conflict");
  assert.deepEqual(await war.changes(), before);
  assert.deepEqual(await war.counted(), [battle.id]);
  assert.equal((await war.send("DELETE", "galaxy/3", undefined, war.ansel)).status, 204);
  assert.equal((await war.unconfirm(battle, war.bram)).status, 204);
});

test("a game only counts if the holder of its planet was in it", async () => {
  const war = await played("Held");
  await bring(war.dara, war.war_id, war.id, war.ansel);
  const [lamp] = await teamsFor(war.id, war.dara, [[war.one, war.ids.dara]]);
  // Both are reported before either counts.
  const first = await war.add();
  const second = await war.add({ ...war.report, team_b_id: lamp.id });
  await war.confirm(first, war.bram);
  await assertError(await war.confirm(second, war.bram), 409, "conflict");
  await assertError(await war.send("POST", "battles", { ...war.report, team_b_id: lamp.id }, war.dara), 400, "invalid");
  assert.deepEqual(await war.counted(), [first.id]);
});

test("a corrected report needs the word of another player again", async () => {
  const war = await played("Corrected");
  const battle = await war.add();
  const correct = (body, cookie) => war.send("PUT", `battles/${battle.id}`, body, cookie);
  assert.equal((await correct({ ...war.report, outcome: "draw" }, war.bram)).status, 204);
  const [corrected] = (await war.details()).battles;
  assert.deepEqual(corrected, { ...battle, outcome: "draw", reported_by_id: war.ids.bram });
  await assertError(await war.confirm(corrected, war.bram), 409, "conflict");
  // Ansel still has the old one on the screen.
  await assertError(await war.confirm(battle, war.ansel), 409, "conflict");
  assert.equal((await war.confirm(corrected, war.ansel)).status, 204);
  assert.equal((await war.galaxy())[0].deed.winner, null);

  // What is confirmed stays as it is, also when an earlier change is undone.
  await assertError(await correct(war.report, war.bram), 409, "conflict");
  await assertError(await war.send("DELETE", `battles/${battle.id}`, undefined, war.bram), 409, "conflict");
  const correction = (await war.changes()).find(({ fields }) => fields.includes("outcome"));
  await assertError(await war.send("POST", `changes/${correction.id}/undo`, undefined, war.bram), 409, "conflict");
});

test("a report can be withdrawn", async () => {
  const war = await played("Withdrawn");
  const battle = await war.add();
  await assertError(await war.send("DELETE", `battles/${battle.id}`, undefined, war.cato), 404, "not_found");
  assert.equal((await war.send("DELETE", `battles/${battle.id}`, undefined, war.bram)).status, 204);
  assert.deepEqual((await war.details()).battles, []);
  await assertError(await war.confirm(battle, war.bram), 404, "not_found");
});

test("a game ends what its two players had planned", async () => {
  const war = await played("Ended");
  await bring(war.dara, war.war_id, war.id, war.ansel);
  const [lamp] = await teamsFor(war.id, war.dara, [[war.one, war.ids.dara]]);
  const plan = { place: at(1), team_a_id: war.teams[1].id, team_b_id: war.teams[2].id };
  assert.equal((await war.send("PUT", "next-games", plan, war.ansel)).status, 204);
  const { next_games } = await war.details();
  await war.add({ ...war.report, team_b_id: lamp.id });
  assert.deepEqual((await war.details()).next_games, next_games);
  // Also if they fought somewhere else than they meant to.
  await war.add({ ...war.report, place: at(2) });
  assert.deepEqual((await war.details()).next_games, []);
  // Both were one change, so undoing it brings back the plan too.
  assert.deepEqual((await war.changes()).slice(0, 2).map(({ kind, action }) => [kind, action]), [
    ["next_game", "removed"], ["battle", "added"],
  ]);
  assert.equal((await war.undoLast()).status, 204);
  assert.deepEqual((await war.details()).next_games, next_games);
  assert.equal((await war.details()).battles.length, 1);
});

test("a report has to make sense, and concerns only its campaign", async () => {
  const war = await played("Sensible");
  const elsewhere = await started("Elsewhere", war.ansel);
  const other = await read(`campaigns/${elsewhere}`, war.ansel);
  const [stranger] = await teamsFor(elsewhere, war.ansel, [[other.factions[0], war.ids.ansel]]);
  for (const wrong of [
    {}, { ...war.report, outcome: "nobody" }, { ...war.report, team_b_id: war.teams[0].id }, { ...war.report, team_b_id: war.teams[2].id },
    { ...war.report, place: "nowhere" }, { ...war.report, place: HOME }, { ...war.report, place: at(99) }, { ...war.report, team_b_id: stranger.id },
    { ...war.report, story: "x".repeat(5001) },
  ]) await assertError(await war.send("POST", "battles", wrong, war.ansel), 400, "invalid");
  await assertError(await war.send("POST", "battles", war.report, war.cato), 404, "not_found");
  assert.deepEqual((await war.details()).battles, []);
});

test("two players confirming at once confirm it once", async () => {
  const war = await played("At once");
  await bring(war.dara, war.war_id, war.id, war.ansel);
  const battle = await war.add();
  const before = (await war.changes()).length;
  const answers = await Promise.all([war.confirm(battle, war.bram), war.confirm(battle, war.dara)]);
  assert.ok(answers.some(({ status }) => status === 204));
  assert.ok(answers.every(({ status }) => status === 204 || status === 409));
  // The result, and that it counts in the galaxy.
  assert.equal((await war.changes()).length, before + 2);
  assert.deepEqual(await war.counted(), [battle.id]);
});

test("a team that has a game stays", async () => {
  const war = await played("Kept");
  const [team] = war.teams;
  const edit = { name: "Renamed", faction_id: war.one.id, owner_id: war.ids.bram };
  await war.add();
  await assertError(await war.send("DELETE", `teams/${team.id}`, undefined, war.ansel), 409, "conflict");
  // Another player can lead it. The game still says who did then.
  assert.equal((await war.send("PUT", `teams/${team.id}`, { ...edit, faction_id: war.two.id }, war.ansel)).status, 204);
  const { teams, battles } = await war.details();
  assert.deepEqual([teams[0].name, teams[0].owner_id, battles[0].player_a_id], ["Renamed", war.ids.bram, war.ids.ansel]);
});

test("players add kill teams and operatives, edit them and remove them", async () => {
  const war = await played("Teams");
  // The campaign has some already.
  const teams = async () => (await war.details()).teams.slice(war.teams.length);
  const roster = "https://ktdash.app/rosters/abc";
  const wanted = { name: " The Lamplighters ", faction_id: war.one.id, owner_id: war.ids.bram, kind: "Lamp keepers", ktdash: roster, story: "", ships: "living" };
  // Any player can add a team for another one.
  const response = await war.send("POST", "teams", wanted, war.ansel);
  assert.equal(response.status, 200);
  const team = await response.json();
  const { id, created_at, ...rest } = team;
  assert.ok(Math.abs(created_at - now()) < 60);
  assert.deepEqual(rest, { ...wanted, name: "The Lamplighters", war_id: war.war_id, sheet_id: null });

  const recruit = (body, cookie = war.bram) => war.send("POST", `teams/${id}/operatives`, body, cookie);
  const vesna = await (await recruit({ name: "Vesna", role: "Sniper" })).json();
  const osk = await (await recruit({ name: "Osk" })).json();
  assert.equal(vesna.team_id, id);
  let details = await war.details();
  assert.deepEqual([await teams(), details.operatives], [[team], [vesna, osk]]);

  const change = { name: "Vesna", nickname: "Wick", role: "Sniper", story: "She never sleeps." };
  assert.equal((await war.send("PUT", `operatives/${vesna.id}`, change, war.ansel)).status, 204);
  assert.equal((await war.send("PUT", `teams/${id}`, { ...wanted, ktdash: "" }, war.ansel)).status, 204);
  details = await war.details();
  assert.deepEqual(details.operatives[0], { ...vesna, ...change });
  assert.deepEqual(await teams(), [{ ...team, ktdash: null }]);
  assert.equal((await war.undoLast()).status, 204);
  assert.deepEqual(await teams(), [team]);

  await assertError(await war.send("DELETE", `teams/${id}`, undefined, war.ansel), 409, "conflict");
  for (const one of [vesna, osk]) {
    assert.equal((await war.send("DELETE", `operatives/${one.id}`, undefined, war.ansel)).status, 204);
  }
  assert.equal((await war.send("DELETE", `teams/${id}`, undefined, war.ansel)).status, 204);
  assert.deepEqual(await teams(), []);
  assert.deepEqual((await war.changes()).slice(0, 2).map(({ kind, action, name }) => [kind, action, name]), [
    ["team", "removed", "The Lamplighters"], ["operative", "removed", "Osk"],
  ]);
  assert.equal((await war.undoLast()).status, 204);
  assert.deepEqual(await teams(), [team]);
});

test("players add factions, change them and remove those that nothing needs", async () => {
  const war = await played("Factions");
  const factions = async () => (await war.details()).factions.slice(4);
  const wanted = { name: " Pale Choir ", colour: "#C9A0FF", sign: "eye" };
  const response = await war.send("POST", "factions", wanted, war.bram);
  assert.equal(response.status, 200);
  const choir = await response.json();
  assert.deepEqual(choir, { id: choir.id, war_id: war.war_id, name: "Pale Choir", colour: "#c9a0ff", sign: "eye", icon: null });
  assert.deepEqual(await factions(), [choir]);
  const change = { name: "Loud Choir", colour: "#ffe066", sign: "moon" };
  assert.equal((await war.send("PUT", `factions/${choir.id}`, change, war.ansel)).status, 204);
  assert.deepEqual(await factions(), [{ ...choir, ...change }]);
  assert.equal((await war.undoLast()).status, 204);
  assert.deepEqual(await factions(), [choir]);

  const remove = (id, cookie = war.ansel) => war.send("DELETE", `factions/${id}`, undefined, cookie);
  // A kill team fights for it.
  assert.match((await (await remove(war.one.id)).json()).message, /Team 1/);
  // A story links to it, or says that it held a relic.
  const tale = (body, cookie = war.ansel) => war.send("POST", "lore", { kind: "relic", title: "The Cold Lamp", body: "It burns.", visibility: "public", links: [], holders: [], ...body }, cookie);
  for (const about of [{ links: [{ kind: "faction", id: choir.id }] }, { holders: [{ kind: "faction", id: choir.id, since: 0 }] }]) {
    const { id } = await (await tale(about)).json();
    const refused = await remove(choir.id, war.bram);
    assert.equal(refused.status, 409);
    assert.match((await refused.json()).message, /The Cold Lamp/);
    assert.equal((await war.send("DELETE", `lore/${id}`, undefined, war.ansel)).status, 204);
  }
  // Only who can read a private story learns about it.
  const secret = await (await tale({ title: "A secret", visibility: "private", links: [{ kind: "faction", id: choir.id }] })).json();
  await assertError(await remove(choir.id), 409, "conflict");
  assert.equal((await remove(choir.id, war.bram)).status, 204);
  assert.deepEqual(await factions(), []);
  await assertError(await remove(choir.id), 404, "not_found");
  assert.equal((await war.undoLast()).status, 204);
  assert.deepEqual(await factions(), [choir]);
  const { links } = await read(`campaigns/${war.id}/lore/${secret.id}`, war.ansel);
  assert.deepEqual(JSON.parse(links), [{ kind: "faction", id: choir.id }]);
});

test("a faction has an icon that its War sees", async () => {
  const war = await played("Icons");
  const square = (size = 40) => photo({ width: size, height: size });
  const added = async (cookie, body = square()) => (await (await upload(cookie, body, war.id)).json()).id;
  const looked = (cookie, icon, faction = war.one.id) => server.fetch(`/api/campaigns/${war.id}/factions/${faction}/icons/${icon}`, { headers: { cookie } });
  const { name, colour, sign } = war.one;
  const save = (icon, cookie = war.ansel) => war.send("PUT", `factions/${war.one.id}`, { name, colour: "#ffa42e", sign, icon }, cookie);
  const iconNow = async () => (await war.details()).factions[0].icon;
  assert.equal(await iconNow(), null);
  const icon = await added(war.ansel);
  // Not before a faction has it, and only its own War sees it.
  await assertError(await looked(war.ansel, icon), 404, "not_found");
  // Nobody can show a picture that someone else added and that they may not see.
  await assertError(await save(icon, war.bram), 400, "invalid");
  assert.equal((await save(icon)).status, 204);
  assert.equal(await iconNow(), icon);
  const file = await looked(war.bram, icon);
  assert.equal(file.status, 200);
  assert.ok(!Buffer.from(await file.arrayBuffer()).includes("home"));
  await assertError(await looked(war.cato, icon), 404, "not_found");
  await assertError(await looked(war.ansel, icon, war.two.id), 404, "not_found");
  // Another player keeps it while they change something else.
  assert.equal((await war.send("PUT", `factions/${war.one.id}`, { name: "Embers", colour, sign, icon }, war.bram)).status, 204);

  for (const wrong of [await added(war.ansel, photo()), await added(war.ansel, square(257)), "nothing"]) {
    await assertError(await save(wrong), 400, "invalid");
  }
  assert.equal((await save(null)).status, 204);
  await assertError(await looked(war.ansel, icon), 404, "not_found");
  assert.equal((await war.undoLast()).status, 204);
  assert.equal(await iconNow(), icon);
  // The daily job leaves it alone while a faction has it.
  await unusedFor(90, { id: icon });
  await cleanUp();
  await cleanUp();
  assert.equal((await looked(war.bram, icon)).status, 200);
  // An undo cannot bring back a file that is gone.
  assert.equal((await save(null)).status, 204);
  await cleanUp();
  await unusedFor(32, { id: icon });
  await cleanUp();
  assert.ok(!(await stored()).includes(icon));
  assert.equal((await war.undoLast()).status, 204);
  assert.equal(await iconNow(), null);
});

test("a faction has to make sense, and a War keeps one", async () => {
  const war = await played("Sensible factions");
  const wanted = { name: "Pale Choir", colour: "#c9a0ff", sign: "eye" };
  for (const wrong of [
    {}, { ...wanted, name: " " }, { ...wanted, name: "x".repeat(61) }, { ...wanted, colour: "red" }, { ...wanted, colour: "#000000" }, { ...wanted, sign: "hat" },
  ]) await assertError(await war.send("POST", "factions", wrong, war.ansel), 400, "invalid");
  await assertError(await war.send("POST", "factions", wanted, war.cato), 404, "not_found");
  await assertError(await war.send("PUT", "factions/nothing", wanted, war.ansel), 404, "not_found");
  const elsewhere = await started("One faction", war.ansel);
  const send = (method, path) => post(`/api/campaigns/${elsewhere}/${path}`, { method, headers: { cookie: war.ansel } });
  // A faction of one War cannot be reached through another.
  await assertError(await send("DELETE", `factions/${war.one.id}`), 404, "not_found");
  const [last, ...others] = (await read(`campaigns/${elsewhere}`, war.ansel)).factions;
  for (const { id } of others) assert.equal((await send("DELETE", `factions/${id}`)).status, 204);
  await assertError(await send("DELETE", `factions/${last.id}`), 409, "conflict");
});

test("a kill team has to make sense, and concerns only its War", async () => {
  const war = await played("Sensible teams");
  const other = await read(`campaigns/${await started("Teams elsewhere", war.ansel)}`, war.ansel);
  const team = { name: "The Lamplighters", faction_id: war.one.id, owner_id: war.ids.ansel };
  for (const wrong of [
    {}, { ...team, name: " " }, { ...team, faction_id: other.factions[0].id }, { ...team, owner_id: war.ids.cato },
    { ...team, ktdash: "https://example.org/rosters/abc" }, { ...team, ktdash: "javascript:alert(1)" }, { ...team, ships: "rowing boats" },
  ]) await assertError(await war.send("POST", "teams", wrong, war.ansel), 400, "invalid");
  await assertError(await war.send("POST", "teams", team, war.cato), 404, "not_found");
  const { id } = await (await war.send("POST", "teams", team, war.ansel)).json();
  await assertError(await war.send("POST", `teams/${id}/operatives`, {}, war.ansel), 400, "invalid");
  await assertError(await war.send("POST", "teams/nobody/operatives", { name: "Vesna" }, war.ansel), 404, "not_found");
  await assertError(await war.send("PUT", "teams/nobody", team, war.ansel), 404, "not_found");
  await assertError(await war.send("PUT", "operatives/nobody", { name: "Vesna" }, war.ansel), 404, "not_found");
  // A team of one War cannot be reached through another.
  const elsewhere = await started("Third", war.ansel);
  await assertError(await post(`/api/campaigns/${elsewhere}/teams/${id}`, { method: "DELETE", headers: { cookie: war.ansel } }), 404, "not_found");
  assert.deepEqual((await war.details()).operatives, []);
});

test("a game says what became of the operatives who fought", async () => {
  const war = await played("Fought");
  const recruit = async (team, name) =>
    (await war.send("POST", `teams/${war.teams[team].id}/operatives`, { name }, war.ansel)).json();
  const [vesna, osk, stranger] = [await recruit(0, "Vesna"), await recruit(1, "Osk"), await recruit(2, "Stranger")];
  const fighter = (one, changes) => ({ operative_id: one.id, kills: 0, fate: "standing", scar: "", ...changes });
  const report = {
    ...war.report, fighters: [fighter(vesna, { kills: 2, fate: "taken_out", scar: " Lost an eye " }), fighter(osk, { fate: "fallen" })],
  };
  for (const fighters of [
    [fighter(stranger)], [fighter({ id: "nobody" })], [fighter(vesna), fighter(vesna)], [fighter(vesna, { kills: 100 })],
    [fighter(vesna, { kills: -1 })], [fighter(vesna, { fate: "asleep" })],
  ]) await assertError(await war.send("POST", "battles", { ...report, fighters }, war.ansel), 400, "invalid");

  const battle = await war.add(report);
  assert.deepEqual(JSON.parse(battle.fighters), [fighter(vesna, { kills: 2, fate: "taken_out", scar: "Lost an eye" }), fighter(osk, { fate: "fallen" })]);
  assert.deepEqual((await war.details()).battles, [battle]);
  // Nobody has confirmed that Osk fell, so another game can still name Osk.
  const other = await war.add({ ...war.report, fighters: [fighter(osk)] });
  assert.equal((await war.confirm(battle, war.bram)).status, 204);
  const { message } = await assertError(await war.send("POST", "battles", { ...war.report, fighters: [fighter(osk)] }, war.ansel), 400, "invalid");
  assert.match(message, /Osk fell/);
  // The one that did stays, also when it is corrected.
  assert.equal((await war.send("PUT", `battles/${other.id}`, { ...war.report, story: "", fighters: [fighter(osk)] }, war.bram)).status, 204);

  // Who fought is remembered, also when adding them is undone.
  await assertError(await war.send("DELETE", `operatives/${vesna.id}`, undefined, war.ansel), 409, "conflict");
  const added = (await war.changes()).find(({ thing_id, action }) => thing_id === vesna.id && action === "added");
  await assertError(await war.send("POST", `changes/${added.id}/undo`, undefined, war.ansel), 409, "conflict");
  assert.equal((await war.send("DELETE", `operatives/${stranger.id}`, undefined, war.ansel)).status, 204);

  // Taking the confirmation back takes back that Osk fell.
  assert.equal((await war.send("DELETE", `battles/${battle.id}/confirmation`, undefined, war.ansel)).status, 204);
  await war.add({ ...war.report, fighters: [fighter(osk)] });
});

/** Requests about sheets, which belong to no campaign. */
const sheets = (method, path, body, cookie) =>
  post(`/api/sheets${path}`, { method, headers: { cookie }, body: body && JSON.stringify(body) });
const namesOf = async (cookie) => (await read("sheets", cookie)).map(({ name }) => name);

/** Starts a sheet with some of everything. */
async function filledIn(name, cookie) {
  const { id, revision } = await (await sheets("POST", "", { name }, cookie)).json();
  const content = {
    operatives: [{
      id: "keeper", name: "Lamp keeper", wounds: 9, actions: 2, movement: 6, save: 4, rules: ["light"], page: "p. 4",
      weapons: [{ name: "Long lamp", attacks: 4, hit: 3, damage: 2, critical: 5, note: "Too bright", rules: ["glare"] }],
    }],
    rules: [
      { id: "light", kind: "ability", name: "Light", cost: "", text: "Friends nearby see in the dark.", page: "" },
      { id: "glare", kind: "weapon", name: "Glare", cost: "", text: "Whoever is hit looks away.", page: "" },
      { id: "oil", kind: "ploy", name: "More oil", cost: "1 CP", text: "Light one lamp again.", page: "" },
    ],
  };
  const response = await sheets("PUT", `/${id}`, { name, content, revision }, cookie);
  assert.equal(response.status, 200);
  return { ...(await response.json()), content };
}

test("a player fills in a sheet, which only players of the same Wars see", async () => {
  const war = await played("Sheets");
  const sheet = await filledIn(" Lamp keepers ", war.ansel);
  assert.deepEqual([sheet.name, sheet.owner_id, sheet.revision], ["Lamp keepers", war.ids.ansel, 2]);
  for (const cookie of [war.ansel, war.bram]) {
    const details = await read(`sheets/${sheet.id}`, cookie);
    assert.deepEqual(JSON.parse(details.sheet.content), sheet.content);
    assert.deepEqual([details.owner, details.teams], [{ id: war.ids.ansel, name: "Ansel" }, []]);
  }
  const listed = (await read("sheets", war.bram)).find(({ id }) => id === sheet.id);
  assert.deepEqual([listed.operatives, listed.rules, listed.owner_name], [1, 3, "Ansel"]);

  // Someone who shares no War with its owner, and someone without an account.
  const alone = war.cato;
  assert.deepEqual(await namesOf(alone), []);
  for (const [method, path] of [["GET", ""], ["PUT", ""], ["DELETE", ""], ["GET", "/versions"], ["POST", "/restore"], ["POST", "/versions/1/restore"]]) {
    const body = method === "PUT" ? { name: "Mine", content: {}, revision: 2 } : undefined;
    const response = method === "GET" ? await get(`sheets/${sheet.id}${path}`, alone) : await sheets(method, `/${sheet.id}${path}`, body, alone);
    await assertError(response, 404, "not_found");
  }
  await assertError(await sheets("POST", "", { name: "Mine", copy_of: sheet.id }, alone), 404, "not_found");
  await assertError(await get("sheets"), 401, "signed_out");
  await assertError(await get(`sheets/${sheet.id}`), 401, "signed_out");
});

test("a sheet is changed only by its owner, and others copy it", async () => {
  const war = await played("Copies");
  const sheet = await filledIn("To copy", war.ansel);
  const change = { name: "Better", content: sheet.content, revision: sheet.revision };
  await assertError(await sheets("PUT", `/${sheet.id}`, change, war.bram), 400, "invalid");
  await assertError(await sheets("DELETE", `/${sheet.id}`, undefined, war.bram), 400, "invalid");
  await assertError(await get(`sheets/${sheet.id}/versions`, war.bram), 400, "invalid");
  const copy = await (await sheets("POST", "", { name: "My copy", copy_of: sheet.id }, war.bram)).json();
  assert.deepEqual([copy.owner_id, JSON.parse(copy.content)], [war.ids.bram, sheet.content]);
  assert.equal((await sheets("PUT", `/${copy.id}`, { ...change, revision: 1 }, war.bram)).status, 200);
  assert.equal((await read(`sheets/${sheet.id}`, war.ansel)).sheet.name, "To copy");
});

test("a sheet has to make sense", async () => {
  const war = await played("Sensible sheets");
  await assertError(await sheets("POST", "", { name: " " }, war.ansel), 400, "invalid");
  await assertError(await sheets("POST", "", undefined, war.ansel), 400, "invalid");
  const { id, content, revision } = await filledIn("Sensible", war.ansel);
  const [one] = content.operatives;
  for (const wrong of [
    { operatives: [{ ...one, wounds: 100 }] }, { operatives: [{ ...one, wounds: -1 }] }, { operatives: [one, one] },
    { operatives: [{ ...one, name: "" }] }, { rules: [{ id: "a", kind: "secret", name: "A" }] },
    { rules: [{ id: "a", kind: "ploy", name: "A", text: "x".repeat(1501) }] },
  ]) await assertError(await sheets("PUT", `/${id}`, { name: "Sensible", content: wrong, revision }, war.ansel), 400, "invalid");
  assert.equal((await read(`sheets/${id}`, war.ansel)).sheet.revision, revision);
});

test("a sheet can go back to how it was, and nobody saves over a change they have not seen", async () => {
  const war = await played("Versions");
  const { id, content, revision } = await filledIn("First", war.ansel);
  const save = (name, revision, rest = content) => sheets("PUT", `/${id}`, { name, content: rest, revision }, war.ansel);
  // Saving the same again is no change.
  assert.equal((await (await save("First", revision)).json()).revision, revision);
  const both = await Promise.all([save("One", revision), save("Other", revision)]);
  assert.deepEqual(both.map(({ status }) => status).sort(), [200, 409]);
  await assertError(await save("Late", revision), 409, "conflict");
  assert.equal((await save("Empty", revision + 1, {})).status, 200);

  const kept = await read(`sheets/${id}/versions`, war.ansel);
  assert.deepEqual(kept.map(({ revision, operatives, rules }) => [revision, operatives, rules]), [[3, 1, 3], [2, 1, 3], [1, 0, 0]]);
  const back = await sheets("POST", `/${id}/versions/2/restore`, undefined, war.ansel);
  const now_ = await back.json();
  assert.deepEqual([now_.name, now_.revision, JSON.parse(now_.content)], ["First", 5, content]);
  await assertError(await sheets("POST", `/${id}/versions/99/restore`, undefined, war.ansel), 404, "not_found");
  await assertError(await sheets("POST", `/${id}/versions/any/restore`, undefined, war.ansel), 404, "not_found");

  for (let at = 5; at < 37; at++) assert.equal((await save(`Name ${at}`, at)).status, 200);
  const last = await read(`sheets/${id}/versions`, war.ansel);
  assert.deepEqual([last.length, last[0].revision, last.at(-1).revision], [30, 36, 7]);
});

test("teams in several Wars use one sheet, and each choice can be undone", async () => {
  const war = await played("Uses");
  const sheet = await filledIn("Used", war.ansel);
  const [team] = war.teams;
  const recruit = async (body) => (await war.send("POST", `teams/${team.id}/operatives`, body, war.ansel)).json();
  const [tam, osk] = [await recruit({ name: "Tam", role: "lamp KEEPER" }), await recruit({ name: "Osk", role: "Stoker" })];
  const link = (body, cookie = war.ansel) => war.send("PUT", `teams/${team.id}/sheet`, body, cookie);
  assert.equal((await link({ sheet_id: sheet.id }, war.bram)).status, 200);
  const linked = async () => {
    const { teams, operatives } = await war.details();
    return [teams.find(({ id }) => id === team.id).sheet_id, ...operatives.map(({ profile_id }) => profile_id)];
  };
  assert.deepEqual(await linked(), [sheet.id, "keeper", null]);

  // An operative can be given an entry by hand, if the sheet has it.
  const edit = (profile_id) => war.send("PUT", `operatives/${osk.id}`, { name: "Osk", role: "Stoker", profile_id }, war.ansel);
  await assertError(await edit("nobody"), 400, "invalid");
  assert.equal((await edit("keeper")).status, 204);
  assert.deepEqual(await linked(), [sheet.id, "keeper", "keeper"]);
  assert.equal((await war.undoLast()).status, 204);

  // The team and its operatives were linked as one.
  const [first] = (await war.changes()).filter(({ kind, fields }) => kind === "team" && fields.includes("sheet_id"));
  assert.equal((await war.send("POST", `changes/${first.id}/undo`, undefined, war.ansel)).status, 204);
  assert.deepEqual(await linked(), [null, null, null]);
  assert.equal((await link({ sheet_id: sheet.id })).status, 200);

  // Another campaign, with the same sheet.
  const second = await started("Second", war.ansel);
  const [faction] = (await read(`campaigns/${second}`, war.ansel)).factions;
  const send = (method, path, body) =>
    post(`/api/campaigns/${second}/${path}`, { method, headers: { cookie: war.ansel }, body: body && JSON.stringify(body) });
  const other = await (await send("POST", "teams", { name: "Again", faction_id: faction.id, owner_id: war.ids.ansel })).json();
  assert.equal((await send("PUT", `teams/${other.id}/sheet`, { sheet_id: sheet.id })).status, 200);
  const uses = async (cookie) => (await read(`sheets/${sheet.id}`, cookie)).teams.map(({ team_name }) => team_name);
  assert.deepEqual((await uses(war.ansel)).sort(), ["Again", team.name].sort());
  // Bram is not in the second campaign, and does not learn of it.
  assert.deepEqual(await uses(war.bram), [team.name]);

  // While it is used it stays. Afterwards its owner can bring it back.
  await assertError(await sheets("DELETE", `/${sheet.id}`, undefined, war.ansel), 409, "conflict");
  assert.equal((await send("DELETE", `teams/${other.id}/sheet`)).status, 204);
  assert.equal((await war.send("DELETE", `teams/${team.id}/sheet`, undefined, war.bram)).status, 204);
  assert.equal((await sheets("DELETE", `/${sheet.id}`, undefined, war.ansel)).status, 204);
  await assertError(await get(`sheets/${sheet.id}`, war.bram), 404, "not_found");
  assert.ok(!(await namesOf(war.bram)).includes("Used"));
  assert.ok((await read("sheets", war.ansel)).find(({ id }) => id === sheet.id).removed_at);
  await assertError(await link({ sheet_id: sheet.id }), 400, "invalid");
  assert.equal((await sheets("POST", `/${sheet.id}/restore`, undefined, war.ansel)).status, 204);
  assert.ok((await namesOf(war.bram)).includes("Used"));
  assert.equal(tam.team_id, team.id);
});

test("a team starts a sheet from its operatives, however many there are", async () => {
  const war = await played("New sheet");
  const [team] = war.teams;
  for (let at = 0; at < 14; at++) {
    await war.send("POST", `teams/${team.id}/operatives`, { name: `Number ${at}`, role: at < 3 ? "Gunner" : "" }, war.ansel);
  }
  const before = await war.details();
  const response = await war.send("PUT", `teams/${team.id}/sheet`, {}, war.bram);
  assert.equal(response.status, 200);
  const sheet = await response.json();
  assert.deepEqual([sheet.owner_id, sheet.name], [war.ids.bram, team.kind || team.name]);
  const { operatives } = JSON.parse(sheet.content);
  assert.deepEqual(operatives.map(({ name }) => name), ["Gunner", ...Array.from({ length: 11 }, (_, at) => `Number ${at + 3}`)]);
  const linked = (await war.details()).operatives.map(({ profile_id }) => operatives.find(({ id }) => id === profile_id).name);
  assert.deepEqual(linked.slice(0, 4), ["Gunner", "Gunner", "Gunner", "Number 3"]);
  assert.equal((await war.undoLast()).status, 204);
  assert.deepEqual(await war.details(), before);
});

test("a team only uses sheets of players in its War", async () => {
  const war = await played("Whose sheets");
  const elsewhere = await started("Bram alone", war.bram);
  const [faction] = (await read(`campaigns/${elsewhere}`, war.bram)).factions;
  const send = (path, method, body) =>
    post(`/api/campaigns/${elsewhere}/${path}`, { method, headers: { cookie: war.bram }, body: JSON.stringify(body) });
  const team = await (await send("teams", "POST", { name: "Alone", faction_id: faction.id, owner_id: war.ids.bram })).json();
  // Bram sees the sheet, but others in that campaign might not know Ansel.
  const sheet = await filledIn("Of Ansel", war.ansel);
  await assertError(await send(`teams/${team.id}/sheet`, "PUT", { sheet_id: sheet.id }), 400, "invalid");
  await assertError(await war.send("PUT", "teams/nobody/sheet", {}, war.ansel), 404, "not_found");
  await assertError(await war.send("PUT", `teams/${war.teams[0].id}/sheet`, {}, war.cato), 404, "not_found");
});

test("a code brings one player into a War, but into none of its campaigns", async () => {
  const { cookies, ids } = await campaigns();
  const id = await started("Join", cookies.ansel);
  const war_id = await warOf(id, cookies.ansel);
  const code = await invite(cookies.ansel, war_id);
  // A player of the War does not use it up.
  assert.equal((await enter(code, cookies.ansel)).status, 200);
  const joined = await enter(` ${code.toLowerCase()}`, cookies.bram);
  assert.deepEqual(await joined.json(), { war_id });
  assert.deepEqual(await warPlayers(id), [ids.ansel, ids.bram]);
  assert.deepEqual(await playersOf(id, cookies.bram), ["Ansel"]);
  // Again, as after a lost answer.
  assert.equal((await enter(code, cookies.bram)).status, 200);
  await assertError(await enter(code, cookies.cato), 404, "not_found");
  assert.deepEqual(await warPlayers(id), [ids.ansel, ids.bram]);
});

test("the players of a War join its campaigns without a code", async () => {
  const { cookies, ids } = await campaigns();
  const id = await started("One tap", cookies.ansel);
  const war_id = await warOf(id, cookies.ansel);
  await assertError(await joinCampaign(id, cookies.bram), 404, "not_found");
  await enter(await invite(cookies.ansel, war_id), cookies.bram);
  // Twice at the same time, as with a double tap.
  const responses = await Promise.all([1, 2].map(() => joinCampaign(id, cookies.bram)));
  assert.deepEqual(responses.map(({ status }) => status), [204, 204]);
  assert.deepEqual(await playersOf(id, cookies.bram), ["Ansel", "bram"]);
  const [{ joined }] = (await read(`wars/${war_id}`, cookies.bram)).campaigns;
  assert.deepEqual(joined.sort(), [ids.ansel, ids.bram].sort());
  // The database refuses others too.
  await assert.rejects(add("memberships", { campaign_id: id, user_id: ids.cato, joined_at: 1 }), /only players of a War/);
});

test("who has not joined a campaign of the War only looks at it", async () => {
  const war = await played("Looking");
  const battle = await war.add();
  await enter(await invite(war.ansel, war.war_id), war.dara);
  const story = async (edit) => {
    const response = await war.send("POST", "lore", { kind: "story", title: "T", body: "B", visibility: "public", ...edit }, war.ansel);
    return (await response.json()).id;
  };
  const [open, secret] = [await story(), await story({ visibility: "private" })];
  const seen = await read(`campaigns/${war.id}`, war.dara);
  assert.deepEqual(seen, await war.details());
  assert.deepEqual(seen.players.map(({ name }) => name), ["Ansel", "bram"]);
  assert.deepEqual(seen.war_players.map(({ name }) => name), ["Ansel", "Dara", "bram"]);
  assert.deepEqual((await read(`campaigns/${war.id}/lore`, war.dara)).map(({ id }) => id), [open]);
  await assertError(await get(`campaigns/${war.id}/lore/${secret}`, war.dara), 404, "not_found");
  assert.ok(!JSON.stringify(await read(`campaigns/${war.id}/changes`, war.dara)).includes(secret));
  await read(`campaigns/${war.id}/galaxy`, war.dara);

  const [{ id: change }] = await war.changes();
  const before = await war.changes();
  for (const [method, path, body] of [
    ["PATCH", "", { name: "Mine" }], ["POST", `changes/${change}/undo`], ["PUT", "next-games", war.report], ["POST", "battles", war.report],
    ["PUT", `battles/${battle.id}/confirmation`, battle], ["DELETE", `battles/${battle.id}`], ["POST", "factions", {}],
    ["POST", "teams", {}], ["DELETE", `teams/${war.teams[2].id}`], ["POST", "galaxy", {}], ["DELETE", "galaxy/1"],
    ["POST", "lore", {}], ["DELETE", `lore/${open}`], ["POST", "pictures", {}],
  ]) await assertError(await war.send(method, path, body, war.dara), 403, "forbidden");
  assert.deepEqual(await war.changes(), before);
  // After that, they take part.
  assert.equal((await joinCampaign(war.id, war.dara)).status, 204);
  assert.equal((await war.confirm(battle, war.dara)).status, 204);
});

test("any player of a War can change its name", async () => {
  const { cookies } = await campaigns();
  const id = await started("Old name", cookies.ansel);
  const war_id = await warOf(id, cookies.ansel);
  const rename = (name, cookie) => post(`/api/wars/${war_id}`, { method: "PATCH", headers: { cookie }, body: JSON.stringify({ name }) });
  await assertError(await rename("Mine", cookies.bram), 404, "not_found");
  await enter(await invite(cookies.ansel, war_id), cookies.bram);
  for (const name of [" ", "x".repeat(101), 5]) await assertError(await rename(name, cookies.bram), 400, "invalid");
  assert.equal((await rename(" New name ", cookies.bram)).status, 204);
  const { war, campaigns: [{ campaign }] } = await read(`wars/${war_id}`, cookies.ansel);
  assert.deepEqual([war.name, campaign.name], ["New name", "Old name"]);
});

test("codes that lead into no War, or no longer do, bring nobody in", async () => {
  const { cookies } = await campaigns();
  const war_id = await warOf(await started("Closed", cookies.ansel), cookies.ansel);
  const plain = await invite(cookies.ansel);
  await assertError(await enter(plain, cookies.bram), 404, "not_found");
  const expired = await invite(cookies.ansel, war_id);
  await database.prepare("UPDATE invites SET expires_at = ? WHERE war_id = ?").bind(now() - 1, war_id).run();
  for (const code of [expired, "", "wrong", "x".repeat(300)]) {
    await assertError(await enter(code, cookies.bram), 404, "not_found");
  }
  await assertError(await enter(5, cookies.bram), 400, "invalid");
  await assertError(await enter(expired), 401, "signed_out");
  // The plain code still works for what it is for.
  assert.ok((await openInvites(cookies.ansel)).some(({ hint }) => plain.startsWith(hint)));
});

test("two players cannot join with the same code at the same time", async () => {
  const { cookies } = await campaigns();
  const id = await started("Race", cookies.ansel);
  const code = await invite(cookies.ansel, await warOf(id, cookies.ansel));
  const responses = await Promise.all([cookies.bram, cookies.cato].map((c) => enter(code, c)));
  assert.deepEqual(responses.map(({ status }) => status).sort(), [200, 404]);
  assert.equal((await warPlayers(id)).length, 2);
});

test("the code of a War also signs in: with a new account, or an old one", async () => {
  const { cookies, ids } = await campaigns();
  await forgetGuesses();
  const id = await started("Newcomers", cookies.ansel);
  const war_id = await warOf(id, cookies.ansel);
  const erin = { id: "1234567890123456799", username: "erin", global_name: "Erin" };
  const cookie = session(await signIn(erin, await invite(cookies.ansel, war_id)));
  assert.deepEqual((await read(`wars/${war_id}`, cookie)).players.map(({ name }) => name), ["Ansel", "Erin"]);
  await signIn(BRAM, await invite(cookies.ansel, war_id));
  const players = await warPlayers(id);
  assert.deepEqual([players.length, players[2]], [3, ids.bram]);
});

test("only players of a War see, create and cancel its codes", async () => {
  const { cookies } = await campaigns();
  const war_id = await warOf(await started("Codes", cookies.ansel), cookies.ansel);
  await invite(cookies.ansel, war_id);
  const path = `wars/${war_id}/invites`;
  const [open, ...others] = await read(path, cookies.ansel);
  assert.equal(others.length, 0);
  assert.ok(!(await openInvites(cookies.ansel)).some((code) => code.id === open.id));
  await assertError(await get(path, cookies.cato), 404, "not_found");
  await assertError(await post(`/api/${path}`, { headers: { cookie: cookies.cato } }), 404, "not_found");
  const remove = (where, cookie) => post(`/api/${where}/${open.id}`, { method: "DELETE", headers: { cookie } });
  await assertError(await remove(path, cookies.cato), 404, "not_found");
  await assertError(await remove("invites", cookies.cato), 404, "not_found");
  assert.equal((await remove(path, cookies.ansel)).status, 204);
  assert.deepEqual(await read(path, cookies.ansel), []);
});

const write = (cookie, method, path, body) =>
  post(`/api/campaigns/ours/lore${path}`, { method, headers: { cookie }, body: body && JSON.stringify(body) });

const TALE = { kind: "story", title: "The Cold Lamp", body: "It burns\nwithout heat.", visibility: "public" };
const parsed = ({ links, holders, pictures, ...entry }) => ({
  ...entry, links: links ? JSON.parse(links) : [], holders: holders ? JSON.parse(holders) : [],
  pictures: pictures ? JSON.parse(pictures) : [],
});
const loreOf = async (cookie, id) => parsed(await read(`campaigns/ours/lore/${id}`, cookie));

/** Writes an entry and returns its ID. */
async function told(cookie, edit = {}) {
  const response = await write(cookie, "POST", "", { ...TALE, ...edit });
  assert.equal(response.status, 200);
  return (await response.json()).id;
}

/** Saves an entry as a player sees it, with something changed. */
async function retell(cookie, id, edit) {
  const seen = await loreOf(cookie, id);
  return write(cookie, "PUT", `/${id}`, { ...seen, seen_at: seen.updated_at, ...edit });
}

test("any player writes, edits, removes and restores public lore", async () => {
  const { cookies, ids } = await campaigns();
  const id = await told(cookies.ansel, { title: " The Cold Lamp ", links: [{ kind: "place", id: at(2) }] });
  const entry = await loreOf(cookies.dara, id);
  assert.equal(entry.title, "The Cold Lamp");
  assert.equal(entry.body, TALE.body);
  assert.equal(entry.author_id, ids.ansel);
  assert.deepEqual(entry.links, [{ kind: "place", id: at(2) }]);
  const listed = (await read("campaigns/ours/lore", cookies.dara)).find((one) => one.id === id);
  assert.equal(listed.opening, TALE.body);
  assert.deepEqual(parsed(listed).links, entry.links);

  assert.equal((await retell(cookies.dara, id, { title: "The Warm Lamp", kind: "relic" })).status, 204);
  assert.equal((await loreOf(cookies.bram, id)).title, "The Warm Lamp");
  assert.equal((await loreOf(cookies.bram, id)).author_id, ids.ansel);
  assert.equal((await write(cookies.bram, "DELETE", `/${id}`)).status, 204);
  await assertError(await get(`campaigns/ours/lore/${id}`, cookies.ansel), 404, "not_found");
  const [removal, edit] = await log(cookies.ansel);
  assert.equal((await undo(removal.id, cookies.ansel)).status, 204);
  assert.equal((await undo(edit.id, cookies.ansel)).status, 204);
  assert.equal((await loreOf(cookies.bram, id)).title, "The Cold Lamp");
});

test("lore has to make sense", async () => {
  const { cookies, ids } = await campaigns();
  for (const wrong of [
    { title: " " }, { title: "x".repeat(101) }, { body: "" }, { body: "x".repeat(20_001) }, { kind: "rumour" },
    { visibility: "secret" }, { shared_with_id: ids.bram }, { visibility: "private", shared_with_id: ids.cato },
    { visibility: "private", shared_with_id: ids.ansel }, { visibility: "private", shared_with_id: "nobody" },
  ]) {
    await assertError(await write(cookies.ansel, "POST", "", { ...TALE, ...wrong }), 400, "invalid");
  }
  await assertError(await write(cookies.cato, "POST", "", TALE), 404, "not_found");
});

test("an edit does not overwrite one that the player has not seen", async () => {
  const { cookies } = await campaigns();
  const id = await told(cookies.ansel);
  await database.prepare("UPDATE lore_entries SET updated_at = 5 WHERE id = ?").bind(id).run();
  const seen = await loreOf(cookies.bram, id);
  assert.equal((await retell(cookies.ansel, id, { body: "First" })).status, 204);
  const late = await write(cookies.bram, "PUT", `/${id}`, { ...seen, seen_at: seen.updated_at, body: "Second" });
  await assertError(late, 409, "conflict");
  assert.equal((await loreOf(cookies.bram, id)).body, "First");
});

test("only the author decides who reads an entry, also by an undo", async () => {
  const { cookies, ids } = await campaigns();
  const id = await told(cookies.ansel, { visibility: "private", shared_with_id: ids.bram });
  for (const name of ["dara", "cato"]) {
    await assertError(await get(`campaigns/ours/lore/${id}`, cookies[name]), 404, "not_found");
    const edit = { ...TALE, seen_at: now() };
    await assertError(await write(cookies[name], "PUT", `/${id}`, edit), 404, "not_found");
    await assertError(await write(cookies[name], "DELETE", `/${id}`), 404, "not_found");
  }
  // The other player can write, but not pass it on.
  assert.equal((await retell(cookies.bram, id, { body: "By Bram" })).status, 204);
  for (const readers of [{ visibility: "public", shared_with_id: null }, { shared_with_id: null }, { shared_with_id: ids.dara }]) {
    await assertError(await retell(cookies.bram, id, readers), 400, "invalid");
  }
  assert.equal((await retell(cookies.ansel, id, { visibility: "public", shared_with_id: null })).status, 204);
  assert.equal((await loreOf(cookies.dara, id)).body, "By Bram");
  assert.equal((await retell(cookies.ansel, id, { visibility: "private", shared_with_id: ids.bram })).status, 204);
  const [hiding] = await log(cookies.bram);
  assert.equal(hiding.thing_id, id);
  await assertError(await undo(hiding.id, cookies.bram), 409, "conflict");
  await assertError(await get(`campaigns/ours/lore/${id}`, cookies.dara), 404, "not_found");
  assert.equal((await undo(hiding.id, cookies.ansel)).status, 204);
  assert.equal((await loreOf(cookies.dara, id)).visibility, "public");
});

test("a link to a hidden entry gives nothing away, and survives an edit", async () => {
  const { cookies } = await campaigns();
  const secret = await told(cookies.ansel, { title: "Betrayal", visibility: "private" });
  const open = await told(cookies.ansel);
  const planet = { kind: "place", id: at(2) };
  const hidden = { kind: "entry", id: secret };
  const known = { kind: "entry", id: open };
  const id = await told(cookies.ansel, { links: [hidden, planet, known, { kind: "team", id: "gone" }] });
  assert.deepEqual((await loreOf(cookies.ansel, id)).links, [hidden, planet, known]);
  assert.deepEqual((await loreOf(cookies.dara, id)).links, [planet, known]);
  for (const path of ["lore", `lore/${id}`, "changes"]) {
    const text = JSON.stringify(await read(`campaigns/ours/${path}`, cookies.dara));
    assert.ok(!text.includes(secret) && !text.includes("Betrayal"), path);
  }

  // Dara takes one away, and the hidden one stays. Guessing it does not add it.
  assert.equal((await retell(cookies.dara, id, { links: [known] })).status, 204);
  assert.deepEqual((await loreOf(cookies.ansel, id)).links, [hidden, known]);
  const guess = await write(cookies.dara, "POST", "", { ...TALE, links: [hidden, known] });
  const answer = parsed(await guess.json());
  assert.deepEqual(answer.links, [known]);

  // The log does not say that a link changed that the player cannot see.
  assert.equal((await retell(cookies.ansel, id, { links: [known] })).status, 204);
  assert.deepEqual((await log(cookies.dara))[0].fields, []);

  // An entry that becomes private takes the links to it along.
  assert.equal((await retell(cookies.ansel, open, { visibility: "private" })).status, 204);
  assert.deepEqual((await loreOf(cookies.dara, id)).links, []);
});

test("an entry has a place in the chronicle, which gives nothing away about hidden ones", async () => {
  const { cookies } = await campaigns();
  const before = JSON.stringify(await read("campaigns/ours/lore", cookies.dara));
  const secret = await told(cookies.ansel, { title: "Betrayal", visibility: "private", chronicle_at: 7 });
  assert.equal(JSON.stringify(await read("campaigns/ours/lore", cookies.dara)), before);
  const placeOf = async (cookie, id) => (await read("campaigns/ours/lore", cookie)).find((one) => one.id === id)?.chronicle_at;
  assert.equal(await placeOf(cookies.ansel, secret), 7);
  assert.equal(await placeOf(cookies.dara, secret), undefined);

  const id = await told(cookies.ansel, { chronicle_at: 0 });
  assert.equal(await placeOf(cookies.dara, id), 0);
  assert.equal((await retell(cookies.dara, id, { chronicle_at: null })).status, 204);
  assert.equal(await placeOf(cookies.ansel, id), null);
  assert.equal((await undo((await log(cookies.ansel))[0].id, cookies.ansel)).status, 204);
  assert.equal(await placeOf(cookies.dara, id), 0);
  await assertError(await write(cookies.ansel, "POST", "", { ...TALE, chronicle_at: -1 }), 400, "invalid");
});

test("a relic remembers who held it", async () => {
  const { cookies } = await campaigns();
  const guard = (since, id = "ours-faction") => ({ kind: "faction", id, since });
  const relic = { kind: "relic", holders: [guard(9), guard(0), guard(5, "theirs-faction"), guard(5, "gone")] };
  const id = await told(cookies.ansel, relic);
  assert.deepEqual((await loreOf(cookies.dara, id)).holders, [guard(0), guard(9)]);
  assert.equal((await retell(cookies.dara, id, { holders: [guard(0)] })).status, 204);
  assert.deepEqual((await loreOf(cookies.ansel, id)).holders, [guard(0)]);
  assert.equal((await retell(cookies.dara, id, { kind: "story" })).status, 204);
  assert.deepEqual((await loreOf(cookies.ansel, id)).holders, []);
  const wrong = { ...TALE, ...relic, holders: [{ kind: "entry", id: "public", since: 0 }] };
  await assertError(await write(cookies.ansel, "POST", "", wrong), 400, "invalid");
});

/** A part of a JPEG file. */
const part = (kind, ...content) => {
  const bytes = Buffer.concat(content.map((one) => Buffer.from(one)));
  return Buffer.concat([Buffer.from([0xff, kind, (bytes.length + 2) >> 8, (bytes.length + 2) & 255]), bytes]);
};
/** A JPEG file with a place in it, as a camera writes it. The server never looks at the pixels. */
const photo = ({ width = 40, height = 30, pixels = 100 } = {}) => Buffer.concat([
  Buffer.from([0xff, 0xd8]), part(0xe1, "Exif\0\0", "taken at home"), part(0xdb, new Uint8Array(65)),
  part(0xc0, [8, height >> 8, height & 255, width >> 8, width & 255, 1, 1, 0x11, 0]), part(0xda, [1, 1, 0, 0, 63, 0]),
  Buffer.alloc(pixels, 7), Buffer.from([0xff, 0xd9]), Buffer.from("a film from home"),
]);

const upload = (cookie, body = photo(), campaign = "ours") =>
  post(`/api/campaigns/${campaign}/pictures`, { headers: { cookie, "content-type": "image/jpeg" }, body });

/** Adds a picture and returns it as an edit takes it. */
async function pictured(cookie, about = "") {
  const response = await upload(cookie);
  assert.equal(response.status, 200);
  return { ...(await response.json()), about };
}

const look = (cookie, entry, { id }, headers = {}) =>
  server.fetch(`/api/campaigns/ours/lore/${entry}/pictures/${id}`, { headers: { ...(cookie && { cookie }), ...headers } });

const stored = async () => (await (await server.getWorker().getEnv()).IMAGES.list()).objects.map(({ key }) => key);
const cleanUp = () => server.getWorker().scheduled({ cron: "30 4 * * *", scheduledTime: new Date() });
/** As if a picture had not been in any story for some days already. */
const unusedFor = (days, { id }) =>
  database.prepare("UPDATE pictures SET unused_since = ? WHERE id = ? AND unused_since IS NOT NULL").bind(now() - days * DAY, id).run();

test("a story has pictures, without what a camera wrote into them", async () => {
  const { cookies } = await campaigns();
  const [one, two] = [await pictured(cookies.ansel, " The lamp "), await pictured(cookies.ansel)];
  assert.deepEqual([one.width, one.height], [40, 30]);
  // The server knows the size itself.
  const id = await told(cookies.ansel, { pictures: [{ ...one, width: 9000 }, two, one] });
  assert.deepEqual((await loreOf(cookies.dara, id)).pictures, [{ ...one, about: "The lamp" }, two]);

  const response = await look(cookies.dara, id, one);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("content-type"), "image/jpeg");
  assert.equal(response.headers.get("x-content-type-options"), "nosniff");
  assert.equal(response.headers.get("cache-control"), "private, no-cache");
  const file = Buffer.from(await response.arrayBuffer());
  assert.deepEqual(file.subarray(0, 4), Buffer.from([0xff, 0xd8, 0xff, 0xdb]));
  assert.ok(!file.includes("home"));

  // A browser that has it already only asks whether it may still show it.
  const again = await look(cookies.dara, id, one, { "if-none-match": response.headers.get("etag") });
  assert.equal(again.status, 304);
  assert.equal((await again.arrayBuffer()).byteLength, 0);

  // Lists do not say anything about pictures, so they stay as small as before.
  assert.ok(!JSON.stringify(await read("campaigns/ours/lore", cookies.dara)).includes(one.id));
});

test("nobody gets a picture of a story that they cannot read, even with its address", async () => {
  const { cookies, ids } = await campaigns();
  const secret = await pictured(cookies.ansel, "Betrayal");
  const id = await told(cookies.ansel, { pictures: [secret], visibility: "private", shared_with_id: ids.bram });
  assert.equal((await look(cookies.ansel, id, secret)).status, 200);
  const { headers } = await look(cookies.bram, id, secret);
  const known = { "if-none-match": headers.get("etag") };
  for (const name of ["dara", "cato"]) {
    await assertError(await look(cookies[name], id, secret), 404, "not_found");
    await assertError(await look(cookies[name], id, secret, known), 404, "not_found");
    await assertError(await look(cookies[name], "public", secret), 404, "not_found");
  }
  await assertError(await look(undefined, id, secret), 401, "signed_out");
  assert.ok(!JSON.stringify(await log(cookies.dara)).includes(secret.id));

  // Putting it into a story of their own does not help.
  const own = await told(cookies.dara, { pictures: [secret] });
  assert.deepEqual((await loreOf(cookies.dara, own)).pictures, []);
  await assertError(await look(cookies.dara, own, secret), 404, "not_found");
  assert.equal((await retell(cookies.dara, own, { pictures: [secret] })).status, 204);
  await assertError(await look(cookies.dara, own, secret), 404, "not_found");
  const elsewhere = await write(cookies.cato, "POST", "", { ...TALE, pictures: [secret] });
  await assertError(elsewhere, 404, "not_found");

  // Whoever can read the story can keep its pictures in it, and add others.
  const other = await pictured(cookies.bram);
  assert.equal((await retell(cookies.bram, id, { pictures: [other, secret] })).status, 204);
  assert.deepEqual((await loreOf(cookies.ansel, id)).pictures, [other, secret]);

  // It follows the story, in both directions.
  assert.equal((await retell(cookies.ansel, id, { visibility: "public", shared_with_id: null })).status, 204);
  assert.equal((await look(cookies.dara, id, secret)).status, 200);
  await assertError(await look(cookies.cato, id, secret), 404, "not_found");
  assert.equal((await retell(cookies.ansel, id, { visibility: "private" })).status, 204);
  await assertError(await look(cookies.dara, id, secret, known), 404, "not_found");
});

test("only pictures of a sensible size are kept", async () => {
  const { cookies, ids } = await campaigns();
  const before = await stored();
  const wrong = ["", "<svg onload='alert(1)'/>", photo().subarray(0, 60), photo({ width: 1601 }), photo({ height: 0 }), photo({ pixels: 1_500_000 })];
  for (const body of wrong) await assertError(await upload(cookies.ansel, body), 400, "invalid");
  await assertError(await upload(cookies.cato), 404, "not_found");
  await assertError(await upload(undefined), 401, "signed_out");
  assert.equal((await upload(cookies.ansel)).status, 200);
  assert.equal((await stored()).length, before.length + 1);
  const many = Array.from({ length: 11 }, (_, index) => ({ id: `${index}`, width: 1, height: 1 }));
  await assertError(await write(cookies.ansel, "POST", "", { ...TALE, pictures: many }), 400, "invalid");
  const long = { ...(await pictured(cookies.ansel)), about: "x".repeat(201) };
  await assertError(await write(cookies.ansel, "POST", "", { ...TALE, pictures: [long] }), 400, "invalid");

  // Nobody fills the storage in a day.
  await database.prepare(`INSERT INTO pictures (id, campaign_id, added_by_id, added_at, width, height)
    SELECT 'many-' || key, 'ours', ?, ?, 1, 1 FROM json_each(?)`).bind(ids.dara, now(), JSON.stringify(Array(100).fill(0))).run();
  await assertError(await upload(cookies.dara), 400, "invalid");
  await database.prepare("DELETE FROM pictures WHERE id LIKE 'many-%'").run();
  assert.equal((await upload(cookies.dara)).status, 200);
});

test("a removed picture comes back with an undo, and leaves the storage after a month", async () => {
  const { cookies } = await campaigns();
  const [kept, gone] = [await pictured(cookies.ansel, "Kept"), await pictured(cookies.ansel, "Gone")];
  const id = await told(cookies.ansel, { pictures: [kept, gone] });
  assert.equal((await retell(cookies.bram, id, { pictures: [kept] })).status, 204);
  await assertError(await look(cookies.ansel, id, gone), 404, "not_found");
  const [removal] = await log(cookies.ansel);
  assert.deepEqual(removal.fields, ["pictures"]);

  // It is there for a month, also for someone who did not add it.
  await cleanUp();
  await unusedFor(29, gone);
  await cleanUp();
  assert.equal((await undo(removal.id, cookies.dara)).status, 204);
  assert.deepEqual((await loreOf(cookies.ansel, id)).pictures, [kept, gone]);
  assert.equal((await look(cookies.dara, id, gone)).status, 200);
  // From then on it counts as used, however long it was not.
  await unusedFor(90, gone);
  assert.equal((await retell(cookies.bram, id, { title: "Another title" })).status, 204);
  await cleanUp();
  assert.equal((await look(cookies.dara, id, gone)).status, 200);

  assert.equal((await retell(cookies.bram, id, { pictures: [kept] })).status, 204);
  const [again] = await log(cookies.ansel);
  await cleanUp();
  await unusedFor(32, gone);
  await cleanUp();
  const files = await stored();
  assert.ok(files.includes(kept.id) && !files.includes(gone.id));
  assert.equal(await row("pictures", gone.id), null);
  assert.equal((await undo(again.id, cookies.ansel)).status, 204);
  assert.deepEqual((await loreOf(cookies.ansel, id)).pictures, [kept]);

  // The pictures of a removed story go the same way.
  assert.equal((await write(cookies.ansel, "DELETE", `/${id}`)).status, 204);
  await cleanUp();
  assert.ok((await stored()).includes(kept.id));
  await unusedFor(32, kept);
  await cleanUp();
  assert.ok(!(await stored()).includes(kept.id));
  const [removed] = await log(cookies.ansel);
  assert.equal((await undo(removed.id, cookies.ansel)).status, 204);
  assert.deepEqual((await loreOf(cookies.ansel, id)).pictures, []);
});

test("a search finds titles and texts, and never hidden ones", async () => {
  const { cookies } = await campaigns();
  const water = await told(cookies.ansel, { title: "Água negra", body: "100% of the Quarry_Deep drowned." });
  const secret = await told(cookies.ansel, { title: "Quarry secret", visibility: "private" });
  const search = async (cookie, words) =>
    (await read(`campaigns/ours/lore?search=${encodeURIComponent(words)}`, cookie)).map(({ id }) => id);
  for (const words of ["água", "ÁGUA", "drowned quarry", "100%", "quarry_d", "  negra  "]) {
    assert.deepEqual(await search(cookies.dara, words), [water], words);
  }
  for (const words of ["quarry%deep", "quarry secret", "drowned lamp", "' OR 1=1 --"]) {
    assert.deepEqual(await search(cookies.dara, words), [], words);
  }
  assert.deepEqual((await search(cookies.ansel, "quarry")).sort(), [secret, water].sort());
  assert.deepEqual(await search(cookies.dara, ""), (await read("campaigns/ours/lore", cookies.dara)).map(({ id }) => id));
});

test("the galaxy keeps what players do, as the rules allow it", async () => {
  const war = await played("Galaxy");
  await war.confirm(await war.add({ ...war.report, outcome: "side_a" }), war.bram);
  const design = (planet, name = "Lantern Hold") =>
    ({ type: "design", place: at(planet), name, kind: "ice", seed: 1, radius: 1 });
  const sides = [{ player: war.ids.ansel, team: war.teams[0].id }, { player: war.ids.bram, team: war.teams[1].id }];
  const before = await war.galaxy();
  for (const wrong of [
    {}, { type: "conquer" }, design(2), { ...design(1), place: "nowhere" }, { type: "travel", to: HOME },
    { type: "build", system: HOME, name: "Mine", orbits: [] },
    // Only the server begins a campaign, and a game only counts with the word of both players.
    { type: "begin", system: HOME },
    { type: "fight", battle: "mine", place: at(2), sides, winner: 0 },
  ]) await assertError(await war.deed(wrong), 400, "invalid");
  await assertError(await war.deed(design(1), war.bram), 400, "invalid");
  await assertError(await war.deed(design(1), war.cato), 404, "not_found");
  assert.deepEqual(await war.galaxy(), before);

  assert.equal((await war.deed(design(1))).status, 204);
  const entry = (await war.galaxy()).at(-1);
  assert.deepEqual(entry, { number: 3, campaign: war.id, player: war.ids.ansel, at: entry.at, deed: design(1) });
  // Someone who has not seen the last entry has to look first, also when both act at once.
  await assertError(await war.deed(design(1), war.ansel, 2), 409, "conflict");
  const answers = await Promise.all(["One", "Other"].map((name) => war.deed(design(1, name), war.ansel, 3)));
  assert.deepEqual(answers.map(({ status }) => status).sort(), [204, 409]);

  // Everyone can take something back, and undo that.
  const takeBack = (number, cookie) => war.send("DELETE", `galaxy/${number}`, undefined, cookie);
  await assertError(await takeBack(3, war.cato), 404, "not_found");
  await assertError(await takeBack(1, war.ansel), 409, "conflict");
  await assertError(await takeBack(9, war.bram), 404, "not_found");
  assert.equal((await takeBack(4, war.bram)).status, 204);
  assert.deepEqual((await war.galaxy()).at(-1), entry);
  assert.equal((await war.undoLast()).status, 204);
  assert.equal((await war.galaxy()).length, 3);
});

test("the campaigns of a War share the galaxy, but not where players are", async () => {
  const war = await played("Shared");
  // Dara is only in the second campaign, and Bram only in the first.
  const start = "DBBJ-009P-P00F";
  const { id: other, send } = await another(war, "second", ["ansel", "dara"], start);
  const galaxy = (cookie = war.dara) => read(`campaigns/${other}/galaxy`, cookie);
  const teams = await teamsFor(other, war.ansel, [[war.one, war.ids.ansel], [war.two, war.ids.dara]]);

  // Ansel takes a planet in the first campaign, and may shape it from the second.
  const battle = await war.add({ ...war.report, outcome: "side_a" });
  assert.equal((await war.confirm(battle, war.bram)).status, 204);
  assert.deepEqual(await galaxy(), await galaxy(war.ansel));
  assert.deepEqual((await galaxy()).slice(1), await war.galaxy());
  const design = (name) => ({ type: "design", place: at(1), name, kind: "ice", seed: 1, radius: 1 });
  const deed = async (deed, cookie) => send("POST", "galaxy", { known: (await galaxy()).at(-1).number, deed }, cookie);
  await assertError(await deed(design("Mine"), war.dara), 400, "invalid");
  assert.equal((await deed(design("Lantern Hold"), war.ansel)).status, 204);
  const shaped = (await war.galaxy()).at(-1);
  assert.deepEqual([shaped.number, shaped.campaign], [4, other]);

  // The first campaign sees that and can undo it. A game stays with the campaign it was played in.
  const kinds = async (id, cookie) => (await read(`campaigns/${id}/changes`, cookie)).map(({ kind }) => kind);
  assert.equal((await kinds(war.id, war.bram))[0], "deed");
  assert.deepEqual((await kinds(other, war.dara)).filter((kind) => kind !== "team"), ["deed"]);
  const [counted] = (await war.changes()).filter(({ kind }) => kind === "battle");
  await assertError(await send("POST", `changes/${counted.id}/undo`, undefined, war.dara), 404, "not_found");
  await assertError(await war.unconfirm(battle, war.bram), 409, "conflict");
  assert.equal((await war.undoLast()).status, 204);
  assert.equal((await galaxy()).length, 3);
  assert.equal((await war.unconfirm(battle, war.bram)).status, 204);
  assert.equal((await galaxy()).length, 2);

  // With warp travel, each campaign has its own places. Nobody plans a game where they are not.
  assert.equal((await deed({ type: "warp", on: true }, war.dara)).status, 204);
  const plan = (place) => send("PUT", "next-games", { place, team_a_id: teams[0].id, team_b_id: teams[1].id }, war.ansel);
  await assertError(await plan(at(1)), 400, "invalid");
  assert.equal((await plan(`${start}.1`)).status, 204);
  assert.equal((await war.send("PUT", "next-games", { place: at(1), team_a_id: war.teams[0].id, team_b_id: war.teams[1].id }, war.ansel)).status, 204);

  // A jump stays once something else happened where it went, also in the other campaign.
  assert.equal((await deed({ type: "travel", to: HOME }, war.dara)).status, 204);
  const jump = (await galaxy()).at(-1).number;
  const later = await war.add({ ...war.report, outcome: "side_a" });
  await war.confirm(later, war.bram);
  await assertError(await send("DELETE", `galaxy/${jump}`, undefined, war.dara), 409, "conflict");
  assert.equal((await war.unconfirm(later, war.bram)).status, 204);
  assert.equal((await send("DELETE", `galaxy/${jump}`, undefined, war.dara)).status, 204);
});

test("the campaigns of a War share factions, kill teams and operatives", async () => {
  const war = await played("Carried over");
  // Dara is only in the second campaign.
  const second = await another(war, "carried", ["ansel", "bram", "dara"]);
  const shared = async () => {
    const [here, there] = [await war.details(), await second.details()];
    for (const list of ["factions", "teams", "operatives"]) assert.deepEqual(here[list], there[list], list);
    return here;
  };
  const [lamps] = war.teams;
  assert.equal((await shared()).teams.length, 4);
  const recruit = async (name) => (await second.send("POST", `teams/${lamps.id}/operatives`, { name }, war.bram)).json();
  const [vesna, tam] = [await recruit("Vesna"), await recruit("Tam")];
  assert.equal((await shared()).operatives.length, 2);

  // A player who is not in a campaign leads a team there, but does not fight in it.
  const [knives] = await teamsFor(second.id, war.dara, [[war.one, war.ids.dara]]);
  assert.equal((await shared()).teams.length, 5);
  const game = { ...war.report, place: at(3), team_b_id: knives.id, fighters: [] };
  await assertError(await war.send("POST", "battles", game, war.ansel), 400, "invalid");
  await assertError(await war.send("PUT", "next-games", game, war.ansel), 400, "invalid");
  assert.equal((await second.send("PUT", "next-games", game, war.ansel)).status, 204);
  assert.deepEqual((await war.details()).next_games, []);

  // Who fell in one campaign does not fight in the other, and stays in the team.
  const fighter = (fate, { id: operative_id }) => ({ operative_id, kills: 0, fate, scar: "" });
  const battle = await war.add({ ...war.report, fighters: [fighter("fallen", vesna), fighter("standing", tam)] });
  const again = (one) => second.send("POST", "battles", { ...war.report, place: at(2), fighters: [fighter("standing", one)] }, war.ansel);
  assert.equal((await war.confirm(battle, war.bram)).status, 204);
  await assertError(await again(vesna), 400, "invalid");
  assert.equal((await again(tam)).status, 200);
  await assertError(await second.send("DELETE", `operatives/${vesna.id}`, undefined, war.dara), 409, "conflict");
  assert.equal((await second.details()).battles.length, 1);

  // Each campaign can undo what the other did with them, also what was done as one.
  const sheet = await filledIn("Carried", war.ansel);
  assert.equal((await war.send("PUT", `operatives/${tam.id}`, { name: "Tam", role: "lamp keeper" }, war.ansel)).status, 204);
  assert.equal((await war.send("PUT", `teams/${lamps.id}/sheet`, { sheet_id: sheet.id }, war.bram)).status, 200);
  const links = async () => {
    const { teams, operatives } = await shared();
    return [teams[0].sheet_id, operatives.find(({ id }) => id === tam.id).profile_id];
  };
  assert.deepEqual(await links(), [sheet.id, "keeper"]);
  const uses = (await read(`sheets/${sheet.id}`, war.bram)).teams;
  assert.deepEqual(uses, [{ campaign_id: war.id, campaign_name: "Carried over", team_id: lamps.id, team_name: lamps.name }]);
  const changes = await read(`campaigns/${second.id}/changes`, war.dara);
  assert.deepEqual(changes.slice(0, 2).map(({ kind }) => kind).sort(), ["operative", "team"]);
  // The battles of the first campaign are not among them.
  assert.equal(changes.filter(({ kind }) => kind === "battle").length, 1);
  assert.equal((await second.send("POST", `changes/${changes[0].id}/undo`, undefined, war.dara)).status, 204);
  assert.deepEqual(await links(), [null, null]);

  // An icon from one campaign stays when a player of the other changes the faction.
  const icon = await (await upload(war.ansel, photo({ width: 40, height: 40 }), war.id)).json();
  const { name, colour, sign } = war.three;
  const save = (send, cookie, name) => send("PUT", `factions/${war.three.id}`, { name, colour, sign, icon: icon.id }, cookie);
  assert.equal((await save(war.send, war.ansel, name)).status, 204);
  assert.equal((await save(second.send, war.dara, "Embers")).status, 204);
  assert.equal((await shared()).factions[2].name, "Embers");
  assert.equal((await get(`campaigns/${second.id}/factions/${war.three.id}/icons/${icon.id}`, war.dara)).status, 200);

  // A faction stays while a story of any campaign names it, if the player may see that story.
  const { id: choir } = await (await war.send("POST", "factions", { name: "Pale Choir", colour: "#c9a0ff", sign: "eye" }, war.ansel)).json();
  const tell = (visibility) => second.send("POST", "lore", { ...TALE, visibility, links: [{ kind: "faction", id: choir }] }, war.dara);
  const story = await (await tell("public")).json();
  await assertError(await war.send("DELETE", `factions/${choir}`, undefined, war.ansel), 409, "conflict");
  assert.equal((await second.send("DELETE", `lore/${story.id}`, undefined, war.dara)).status, 204);
  assert.equal((await tell("private")).status, 200);
  assert.equal((await war.send("DELETE", `factions/${choir}`, undefined, war.ansel)).status, 204);
});

test("no campaign is without a War", async () => {
  const { ids } = await campaigns();
  assert.ok(ids.ansel);
  await assert.rejects(add("campaigns", { id: "lost", name: "Lost", template: "conquest", created_at: 1 }), /needs a War/);
  await assert.rejects(database.prepare("UPDATE campaigns SET war_id = NULL WHERE id = 'ours'").run(), /needs a War/);
});

test("a story can be about a place in the galaxy", async () => {
  const { cookies } = await campaigns();
  const place = (id) => ({ kind: "place", id });
  const links = [place("DBBJ-009P-P00E"), place("DBBJ-009P-P00E.2"), place("nowhere")];
  const id = await told(cookies.ansel, { links });
  assert.deepEqual((await loreOf(cookies.ansel, id)).links, links.slice(0, 2));
});

/** Asks for one of the lists that belong to no campaign. */
const ask = (method, path, cookie, body) =>
  post(`/api/${path}`, { method, headers: { cookie }, body: body && JSON.stringify(body) });

async function given(method, path, cookie, body) {
  const response = await ask(method, path, cookie, body);
  assert.equal(response.status, 200, path);
  return response.json();
}

const RUIN = {
  origin: "Something we built", count: 2, shape: { kind: "l_shape", wall: 50 },
  size: { width: 450, depth: 400, height: 300 }, is_measured: true,
};
const contentOf = (item) => JSON.parse(item.content);
const saying = (item, content = {}) => ({ name: item.name, revision: item.revision, content: { ...contentOf(item), ...content } });

test("every player shares one list of terrain, which starts with the two boxes", async () => {
  const { cookies } = await campaigns();
  await assertError(await get("terrain"), 401, "signed_out");
  const list = await read("terrain", cookies.ansel);
  assert.deepEqual(await read("terrain", cookies.cato), list);
  const count = (origin) => list.map(contentOf).filter((one) => one.origin === origin).reduce((sum, one) => sum + one.count, 0);
  assert.equal(count("Kill Team: Armageddon"), 15);
  assert.equal(count("Ultimate Starter Set, 2023"), 9);
  // Nobody measured them, and they say so.
  assert.ok(list.every((one) => contentOf(one).size && !contentOf(one).is_measured));
  // Each can be saved as it is.
  for (const one of list) assert.deepEqual(await given("PUT", `terrain/${one.id}`, cookies.ansel, saying(one)), one);

  const ruin = await given("POST", "terrain", cookies.ansel, { name: " Ruin ", content: RUIN });
  assert.equal(ruin.name, "Ruin");
  assert.deepEqual(contentOf(ruin), RUIN);
  const more = await given("PUT", `terrain/${ruin.id}`, cookies.cato, saying(ruin, { count: 3 }));
  assert.equal(contentOf(more).count, 3);
  await assertError(await ask("PUT", `terrain/${ruin.id}`, cookies.ansel, saying(ruin, { count: 4 })), 409, "conflict");
  for (const wrong of [{}, { name: " ", content: RUIN }, { name: "Ruin", content: { ...RUIN, count: 100 } }]) {
    await assertError(await ask("POST", "terrain", cookies.ansel, wrong), 400, "invalid");
  }

  const [edited, added] = await read("terrain/changes", cookies.ansel);
  assert.deepEqual([edited.player, edited.name, edited.action, edited.is_undo], ["Cato", "Ruin", "edited", false]);
  assert.equal(added.action, "added");
  await assertError(await ask("POST", `terrain/changes/${added.id}/undo`, cookies.ansel), 409, "conflict");
  // Two players undoing the same change at once undo it once.
  const both = await Promise.all([cookies.ansel, cookies.cato].map((cookie) => ask("POST", `terrain/changes/${edited.id}/undo`, cookie)));
  assert.deepEqual(both.map(({ status }) => status).sort(), [204, 409]);
  assert.equal(contentOf(await read(`terrain/${ruin.id}`, cookies.ansel)).count, 2);

  assert.equal((await ask("DELETE", `terrain/${ruin.id}`, cookies.cato)).status, 204);
  await assertError(await get(`terrain/${ruin.id}`, cookies.ansel), 404, "not_found");
  const [removed] = await read("terrain/changes", cookies.ansel);
  assert.deepEqual([removed.name, removed.action], ["Ruin", "removed"]);
  // The changes of one list are not in the other.
  await assertError(await ask("POST", `missions/changes/${removed.id}/undo`, cookies.ansel), 404, "not_found");
  assert.equal((await ask("POST", `terrain/changes/${removed.id}/undo`, cookies.ansel)).status, 204);
  assert.deepEqual(contentOf(await read(`terrain/${ruin.id}`, cookies.ansel)), RUIN);
});

test("a mission uses the terrain in the list, and keeps it there", async () => {
  const { ansel, cato } = (await campaigns()).cookies;
  const ruin = await given("POST", "terrain", ansel, { name: "Kiln", content: RUIN });
  const unknown = await given("POST", "terrain", ansel, { name: "Unknown", content: { ...RUIN, size: null } });
  const placed = (terrain_id) => ({ terrain_id, x: 1500, y: 1100, turn: 45 });
  const layout = (pieces) => ({ width: 3000, depth: 2200, pieces, zones: [], objectives: [{ x: 100, y: 200 }] });
  const mission = (pieces) => ({ name: "The last lamp", content: { kind: "rescue", layout: layout(pieces) } });
  for (const pieces of [[placed("nothing")], [placed(unknown.id)], [{ ...placed(ruin.id), x: 3001 }]]) {
    await assertError(await ask("POST", "missions", ansel, mission(pieces)), 400, "invalid");
  }
  // More than the group owns is only a warning.
  const lamp = await given("POST", "missions", ansel, mission([1, 2, 3].map(() => placed(ruin.id))));
  const summary = (await read("missions", cato)).find(({ id }) => id === lamp.id);
  assert.deepEqual(summary, { id: lamp.id, name: "The last lamp", kind: "rescue", pieces: 3 });
  assert.deepEqual(await read(`missions/${lamp.id}`, cato), lamp);

  const refused = await assertError(await ask("DELETE", `terrain/${ruin.id}`, ansel), 409, "conflict");
  assert.match(refused.message, /The last lamp/);
  await assertError(await ask("PUT", `terrain/${ruin.id}`, ansel, saying(ruin, { size: null })), 409, "conflict");
  assert.equal((await ask("DELETE", `missions/${lamp.id}`, cato)).status, 204);
  assert.equal((await ask("DELETE", `terrain/${ruin.id}`, ansel)).status, 204);
  // It cannot come back before its terrain does.
  const [removed] = await read("missions/changes", ansel);
  const bringBack = () => ask("POST", `missions/changes/${removed.id}/undo`, ansel);
  await assertError(await bringBack(), 409, "conflict");
  const [gone] = await read("terrain/changes", ansel);
  assert.equal((await ask("POST", `terrain/changes/${gone.id}/undo`, ansel)).status, 204);
  assert.equal((await bringBack()).status, 204);
  assert.deepEqual(contentOf(await read(`missions/${lamp.id}`, ansel)), contentOf(lamp));
});

test("the next game can have a mission, which then stays", async () => {
  const war = await played("With a mission");
  const lamp = await given("POST", "missions", war.ansel, { name: "Lamp", content: {} });
  const [first, second] = war.teams;
  const plan = (place) => war.send("PUT", "next-games", { place, team_a_id: first.id, team_b_id: second.id }, war.ansel);
  assert.equal((await plan(at(1))).status, 204);
  const [game] = (await war.details()).next_games;
  assert.equal(game.mission_id, null);
  const choose = (mission_id, cookie = war.bram, id = game.id) => war.send("PUT", `next-games/${id}/mission`, { mission_id }, cookie);
  await assertError(await choose("nothing"), 400, "invalid");
  await assertError(await choose(lamp.id, war.cato), 404, "not_found");
  await assertError(await choose(lamp.id, war.bram, "nothing"), 409, "conflict");
  assert.equal((await choose(lamp.id)).status, 204);
  // It stays when the plan changes.
  assert.equal((await plan(at(2))).status, 204);
  assert.equal((await war.details()).next_games[0].mission_id, lamp.id);
  await assertError(await ask("DELETE", `missions/${lamp.id}`, war.ansel), 409, "conflict");
  assert.equal((await choose(null)).status, 204);
  assert.equal((await ask("DELETE", `missions/${lamp.id}`, war.ansel)).status, 204);
  // The log of the campaign has the choice, but cannot bring the mission back.
  await assertError(await war.undoLast(), 409, "conflict");
});

test("a game keeps its mission as it was that day", async () => {
  const war = await played("Remembered");
  const ruin = await given("POST", "terrain", war.ansel, { name: "Old kiln", content: RUIN });
  const lamp = await given("POST", "missions", war.ansel, {
    name: "Lamp", content: {
      layout: { width: 3000, depth: 2200, pieces: [{ terrain_id: ruin.id, x: 1500, y: 1100, turn: 45 }], zones: [], objectives: [] },
      terms: { scoring: "One point for each lamp." },
    },
  });
  const plan = async () => {
    const teams = { team_a_id: war.report.team_a_id, team_b_id: war.report.team_b_id };
    assert.equal((await war.send("PUT", "next-games", { place: at(1), ...teams }, war.ansel)).status, 204);
    const [game] = (await war.details()).next_games;
    assert.equal((await war.send("PUT", `next-games/${game.id}/mission`, { mission_id: lamp.id }, war.ansel)).status, 204);
    return { ...game, mission_id: lamp.id };
  };
  const game = await plan();
  const battle = await war.add();
  assert.equal(battle.mission_name, "Lamp");
  // The list has only its name.
  assert.deepEqual((await war.details()).battles, [battle]);
  const mission = (one = battle, cookie = war.bram) => get(`campaigns/${war.id}/battles/${one.id}/mission`, cookie);
  const kept = { mission: lamp, terrain: [ruin] };
  assert.deepEqual(await (await mission()).json(), kept);
  await assertError(await mission(battle, war.cato), 404, "not_found");

  // Removing the report brings back what it ended, and removing that report undoes this.
  assert.equal((await war.send("DELETE", `battles/${battle.id}`, undefined, war.bram)).status, 204);
  let details = await war.details();
  assert.deepEqual([details.battles, details.next_games], [[], [game]]);
  assert.equal((await war.undoLast()).status, 204);
  details = await war.details();
  assert.deepEqual([details.battles, details.next_games], [[battle], []]);

  // No later change reaches it: neither to the mission, nor to the terrain, nor removing both.
  assert.equal((await war.confirm(battle, war.bram)).status, 204);
  await given("PUT", `terrain/${ruin.id}`, war.ansel, saying(ruin, { size: { width: 900, depth: 900, height: 100 } }));
  await given("PUT", `missions/${lamp.id}`, war.ansel, { name: "Dark", content: {}, revision: lamp.revision });
  for (const thing of [`missions/${lamp.id}`, `terrain/${ruin.id}`]) assert.equal((await ask("DELETE", thing, war.ansel)).status, 204);
  assert.deepEqual(await (await mission()).json(), kept);

  // The mission is gone now, so the game that comes back has none.
  assert.equal((await war.unconfirm(battle, war.ansel)).status, 204);
  assert.equal((await war.send("DELETE", `battles/${battle.id}`, undefined, war.ansel)).status, 204);
  assert.deepEqual((await war.details()).next_games, [{ ...game, mission_id: null }]);
});

test("a game can be reported without a mission, or without the one that was planned", async () => {
  const war = await played("Without");
  const plain = await war.add();
  assert.equal(plain.mission_name, null);
  await assertError(await get(`campaigns/${war.id}/battles/${plain.id}/mission`, war.ansel), 404, "not_found");
  const lamp = await given("POST", "missions", war.ansel, { name: "Lamp", content: {} });
  const teams = { team_a_id: war.report.team_a_id, team_b_id: war.report.team_b_id };
  const planned = async () => {
    assert.equal((await war.send("PUT", "next-games", { place: at(1), ...teams }, war.ansel)).status, 204);
    const [game] = (await war.details()).next_games;
    assert.equal((await war.send("PUT", `next-games/${game.id}/mission`, { mission_id: lamp.id }, war.ansel)).status, 204);
  };
  await planned();
  assert.equal((await war.add({ ...war.report, has_mission: false })).mission_name, null);
  await planned();
  const battle = await war.add();
  const name = async () => (await war.details()).battles.find(({ id }) => id === battle.id).mission_name;
  const correct = (changes) => war.send("PUT", `battles/${battle.id}`, { ...war.report, ...changes }, war.ansel);
  assert.equal((await correct({ story: "They held." })).status, 204);
  assert.equal(await name(), "Lamp");
  assert.equal((await correct({ has_mission: false })).status, 204);
  assert.equal(await name(), null);
  // A plan that was made since stays, and removing a report does not bring back the older one.
  await planned();
  const { next_games } = await war.details();
  assert.equal((await war.send("DELETE", `battles/${battle.id}`, undefined, war.ansel)).status, 204);
  assert.deepEqual((await war.details()).next_games, next_games);
});
