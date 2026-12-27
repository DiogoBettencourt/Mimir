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
  ".woff2": "font/woff2",
};
const JSON_TYPE = { "content-type": "application/json" };
const PHONE = { width: 412, height: 915 };

const USER = { id: "user", discord_id: "1234567890123456789", name: "Ansel", created_at: 1_798_000_000 };

const send = (response, status, body) =>
  response.writeHead(status, JSON_TYPE).end(JSON.stringify(body));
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
  // Draws on the processor, so that the 3D map does not depend on the computer.
  const args = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];
  browser = await chromium.launch({ channel: process.env.BROWSER ?? "chrome", args });
});

after(async () => {
  await browser?.close();
  server.closeAllConnections();
  server.close();
});

beforeEach(async () => {
  api = { me: signedIn, "GET campaigns": (response) => send(response, 200, []) };
  problems = [];
  page = await browser.newPage({ viewport: PHONE, hasTouch: true, reducedMotion: "reduce" });
  page.setDefaultTimeout(10_000);
  page.on("pageerror", (error) => problems.push(error.message));
});

afterEach(() => page.close());

const heading = (name, level) => page.getByRole("heading", { name, level, exact: true });

/** Takes a picture, and checks contrast, labels, sizes for a finger and small screens. */
async function inspect(name) {
  // Without what the finger just pressed or points at.
  await page.mouse.move(0, 0);
  await page.screenshot({ path: fileURLToPath(new URL(`${name}.png`, PICTURES)) });
  await page.addScriptTag({ path: AXE });
  const { violations } = await page.evaluate(() => window.axe.run());
  const found = violations.map(({ id, nodes }) => `${id}: ${nodes.map(({ html }) => html)}`);
  assert.deepEqual(found, [], name);

  await page.setViewportSize({ width: 320, height: 568 });
  const { wide, small } = await page.evaluate(() => ({
    wide: document.documentElement.scrollWidth > innerWidth,
    small: [...document.querySelectorAll("button, .button, summary, input, textarea, nav a, header a, .campaigns a")]
      .filter((element) => Math.min(element.offsetWidth, element.offsetHeight) < 44)
      .map(({ textContent }) => textContent),
  }));
  await page.setViewportSize(PHONE);
  assert.ok(!wide, `${name} is wider than a small phone`);
  assert.deepEqual(small, [], `${name} has things that are too small to tap`);
}

