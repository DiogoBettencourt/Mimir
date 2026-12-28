// Checks the debug sign-in, and that a build which could go online refuses to contain it.
// Runs before server.mjs, which checks that the normal server does not have it.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createTestHarness, experimental_readRawConfig } from "wrangler";

const root = fileURLToPath(new URL("../", import.meta.url));
let web;
let server;

before(async () => {
  web = await mkdtemp(join(tmpdir(), "mimir-web-"));
  await writeFile(join(web, "index.html"), "<!doctype html>");
  process.env.MIMIR_DEBUG_LOGIN = "1";
  process.env.WRANGLER_COMMAND = "dev";
  const { rawConfig } = experimental_readRawConfig({ config: join(root, "wrangler.toml") });
  const config = { ...rawConfig, assets: { ...rawConfig.assets, directory: web } };
  server = createTestHarness({ root, workers: [{ config }] });
  await server.listen();
  await server.getWorker().applyD1Migrations("DB");
});

after(async () => {
  await server?.close();
  await rm(web, { recursive: true, force: true });
});

/** Opens the page, and returns the code that the server prints. */
async function newCode() {
  server.clearLogs();
  const response = await server.fetch("/api/auth/debug");
  assert.equal(response.status, 200);
  const page = await response.text();
  assert.match(page, /Mimir debug sign-in/);
  for (let wait = 0; wait < 50; wait += 1) {
    const code = JSON.stringify(server.getLogs()).match(/Debug code: ([\w-]{12})/)?.[1];
    if (code) {
      assert.ok(!page.includes(code));
      return code;
    }
    await new Promise((next) => setTimeout(next, 50));
  }
  throw new Error("the server printed no code");
}

const signIn = (code, name) =>
  server.fetch("/api/auth/debug", {
    method: "POST",
    redirect: "manual",
    headers: { "sec-fetch-site": "same-origin" },
    body: new URLSearchParams({ code, name }),
  });

/** The ID of the account that a response signed in to. */
async function account(response, name) {
  assert.equal(response.headers.get("location"), "/");
  const cookie = response.headers.getSetCookie()[0].split(";")[0];
  const user = await (await server.fetch("/api/me", { headers: { cookie } })).json();
  assert.equal(user.name, name);
  return user.id;
}

function assertRefused(response) {
  assert.equal(response.status, 303);
  assert.equal(response.headers.get("location"), "/api/auth/debug");
  assert.deepEqual(response.headers.getSetCookie(), []);
}

test("a code from the terminal signs in once, as any player", async () => {
  const code = await newCode();
  const ansel = await account(await signIn(code, "Ansel"), "Ansel");
  assertRefused(await signIn(code, "Ansel"));
  assert.equal(await account(await signIn(await newCode(), "Ansel"), "Ansel"), ansel);
  assert.notEqual(await account(await signIn(await newCode(), "Bram"), "Bram"), ansel);
});

test("a wrong or old code does not work, and uses up the right one", async () => {
  const old = await newCode();
  const code = await newCode();
  assertRefused(await signIn(old, "Ansel"));
  assertRefused(await signIn(code, "Ansel"));
  assertRefused(await signIn("", "Ansel"));
});

test("the page only exists on the computer itself", async () => {
  const response = await server.fetch("http://mimir.example.com/api/auth/debug");
  assert.equal(response.status, 401);
});

test("the text that server.mjs looks for is in this server", async () => {
  const built = await readFile(join(root, "build/index_bg.wasm"));
  assert.ok(built.includes("Mimir debug sign-in"));
});

test("a server with the debug sign-in cannot be deployed", async () => {
  const wrangler = join(root, "node_modules/wrangler/bin/wrangler.js");
  const { WRANGLER_COMMAND, ...env } = process.env;
  const { status, stdout, stderr } = spawnSync(
    process.execPath,
    [wrangler, "deploy", "--dry-run", "--assets", web],
    { cwd: root, env, encoding: "utf8" },
  );
  assert.notEqual(status, 0);
  assert.match(stdout + stderr, /The debug sign-in only works with `wrangler dev`/);
});
test("fails on purpose", () => assert.fail());
