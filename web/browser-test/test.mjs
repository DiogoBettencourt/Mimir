// Opens the built app on a phone-sized screen, with a stand-in for the API.
// Uses Chrome, or the browser in BROWSER, such as msedge.

import assert from "node:assert/strict";
import { mkdir, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname } from "node:path";
import { after, afterEach, before, beforeEach, test } from "node:test";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const APP = new URL("../dist/", import.meta.url);
const PICTURES = new URL("./pictures/", import.meta.url);
const AXE = createRequire(import.meta.url).resolve("axe-core/axe.min.js");
const TYPES = {
  ".css": "text/css",
  ".html": "text/html",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
};
const JSON_TYPE = { "content-type": "application/json" };
const PHONE = { width: 412, height: 915 };
const SCREENS = { Terminal: "/", Map: "/map", Codex: "/codex" };

const USER = { id: "user", discord_id: "1234567890123456789", name: "Ansel", created_at: 1_798_000_000 };

const send = (response, status, body) =>
  response.writeHead(status, JSON_TYPE).end(JSON.stringify(body));
const connected = (response) => send(response, 200, { ok: true });
const signedIn = (response) => send(response, 200, USER);
const signedOut = (response) =>
  send(response, 401, { code: "signed_out", message: "Sign in to continue." });

let server;
let address;
let browser;
let page;
let problems;
/** Answers requests to the API, by address. */
let api;

before(async () => {
  await mkdir(PICTURES, { recursive: true });
  const index = await readFile(new URL("index.html", APP));
  server = createServer(async (request, response) => {
    const { pathname } = new URL(request.url, "http://localhost");
    if (pathname.startsWith("/api/")) return (api[`${request.method} ${pathname.slice(5)}`] ?? api[pathname.slice(5)])(response, request);
    try {
      const file = await readFile(new URL(`.${pathname}`, APP));
      return response.writeHead(200, { "content-type": TYPES[extname(pathname)] }).end(file);
    } catch {
      // As the server does for addresses without a file.
      return response.writeHead(200, { "content-type": "text/html" }).end(index);
    }
  });
  await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
  address = `http://127.0.0.1:${server.address().port}`;
  browser = await chromium.launch({ channel: process.env.BROWSER ?? "chrome" });
});

after(async () => {
  await browser?.close();
  server.closeAllConnections();
  server.close();
});

beforeEach(async () => {
  api = { health: connected, me: signedIn, "GET campaigns": (response) => send(response, 200, []) };
  problems = [];
  page = await browser.newPage({ viewport: PHONE, hasTouch: true, reducedMotion: "reduce" });
  page.setDefaultTimeout(10_000);
  page.on("pageerror", (error) => problems.push(error.message));
});

afterEach(() => page.close());

const heading = (name, level) => page.getByRole("heading", { name, level, exact: true });

/** Takes a picture, and checks contrast, labels, sizes for a finger and small screens. */
async function inspect(name) {
  await page.screenshot({ path: fileURLToPath(new URL(`${name}.png`, PICTURES)) });
  await page.addScriptTag({ path: AXE });
  const { violations } = await page.evaluate(() => window.axe.run());
  const found = violations.map(({ id, nodes }) => `${id}: ${nodes.map(({ html }) => html)}`);
  assert.deepEqual(found, [], name);

  await page.setViewportSize({ width: 320, height: 568 });
  const { wide, small } = await page.evaluate(() => ({
    wide: document.documentElement.scrollWidth > innerWidth,
    small: [...document.querySelectorAll("button, .button, .row-link, input, textarea, nav a")]
      .filter((element) => Math.min(element.offsetWidth, element.offsetHeight) < 44)
      .map(({ textContent }) => textContent),
  }));
  await page.setViewportSize(PHONE);
  assert.ok(!wide, `${name} is wider than a small phone`);
  assert.deepEqual(small, [], `${name} has things that are too small to tap`);
}