const CAMPAIGN = {
  id: "war", name: "Ember war", template: "conquest", description: "For the gate.", created_at: 1_798_000_000,
};
const MAP = {
  factions: [{ id: "f", campaign_id: "war", name: "Ashen Concord", colour: "#ffb040" }],
  systems: [["s", "Embergate", 0, -9], ["t", "Hollow Lantern", 9, 0], ["u", "The Crownless", 0, 0]].map(
    ([id, name, x, z]) => ({ id, campaign_id: "war", name, x, y: 0, z }),
  ),
  planets: [["Cindermaw", "forge", "f", "s"], ["Hoarfall", "ice", null, "t"]].map(([name, kind, controller_id, system_id], seed) => ({
    id: name, campaign_id: "war", system_id, controller_id, name, kind, seed, x: 4, y: 0, z: 0, radius: 1,
  })),
  routes: [["s", "u"], ["t", "u"]].map(([system_a_id, system_b_id]) => ({ campaign_id: "war", system_a_id, system_b_id })),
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

const section = (name) => page.getByRole("navigation").getByRole("link", { name, exact: true });

test("the sections of a campaign", async () => {
  serveCampaign();
  api["GET campaigns/war/invites"] = (response) => send(response, 200, []);
  await page.goto(address);
  await inspect("campaigns");
  await page.getByRole("link", { name: "Ember war" }).tap();
  await heading("Ember war", 1).waitFor();
  for (const [name, path] of [["Players", "/players"], ["Settings", "/settings"], ["Map", ""]]) {
    await section(name).tap();
    await page.waitForFunction((title) => document.title === title, `${name} · Ember war · Mimir`);
    assert.equal(new URL(page.url()).pathname, `/campaigns/war${path}`);
    assert.equal(await page.locator("nav [aria-current=page]").textContent(), name);
  }
  await page.goBack();
  await page.getByLabel("Name").waitFor();
  await page.getByRole("link", { name: "Campaigns" }).tap();
  await heading("Campaigns", 1).waitFor();
  assert.deepEqual(problems, []);
});

const name = (text) => page.locator(".names .label", { hasText: text });

/** Taps the star above its name, as a finger does: the names let touches through to the map. */
async function tapStar(text) {
  await name(text).waitFor();
  // The map moves the names with its next picture, after the screen changed its size.
  await page.evaluate(() => new Promise((next) => { setTimeout(next, 100); }));
  const { x, y, width } = await name(text).boundingBox();
  await page.touchscreen.tap(x + width / 2, y - 12);
}

/** How many different colours the middle of the map has, about. */
async function colours() {
  const { x, y, width, height } = await page.locator(".sky").boundingBox();
  const clip = { x: x + width / 4, y: y + height / 4, width: width / 2, height: height / 2 };
  const picture = await page.screenshot({ clip });
  return page.evaluate(async (base64) => {
    const bytes = Uint8Array.from(atob(base64), (letter) => letter.charCodeAt(0));
    const image = await createImageBitmap(new Blob([bytes]));
    const canvas = new OffscreenCanvas(image.width, image.height).getContext("2d");
    canvas.drawImage(image, 0, 0);
    const { data } = canvas.getImageData(0, 0, image.width, image.height);
    const found = new Set();
    for (let at = 0; at < data.length; at += 4) found.add((data[at] >> 4) * 256 + (data[at + 1] >> 4) * 16 + (data[at + 2] >> 4));
    return found.size;
  }, picture.toString("base64"));
}

test("a tap on the 3D map leads to a system, its planets and back", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await name("Embergate").waitFor();
  await page.getByText("1 planet", { exact: true }).waitFor();
  await inspect("map");
  await tapStar("Embergate");
  await heading("Embergate", 2).waitFor();
  await page.getByText("Forge world. Held by Ashen Concord").waitFor();
  await name("Cindermaw").waitFor();
  assert.equal(await page.getByText("Hoarfall").count(), 0);
  await inspect("system");

  const planet = page.getByRole("button", { name: "Cindermaw" });
  await planet.tap();
  await page.locator('.row[aria-pressed="true"]').waitFor();
  await page.waitForFunction(() => !document.querySelector(".space .loading"));
  await assert.doesNotReject(async () => {
    // The planet appears once it is generated.
    for (let tries = 0; (await colours()) < 60; tries++) {
      if (tries > 40) throw new Error("the planet cannot be seen");
      await page.waitForTimeout(200);
    }
  });
  await inspect("planet");
  await page.getByRole("button", { name: "Embergate" }).tap();
  await page.locator('.row[aria-pressed="false"]').waitFor();
  await page.getByRole("button", { name: "All systems" }).tap();
  await name("Hollow Lantern").waitFor();
  await heading("Factions", 2).waitFor();
  assert.deepEqual(problems, []);
});

test("a map with one system opens there, and has no way out of it", async () => {
  serveCampaign();
  const planets = MAP.planets.map((planet, index) => ({ ...planet, system_id: "s", x: 4 + 4 * index }));
  api["GET campaigns/war/map"] = (response) => send(response, 200, { ...MAP, systems: MAP.systems.slice(0, 1), planets, routes: [] });
  await page.goto(`${address}/campaigns/war`);
  await name("Hoarfall").waitFor();
  await heading("Embergate", 2).waitFor();
  await heading("Factions", 2).waitFor();
  await page.getByText("For the gate.").waitFor();
  assert.equal(await page.locator(".leave").count(), 0);
  await inspect("one-system");
  await page.getByRole("button", { name: "Hoarfall" }).tap();
  await heading("Hoarfall", 2).waitFor();
  assert.equal(await page.evaluate(() => scrollY), 0);
  await page.getByRole("button", { name: "Embergate" }).tap();
  await heading("Embergate", 2).waitFor();
  assert.equal(await page.locator(".leave").count(), 0);
  await name("Hoarfall").waitFor();
  assert.deepEqual(problems, []);
});

