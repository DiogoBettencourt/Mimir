// Builds the server and checks it in Cloudflare's local runtime, with an empty database and a
// stand-in for the built web app.

import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createTestHarness, experimental_readRawConfig } from "wrangler";

const PAGE = "<!doctype html><title>Web app</title>";
const SCRIPT = "export {};";

let web;
let server;
let database;

before(async () => {
  web = await mkdtemp(join(tmpdir(), "mimir-web-"));
  await writeFile(join(web, "index.html"), PAGE);
  await writeFile(join(web, "app.js"), SCRIPT);

  // The real settings, except for the folder of the web app.
  const root = fileURLToPath(new URL("../", import.meta.url));
  const { rawConfig } = experimental_readRawConfig({ config: join(root, "wrangler.toml") });
  const config = { ...rawConfig, assets: { ...rawConfig.assets, directory: web } };
  server = createTestHarness({ root, workers: [{ config }] });
  await server.listen();
  database = (await server.getWorker().getEnv()).DB;
});

after(async () => {
  await server?.close();
  await rm(web, { recursive: true, force: true });
});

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
  await assertError(await server.fetch("/api/health", { method: "DELETE" }), 404, "not_found");
});

test("other addresses give the web files, or else the web app", async () => {
  assert.equal(await (await server.fetch("/app.js")).text(), SCRIPT);
  for (const address of ["/", "/planets/some-planet"]) {
    const response = await server.fetch(address);
    assert.equal(response.status, 200);
    assert.equal(await response.text(), PAGE);
  }
});