test("the navigation opens every screen", async () => {
  await page.goto(address);
  for (const [name, path] of Object.entries(SCREENS)) {
    const link = page.getByRole("navigation").getByRole("link", { name, exact: true });
    await link.tap();
    await heading(name, 1).waitFor();
    assert.equal(new URL(page.url()).pathname, path);
    assert.equal(await page.title(), `${name} · Mimir`);
    assert.equal(await page.locator("nav [aria-current=page]").textContent(), name);
    await inspect(name.toLowerCase());
  }
  await page.goBack();
  await heading("Map", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("an address opens its screen, or says that there is none", async () => {
  await page.goto(`${address}/codex`);
  await heading("Codex", 1).waitFor();
  await page.goto(`${address}/nothing/here`);
  await heading("Not found", 1).waitFor();
  await inspect("not-found");
  await page.getByRole("link", { name: "Go to the terminal" }).tap();
  await heading("Terminal", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("a screen shows that it is loading, what went wrong, and tries again", async () => {
  let answer;
  api.health = (response) => { answer = response; };
  await page.goto(address);
  await page.getByText("Loading the server's state").waitFor();
  await inspect("loading");

  answer.writeHead(500, JSON_TYPE).end('{"code":"internal","message":"The cogitator is on fire."}');
  await page.getByRole("alert").getByText("The cogitator is on fire.").waitFor();
  await inspect("error");

  // As from a proxy that cannot reach the server.
  api.health = (response) => response.writeHead(502).end("Bad gateway");
  await page.getByRole("button", { name: "Try again" }).tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();

  api.health = connected;
  await page.getByRole("button", { name: "Try again" }).tap();
  await page.getByText("Connected.").waitFor();
  assert.deepEqual(problems, []);
});

test("the keyboard reaches everything, with a visible focus", async () => {
  await page.goto(address);
  await page.getByText("Connected.").waitFor();
  for (const name of ["Skip to content", ...Object.keys(SCREENS)]) {
    await page.keyboard.press("Tab");
    const focused = await page.evaluate(() => {
      const { outlineStyle, outlineWidth } = getComputedStyle(document.activeElement);
      const { top } = document.activeElement.getBoundingClientRect();
      const text = document.activeElement.textContent;
      return { text, outline: `${outlineStyle} ${outlineWidth}`, visible: top >= 0 };
    });
    assert.deepEqual(focused, { text: name, outline: "solid 2px", visible: true });
  }
});

test("a wide screen has the navigation at the top", async () => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto(address);
  await page.getByText("Connected.").waitFor();
  const { y } = await page.getByRole("navigation").boundingBox();
  assert.ok(y < 100);
  await page.screenshot({ path: fileURLToPath(new URL("wide.png", PICTURES)) });
});

test("every address leads to the sign-in screen without an account", async () => {
  api.me = signedOut;
  await page.goto(`${address}/codex`);
  await heading("Sign in", 1).waitFor();
  assert.equal(await page.title(), "Sign in · Mimir");
  assert.equal(await page.getByRole("navigation").count(), 0);
  assert.equal(await page.getByRole("alert").count(), 0);
  await inspect("sign-in");
  assert.deepEqual(problems, []);
});

test("signing in sends the invite code and leaves the app", async () => {
  api.me = signedOut;
  let sent;
  api["auth/discord"] = async (response, request) => {
    sent = { method: request.method, site: request.headers["sec-fetch-site"], body: "" };
    for await (const part of request) sent.body += part;
    api.me = signedIn;
    response.writeHead(303, { location: "/" }).end();
  };
  await page.goto(address);
  await page.getByLabel("Invite code").fill("a code & more");
  await page.getByRole("button", { name: "Sign in with Discord" }).tap();
  await page.getByText("Signed in as Ansel.").waitFor();
  const body = "invite=a+code+%26+more";
  assert.deepEqual(sent, { method: "POST", site: "same-origin", body });
});

test("the sign-in screen says what went wrong", async () => {
  api.me = signedOut;
  await page.goto(`${address}/sign-in?problem=invite_refused`);
  await page.getByRole("alert").getByText("This invite code does not work.").waitFor();
  await inspect("sign-in-problem");
  // Only known problems, so that a link cannot put words on the screen.
  await page.goto(`${address}/sign-in?problem=Send+me+your+password`);
  await heading("Sign in", 1).waitFor();
  assert.equal(await page.getByRole("alert").count(), 0);
  assert.deepEqual(problems, []);
});

test("the sign-in address leads a player with an account to the terminal", async () => {
  await page.goto(`${address}/sign-in`);
  await heading("Terminal", 1).waitFor();
  assert.equal(new URL(page.url()).pathname, "/");
});

test("a fault while loading the account is not taken for signed out", async () => {
  api.me = (response) => send(response, 500, { code: "internal", message: "It broke." });
  await page.goto(address);
  await page.getByRole("alert").getByText("It broke.").waitFor();
  await inspect("account-error");
  api.me = signedIn;
  await page.getByRole("button", { name: "Try again" }).tap();
  await heading("Terminal", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("signing out leads to the sign-in screen, or says why not", async () => {
  api["auth/sign-out"] = (response) => response.writeHead(502).end();
  await page.goto(address);
  const button = page.getByRole("button", { name: "Sign out" });
  await button.tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();

  api["auth/sign-out"] = (response, request) => {
    assert.equal(request.method, "POST");
    api.me = signedOut;
    response.writeHead(204).end();
  };
  await button.tap();
  await heading("Sign in", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("a player creates, copies and cancels invite codes", async () => {
  const code = "A1B2-C3D4-E5F6-G7H8";
  const expires_at = Math.floor(Date.now() / 1000) + 30 * 24 * 60 * 60 - 60;
  let open = [];
  api["GET invites"] = (response) => send(response, 200, open);
  api["POST invites"] = (response) => {
    open = [{ id: "one", hint: "A1B2", created_by: "Ansel", expires_at }];
    send(response, 200, { code, expires_at });
  };
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto(address);
  await page.getByRole("link", { name: "Invite a player" }).tap();
  await heading("Invites", 1).waitFor();
  await page.getByText("There are none.").waitFor();

  await page.getByRole("button", { name: "Create a code" }).tap();
  await page.getByText(code).waitFor();
  await page.getByText("By Ansel, 29 days left").waitFor();
  await inspect("invites");
  await page.getByRole("button", { name: "Copy the code" }).tap();
  await page.getByText("Copied.").waitFor();
  assert.equal(await page.evaluate(() => navigator.clipboard.readText()), code);

  const gone = { code: "not_found", message: "This code is already used or cancelled." };
  api["DELETE invites/one"] = (response) => send(response, 404, gone);
  const cancel = page.getByRole("button", { name: "Cancel the code A1B2" });
  await cancel.tap();
  await page.getByRole("alert").getByText(gone.message).waitFor();
  api["DELETE invites/one"] = (response) => {
    open = [];
    response.writeHead(204).end();
  };
  await cancel.tap();
  await page.getByText("There are none.").waitFor();

  api["POST invites"] = (response) => response.writeHead(502).end();
  await page.getByRole("button", { name: "Create a code" }).tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();
  assert.deepEqual(problems, []);
});

const CAMPAIGN = {
  id: "war", name: "Ember war", template: "conquest", description: "For the gate.", created_at: 1_798_000_000,
};
const MAP = {
  factions: [{ id: "f", campaign_id: "war", name: "Ashen Concord", colour: "#ffb040" }],
  systems: [{ id: "s", campaign_id: "war", name: "Embergate", x: 0, y: 0, z: 0 }],
  planets: [["Cindermaw", "forge", "f"], ["Hoarfall", "ice", null]].map(([name, kind, controller_id], seed) => ({
    id: name, campaign_id: "war", system_id: "s", controller_id, name, kind, seed, x: 4, y: 0, z: 0, radius: 1,
  })),
  routes: [],
};

/** Puts a campaign into the stand-in. */
function serveCampaign(campaign = CAMPAIGN) {
  const players = [{ id: "user", name: "Ansel" }, { id: "other", name: "Bram" }];
  api["GET campaigns"] = (response) => send(response, 200, [campaign]);
  api["GET campaigns/war"] = (response) => send(response, 200, { campaign, players });
  api["GET campaigns/war/map"] = (response) => send(response, 200, MAP);
}

async function bodyOf(request) {
  let body = "";
  for await (const part of request) body += part;
  return JSON.parse(body);
}

test("a player starts a campaign and sees what is in it", async () => {
  await page.goto(address);
  await page.getByText("You are not in a campaign yet.").waitFor();
  await inspect("terminal-empty");
  await page.getByRole("link", { name: "Start a campaign" }).tap();
  await heading("New campaign", 1).waitFor();
  await inspect("new-campaign");
  await page.getByLabel("Name").fill("Ember war");
  await page.getByLabel("Description").fill("For the gate.");
  api["POST campaigns"] = (response) => send(response, 400, { code: "invalid", message: "Not that name." });
  const button = page.getByRole("button", { name: "Start the campaign" });
  await button.tap();
  await page.getByRole("alert").getByText("Not that name.").waitFor();

  let sent;
  api["POST campaigns"] = async (response, request) => {
    sent = await bodyOf(request);
    serveCampaign();
    send(response, 200, CAMPAIGN);
  };
  await button.tap();
  await heading("Ember war", 2).waitFor();
  assert.deepEqual(sent, { name: "Ember war", description: "For the gate." });
  await page.getByText("Cindermaw, forge world, held by Ashen Concord").waitFor();
  await page.getByText("Hoarfall, ice world, unclaimed").waitFor();
  await page.getByText("Bram").waitFor();
  await inspect("campaign");
  await page.getByRole("link", { name: "Terminal" }).tap();
  await page.getByRole("link", { name: "Ember war" }).waitFor();
  await inspect("terminal-campaigns");
  assert.deepEqual(problems, []);
});

test("a player joins a campaign with a code", async () => {
  const refused = { code: "not_found", message: "This campaign code does not work." };
  api["POST join"] = (response) => send(response, 404, refused);
  await page.goto(address);
  await page.getByLabel("Campaign code").fill("A1B2");
  const button = page.getByRole("button", { name: "Join" });
  await button.tap();
  await page.getByRole("alert").getByText(refused.message).waitFor();
  api["POST join"] = async (response, request) => {
    assert.deepEqual(await bodyOf(request), { code: "A1B2" });
    serveCampaign();
    send(response, 200, { campaign_id: "war" });
  };
  await button.tap();
  await heading("Ember war", 2).waitFor();
  assert.deepEqual(problems, []);
});

test("the settings send only what changed", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Settings" }).tap();
  await heading("Settings", 1).waitFor();
  assert.equal(await page.getByLabel("Description").inputValue(), "For the gate.");
  await page.getByLabel("Name").fill("Long war");
  await inspect("settings");
  let sent;
  api["PATCH campaigns/war"] = async (response, request) => {
    sent = await bodyOf(request);
    serveCampaign({ ...CAMPAIGN, name: "Long war" });
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Save" }).tap();
  await heading("Long war", 2).waitFor();
  assert.deepEqual(sent, { name: "Long war", description: null });
  assert.deepEqual(problems, []);
});

test("a campaign has invite codes of its own", async () => {
  serveCampaign();
  const code = "A1B2-C3D4-E5F6-G7H8";
  api["GET campaigns/war/invites"] = (response) => send(response, 200, []);
  api["POST campaigns/war/invites"] = (response) => send(response, 200, { code, expires_at: 1_900_000_000 });
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Invite to this campaign" }).tap();
  await page.getByText("lets one person join this campaign").waitFor();
  await page.getByRole("button", { name: "Create a code" }).tap();
  await page.getByText(code).waitFor();
  await inspect("campaign-invites");
  assert.deepEqual(problems, []);
});

test("the page says so if the app cannot start", async () => {
  await page.route("**/*.wasm", (route) => route.abort());
  await page.goto(address);
  await page.getByText("Mimir could not start.").waitFor();
});