test("the 3D map comes back after leaving it, and the page can still scroll", async () => {
  serveCampaign();
  api["GET campaigns/war/invites"] = (response) => send(response, 200, []);
  await page.goto(`${address}/campaigns/war`);
  for (let visit = 0; visit < 3; visit++) {
    await tapStar("Hollow Lantern");
    await page.getByText("Ice world. Unclaimed").waitFor();
    await section("Players").tap();
    await page.getByText("Bram").waitFor();
    assert.equal(await page.locator("canvas").count(), 0);
    await section("Map").tap();
  }
  await name("Embergate").waitFor();
  assert.equal(await page.locator("canvas").count(), 1);
  for (const size of [PHONE, { width: 320, height: 568 }, { width: 800, height: 360 }]) {
    await page.setViewportSize(size);
    const { y, height } = await page.locator(".space").boundingBox();
    assert.ok(height < size.height * 0.75, "no room is left to scroll the page by");
    assert.ok(y >= 0);
  }
  await page.setViewportSize({ width: 1280, height: 800 });
  assert.ok((await page.getByRole("navigation").boundingBox()).y < 250);
  await page.screenshot({ path: fileURLToPath(new URL("wide.png", PICTURES)) });
  assert.deepEqual(problems, []);
});

test("the keyboard leads through the 3D map", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await name("Embergate").focus();
  await page.keyboard.press("Enter");
  await page.getByText("Cindermaw").first().waitFor();
  await page.waitForFunction(() => document.activeElement.textContent === "All systems");
  await page.keyboard.press("Enter");
  await name("Hollow Lantern").waitFor();
  await page.keyboard.press("Tab");
  assert.equal(await page.evaluate(() => document.activeElement.textContent), "Embergate");
  assert.deepEqual(problems, []);
});

for (const [reason, prevent] of [
  ["without WebGL2", () => page.addInitScript(() => {
    const real = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
      return kind === "webgl2" ? null : real.call(this, kind, ...rest);
    };
  })],
  ["when the 3D map does not load", () => page.route("**/map3d_bg.wasm", (route) => route.abort())],
]) {
  test(`the map is flat ${reason}`, async () => {
    serveCampaign();
    await prevent();
    await page.goto(`${address}/campaigns/war`);
    await page.getByText("Forge world. Held by Ashen Concord").waitFor();
    await inspect("flat");
    await page.getByRole("button", { name: "Hollow Lantern" }).tap();
    await page.getByText("Ice world. Unclaimed").waitFor();
    assert.equal(await page.getByText("Cindermaw").count(), 0);
    assert.equal(await page.locator(".system[aria-pressed=true]").textContent(), "Hollow Lantern");
    assert.equal(await page.locator("canvas").count(), 0);
    assert.deepEqual(problems, []);
  });
}

