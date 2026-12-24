// Builds the server and checks it in Cloudflare's local runtime, with an empty database and a
// stand-ins for the built web app and for Discord.

import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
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

/** Has a player create an invite code. */
async function invite(cookie) {
  const response = await post("/api/invites", { headers: { cookie } });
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
    .prepare("INSERT INTO memberships (campaign_id, user_id, joined_at) VALUES (?, ?, ?)")
    .bind("no-campaign", "no-user", 0);
  await assert.rejects(insert.run(), /FOREIGN KEY/);
});

test("unknown API addresses and methods are errors, not the web app", async () => {
  await assertError(await server.fetch("/api/"), 404, "not_found");
  await assertError(await server.fetch("/api/nothing/here"), 404, "not_found");
  await assertError(await post("/api/health"), 404, "not_found");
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