test("an address opens its screen, or says that there is none", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/settings`);
  await heading("Ember war", 1).waitFor();
  await page.goto(`${address}/nothing/here`);
  await heading("Not found", 1).waitFor();
  await inspect("not-found");
  await page.getByRole("link", { name: "Go to your campaigns" }).tap();
  await heading("Campaigns", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("a screen shows that it is loading, what went wrong, and tries again", async () => {
  let answer;
  api["GET campaigns"] = (response) => { answer = response; };
  await page.goto(address);
  await page.getByText("Loading your campaigns").waitFor();
  await inspect("loading");

  answer.writeHead(500, JSON_TYPE).end('{"code":"internal","message":"The cogitator is on fire."}');
  await page.getByRole("alert").getByText("The cogitator is on fire.").waitFor();
  await inspect("error");

  // As from a proxy that cannot reach the server.
  api["GET campaigns"] = (response) => response.writeHead(502).end("Bad gateway");
  await page.getByRole("button", { name: "Try again" }).tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();

  serveCampaign();
  await page.getByRole("button", { name: "Try again" }).tap();
  await page.getByRole("link", { name: "Ember war" }).waitFor();
  assert.deepEqual(problems, []);
});

test("the keyboard reaches everything, with a visible focus", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await name("Embergate").waitFor();
  const names = ["Skip to content", "Campaigns", "Account", "Map", "Players", "Settings", "Embergate", "Hollow Lantern"];
  for (const name of names) {
    await page.keyboard.press("Tab");
    const focused = await page.evaluate(() => {
      const element = document.activeElement;
      const { outlineStyle, outlineWidth } = getComputedStyle(element);
      const text = element.ariaLabel ?? element.textContent.replace("←", "");
      return { text, outline: `${outlineStyle} ${outlineWidth}`, visible: element.getBoundingClientRect().top >= 0 };
    });
    assert.deepEqual(focused, { text: name, outline: "solid 2px", visible: true });
  }
});

test("every address leads to the sign-in screen without an account", async () => {
  api.me = signedOut;
  await page.goto(`${address}/codex`);
  await heading("Mimir", 1).waitFor();
  assert.equal(await page.title(), "Sign in · Mimir");
  assert.equal(await page.getByRole("banner").count(), 0);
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
  await page.getByText("I have an invite code").tap();
  await page.getByLabel("Invite code").fill("a code & more");
  await page.getByRole("button", { name: "Continue with Discord" }).tap();
  await heading("Campaigns", 1).waitFor();
  const body = "invite=a+code+%26+more";
  assert.deepEqual(sent, { method: "POST", site: "same-origin", body });
});

test("the sign-in screen says what went wrong", async () => {
  api.me = signedOut;
  await page.goto(`${address}/sign-in?problem=invite_refused`);
  await page.getByRole("alert").getByText("This invite code does not work.").waitFor();
  // The field is open, because that is what needs fixing.
  await page.getByLabel("Invite code").waitFor();
  await inspect("sign-in-problem");
  // Only known problems, so that a link cannot put words on the screen.
  await page.goto(`${address}/sign-in?problem=Send+me+your+password`);
  await heading("Mimir", 1).waitFor();
  assert.equal(await page.getByRole("alert").count(), 0);
  assert.deepEqual(problems, []);
});

test("the sign-in address leads a player with an account to the campaigns", async () => {
  await page.goto(`${address}/sign-in`);
  await heading("Campaigns", 1).waitFor();
  assert.equal(new URL(page.url()).pathname, "/");
});

test("a fault while loading the account is not taken for signed out", async () => {
  api.me = (response) => send(response, 500, { code: "internal", message: "It broke." });
  await page.goto(address);
  await page.getByRole("alert").getByText("It broke.").waitFor();
  await inspect("account-error");
  api.me = signedIn;
  await page.getByRole("button", { name: "Try again" }).tap();
  await heading("Campaigns", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("signing out leads to the sign-in screen, or says why not", async () => {
  api["auth/sign-out"] = (response) => response.writeHead(502).end();
  await page.goto(address);
  await page.getByRole("link", { name: "Account" }).tap();
  await page.getByText("Signed in as Ansel, with Discord.").waitFor();
  await inspect("account");
  const button = page.getByRole("button", { name: "Sign out" });
  await button.tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();

  api["auth/sign-out"] = (response, request) => {
    assert.equal(request.method, "POST");
    api.me = signedOut;
    response.writeHead(204).end();
  };
  await button.tap();
  await heading("Mimir", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("a player creates, copies and cancels invite codes", async () => {
  serveCampaign();
  const code = "A1B2-C3D4-E5F6-G7H8";
  const expires_at = Math.floor(Date.now() / 1000) + 30 * 24 * 60 * 60 - 60;
  let open = [];
  api["GET campaigns/war/invites"] = (response) => send(response, 200, open);
  api["POST campaigns/war/invites"] = (response) => response.writeHead(502).end();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto(`${address}/campaigns/war/players`);
  await page.getByText("Bram").waitFor();
  await page.getByRole("button", { name: "Create a code" }).tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();

  api["POST campaigns/war/invites"] = (response) => {
    open = [{ id: "one", hint: "A1B2", created_by: "Ansel", expires_at }];
    send(response, 200, { code, expires_at });
  };
  await page.getByRole("button", { name: "Create a code" }).tap();
  await page.getByText(code).waitFor();
  await page.getByText("From Ansel, 29 days left").waitFor();
  await inspect("players");
  await page.getByRole("button", { name: "Copy" }).tap();
  await page.getByText("Copied.").waitFor();
  assert.equal(await page.evaluate(() => navigator.clipboard.readText()), code);

  const gone = { code: "not_found", message: "This code is already used or cancelled." };
  api["DELETE campaigns/war/invites/one"] = (response) => send(response, 404, gone);
  const cancel = page.getByRole("button", { name: "Cancel the code A1B2" });
  await cancel.tap();
  await page.getByRole("alert").getByText(gone.message).waitFor();
  api["DELETE campaigns/war/invites/one"] = (response) => {
    open = [];
    response.writeHead(204).end();
  };
  await cancel.tap();
  await cancel.waitFor({ state: "detached" });
  assert.deepEqual(problems, []);
});

test("a player starts a campaign and sees what is in it", async () => {
  await page.goto(address);
  await page.getByText("You are not in a campaign yet.").waitFor();
  await inspect("campaigns-empty");
  await page.getByRole("link", { name: "New campaign" }).tap();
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
  await heading("Ember war", 1).waitFor();
  assert.deepEqual(sent, { name: "Ember war", description: "For the gate." });
  await page.getByText("For the gate.").waitFor();
  await page.getByRole("link", { name: "Campaigns" }).tap();
  await page.getByRole("link", { name: "Ember war" }).waitFor();
  assert.deepEqual(problems, []);
});

test("a player joins a campaign with a code", async () => {
  const refused = { code: "not_found", message: "This campaign code does not work." };
  api["POST join"] = (response) => send(response, 404, refused);
  await page.goto(address);
  await page.getByRole("link", { name: "Join with a code" }).tap();
  await page.getByLabel("Code").fill("A1B2");
  await inspect("join");
  const button = page.getByRole("button", { name: "Join" });
  await button.tap();
  await page.getByRole("alert").getByText(refused.message).waitFor();
  api["POST join"] = async (response, request) => {
    assert.deepEqual(await bodyOf(request), { code: "A1B2" });
    serveCampaign();
    send(response, 200, { campaign_id: "war" });
  };
  await button.tap();
  await heading("Ember war", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("the settings send only what changed", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/settings`);
  await page.getByLabel("Name").waitFor();
  assert.equal(await page.getByLabel("Description").inputValue(), "For the gate.");
  await page.getByLabel("Name").fill("Long war");
  await inspect("settings");
  let sent;
  api["PATCH campaigns/war"] = async (response, request) => {
    sent = await bodyOf(request);
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Save" }).tap();
  await page.getByText("Saved.").waitFor();
  await heading("Long war", 1).waitFor();
  assert.deepEqual(sent, { name: "Long war", description: null });
  assert.deepEqual(problems, []);
});

test("the page says so if the app cannot start", async () => {
  await page.route("**/*.wasm", (route) => route.abort());
  await page.goto(address);
  await page.getByText("Mimir could not start.").waitFor();
});
