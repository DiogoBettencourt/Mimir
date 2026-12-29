// Opens the built app on a phone-sized screen and a wide one, with a stand-in for the API.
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
  ".webp": "image/webp",
  ".woff2": "font/woff2",
};
const JSON_TYPE = { "content-type": "application/json" };
const PHONE = { width: 412, height: 915 };
const WIDE = { width: 1440, height: 900 };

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

/**
 * Lets the 3D map do everything but fill in its pixels, unless a test asks for them with `drawMap`.
 * Without a graphics chip, they take most of the time of a test that shows the map. The browser
 * test of map3d checks what every planet looks like.
 */
function leaveMapDark() {
  const map = WebGL2RenderingContext.prototype;
  for (const name of ["drawArrays", "drawElements", "generateMipmap"]) {
    const real = map[name];
    map[name] = function (...how) {
      if (window.mapIsDrawn) real.apply(this, how);
    };
  }
}

/** For tests of the map itself: draws it for real, from the next page that opens. */
const drawMap = () => page.addInitScript(() => { window.mapIsDrawn = true; });

beforeEach(async () => {
  api = { me: signedIn, "GET campaigns": (response) => send(response, 200, []) };
  problems = [];
  page = await browser.newPage({ viewport: PHONE, hasTouch: true, reducedMotion: "reduce" });
  // CI computers draw the 3D map without a graphics chip, and the page waits while they do.
  page.setDefaultTimeout(40_000);
  page.on("pageerror", (error) => problems.push(error.message));
  await page.addInitScript(leaveMapDark);
});

afterEach(() => page.close());

const heading = (name, level) => page.getByRole("heading", { name, level, exact: true });

/** Takes pictures, and checks contrast, labels, sizes for a finger and small screens. */
async function inspect(name) {
  // Without what the finger just pressed or points at.
  await page.mouse.move(0, 0);
  await page.addScriptTag({ path: AXE });
  for (const [size, screen] of [["phone", PHONE], ["wide", WIDE]]) {
    await page.setViewportSize(screen);
    await page.screenshot({ path: fileURLToPath(new URL(`${name}-${size}.png`, PICTURES)) });
    const { violations } = await page.evaluate(() => window.axe.run());
    const found = violations.map(({ id, nodes }) => `${id}: ${nodes.map(({ html }) => html)}`);
    assert.deepEqual(found, [], `${name}, ${size}`);
  }

  await page.setViewportSize({ width: 320, height: 568 });
  // The words next to a small box or button can be tapped too.
  const { wide, small } = await page.evaluate(() => ({
    wide: document.documentElement.scrollWidth > innerWidth,
    small: [...document.querySelectorAll("button, .button, summary, .choice, input, textarea, select, header a, .row, .all, .spot, .time a")]
      .filter((element) => !element.matches(".choice input") && element.checkVisibility() && Math.min(element.offsetWidth, element.offsetHeight) < 44)
      .map(({ textContent }) => textContent),
  }));
  await page.setViewportSize(PHONE);
  assert.ok(!wide, `${name} is wider than a small phone`);
  assert.deepEqual(small, [], `${name} has things that are too small to tap`);
}

const CAMPAIGN = {
  id: "war", name: "Ember war", template: "conquest", description: "For the gate.", created_at: 1_798_000_000,
};
// The map that new campaigns start with.
const MAP = JSON.parse(await readFile(new URL("../../map3d/sample.json", import.meta.url)));

const planetId = (name) => MAP.planets.find((planet) => planet.name === name).id;
const factionId = (name) => MAP.factions.find((faction) => faction.name === name).id;

const TEAM = {
  id: "lamps", campaign_id: "war", faction_id: factionId("Lantern Host"), owner_id: "user", name: "The Lamplighters",
  kind: "Lamp keepers", ktdash: "https://ktdash.app/rosters/abc", story: "They keep the lamps.", created_at: 1_798_000_000,
};
const RIVALS = {
  ...TEAM, id: "rust", faction_id: factionId("Rust Synod"), owner_id: "other", name: "Ninth Cog", kind: "", ktdash: null, story: "",
};
const VESNA = {
  id: "vesna", campaign_id: "war", team_id: "lamps", name: "Vesna", nickname: "", role: "Sniper", story: "", created_at: 1_798_000_000,
};
const serveTeams = (teams, operatives = []) => serveCampaign(CAMPAIGN, null, [], MAP, teams, operatives);

/** Puts a campaign into the stand-in, with two kill teams unless told otherwise. */
function serveCampaign(campaign = CAMPAIGN, next_game = null, battles = [], map = MAP, teams = [TEAM, RIVALS], operatives = []) {
  const players = [{ id: "user", name: "Ansel" }, { id: "other", name: "Bram" }];
  api["GET campaigns"] = (response) => send(response, 200, [campaign]);
  api["GET campaigns/war"] = (response) => send(response, 200, { campaign, players, teams, operatives, next_game, battles });
  api["GET campaigns/war/map"] = (response) => send(response, 200, map);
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
  await inspect("overview");
  for (const [name, path] of [["Map", "/map"], ["Games", "/games"], ["Planets", "/planets"], ["Teams", "/teams"], ["Settings", "/settings"], ["Overview", ""]]) {
    await section(name).tap();
    await page.waitForFunction((title) => document.title === title, `${name} · Ember war · Mimir`);
    assert.equal(new URL(page.url()).pathname, `/campaigns/war${path}`);
    assert.equal(await page.locator("nav [aria-current=page]").textContent(), name);
  }
  // On a phone, the players are one step further.
  assert.ok(await section("Players").isHidden());
  await section("Teams").tap();
  await page.getByRole("link", { name: "Players and invitations" }).tap();
  await heading("Players", 1).waitFor();
  await page.setViewportSize(WIDE);
  assert.ok(await section("Players").isVisible());
  await page.setViewportSize(PHONE);
  await section("Settings").tap();
  await page.getByLabel("Name").waitFor();
  await page.getByRole("link", { name: "All campaigns" }).tap();
  await heading("Campaigns", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("planets and factions lead to each other", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await page.getByText("4 planets: Anvil Mourn, Nine Spires, Kingswaste, Glasswater").waitFor();
  await section("Planets").tap();
  const read = page.locator("main");
  await read.getByRole("link", { name: "Cindermaw" }).waitFor();
  assert.equal(await read.getByRole("link").count(), 12);
  await inspect("planets");
  await read.getByRole("link", { name: "Cindermaw" }).tap();
  await heading("Cindermaw", 1).waitFor();
  await page.getByText("Forge world, held by Ashen Concord").waitFor();
  await inspect("planet");
  await read.getByRole("link", { name: "Last Rime" }).tap();
  await heading("Last Rime", 1).waitFor();
  await read.getByRole("link", { name: "Ashen Concord", exact: true }).tap();
  await heading("Ashen Concord", 1).waitFor();
  await heading("Holds 2 planets", 2).waitFor();
  await inspect("faction");
  await page.goto(`${address}/campaigns/war/planets/gone`);
  await page.getByText("This campaign has no such planet.").waitFor();
  assert.deepEqual(problems, []);
});

const label = (text) => page.locator(".names .label", { hasText: text });

/** Waits for the 3D map. Generous, because CI computers draw without a graphics chip. */
async function mapReady() {
  await page.locator(".sky.ready").waitFor({ timeout: 60_000 });
  // The names have room once the map has their size.
  await label("Hoarfall").waitFor();
}

/** Taps the planet above its name, as a finger does: the names let touches through to the map. */
async function tapPlanet(text) {
  // The map moves the names with its next picture, after the screen changed its size.
  await page.evaluate(async () => {
    for (let frames = 0; frames < 3; frames++) await new Promise((next) => { requestAnimationFrame(next); });
  });
  const { x, y, width } = await label(text).boundingBox();
  await page.touchscreen.tap(x + width / 2, y - 14);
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

/** Counts what the 3D map draws, from the next page that opens. */
const countDrawing = () => page.addInitScript(() => {
  window.drawn = 0;
  const { drawArrays } = WebGL2RenderingContext.prototype;
  WebGL2RenderingContext.prototype.drawArrays = function (...how) {
    window.drawn += 1;
    return drawArrays.apply(this, how);
  };
});

/** Waits until the 3D map draws again, however slow the computer is. */
async function mapMoves() {
  const before = await page.evaluate(() => window.drawn);
  await page.waitForFunction((before) => window.drawn > before, before);
}

/** How much the 3D map draws during the next twenty pictures of the browser. */
const drawnMeanwhile = () => page.evaluate(async () => {
  const frames = async (count) => {
    for (let frame = 0; frame < count; frame++) await new Promise((next) => { requestAnimationFrame(next); });
  };
  // What had begun before may still finish.
  await frames(3);
  const before = window.drawn;
  await frames(20);
  return window.drawn - before;
});

test("on a phone, the 3D map only runs where it can be seen", async () => {
  await drawMap();
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await countDrawing();
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await heading("Ember war", 1).waitFor();
  assert.equal(await page.locator("canvas").count(), 0);
  await section("Map").tap();
  await mapReady();
  const { height } = await page.locator(".space").boundingBox();
  assert.equal(height, PHONE.height - 65);
  await mapMoves();
  await section("Settings").tap();
  await heading("Settings", 1).waitFor();
  assert.ok(await page.locator(".space").isHidden());
  assert.equal(await drawnMeanwhile(), 0, "the map runs while nobody sees it");
  await section("Map").tap();
  await label("Hoarfall").waitFor();
  await mapMoves();

  // Next to every page on a wide screen, also when the window changes its size.
  await section("Settings").tap();
  await page.setViewportSize(WIDE);
  await label("Hoarfall").waitFor();
  assert.ok(await section("Map").isHidden());
  await page.goto(`${address}/campaigns/war/map`);
  await heading("Ember war", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("a tap on the 3D map leads to a planet and back", async () => {
  await drawMap();
  serveCampaign();
  await page.goto(`${address}/campaigns/war/map`);
  await mapReady();
  assert.ok(await colours() > 60, "the map cannot be seen");
  await inspect("map");
  await mapReady();
  await tapPlanet("Hoarfall");
  await heading("Hoarfall", 1).waitFor();
  await label("Hoarfall").waitFor({ state: "hidden" });
  await inspect("map-planet");
  await page.getByRole("link", { name: "All planets" }).tap();
  await heading("Map", 1).waitFor();
  await mapReady();
  // Pages lead the map too.
  await section("Planets").tap();
  await page.locator("main").getByRole("link", { name: "Cindermaw" }).tap();
  await label("Hoarfall").waitFor({ state: "hidden" });
  assert.deepEqual(problems, []);
});

const name = (text) => label(text).getByText(text, { exact: true });

test("the map shows the name of a planet that something points at", async () => {
  await drawMap();
  serveCampaign(CAMPAIGN, {
    id: "game", campaign_id: "war", planet_id: planetId("Vesper Hold"),
    side_a_id: factionId("Lantern Host"), side_b_id: factionId("Rust Synod"),
  });
  await page.setViewportSize(WIDE);
  await page.goto(`${address}/campaigns/war`);
  await mapReady();
  await name("Vesper Hold").waitFor();
  assert.ok(await name("Hoarfall").isHidden());
  // Nobody holds it, so there is nothing to show.
  assert.ok(await label("Glasswater").locator("svg").isHidden());

  // The mouse on the planet, which is above its emblem.
  const { x, y, width } = await label("Hoarfall").boundingBox();
  await page.mouse.move(x + width / 2, y - 14);
  await name("Hoarfall").waitFor();
  await inspect("map-pointed");
  await page.setViewportSize(WIDE);
  await page.mouse.move(1200, 600);
  await name("Hoarfall").waitFor({ state: "hidden" });

  // The keyboard, on the map and in a list.
  const map = page.getByRole("region", { name: "Map" });
  assert.equal(await map.getByRole("link").count(), 12);
  await map.getByRole("link", { name: "Glasswater" }).focus();
  await name("Glasswater").waitFor();
  await section("Planets").click();
  await name("Glasswater").waitFor({ state: "hidden" });
  await page.locator("main").getByRole("link", { name: "Hoarfall" }).focus();
  await name("Hoarfall").waitFor();
  await page.keyboard.press("Enter");
  await heading("Hoarfall", 1).waitFor();
  assert.equal(await map.getByRole("link").count(), 1);
  assert.deepEqual(problems, []);
});

test("the 3D map comes back after leaving the campaign", async () => {
  await drawMap();
  serveCampaign();
  await page.goto(`${address}/campaigns/war/map`);
  for (let visit = 0; visit < 3; visit++) {
    if (visit > 0) await section("Map").tap();
    await mapReady();
    assert.equal(await page.locator("canvas").count(), 1);
    await page.getByRole("link", { name: "All campaigns" }).tap();
    await heading("Campaigns", 1).waitFor();
    assert.equal(await page.locator("canvas").count(), 0);
    await page.getByRole("link", { name: "Ember war" }).tap();
  }
  assert.deepEqual(problems, []);
});

test("the map leaves room for the page below it on small screens", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/planets/${planetId("Hoarfall")}`);
  await page.locator(".sky.ready").waitFor({ timeout: 60_000 });
  for (const size of [PHONE, { width: 320, height: 568 }, { width: 740, height: 360 }]) {
    await page.setViewportSize(size);
    const { height } = await page.locator(".space").boundingBox();
    const room = size.height - height - 66;
    assert.ok(size.width > size.height || room > 100, "the page below the map cannot be seen");
  }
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
    await page.goto(`${address}/campaigns/war/map`);
    const map = page.getByRole("region", { name: "Map" });
    await map.getByRole("link", { name: "Hoarfall" }).waitFor();
    await inspect("flat");
    await map.getByRole("link", { name: "Hoarfall" }).tap();
    await heading("Hoarfall", 1).waitFor();
    await page.getByRole("link", { name: "All planets" }).tap();
    await heading("Map", 1).waitFor();
    assert.equal(await page.getByRole("link", { name: "All planets" }).count(), 0);
    assert.equal(await page.locator("canvas").count(), 0);
    assert.deepEqual(problems, []);
  });
}

const PLAN = {
  id: "game", campaign_id: "war", planet_id: planetId("Vesper Hold"),
  side_a_id: factionId("Lantern Host"), side_b_id: factionId("Rust Synod"), team_a_id: "lamps", team_b_id: "rust",
};

test("players plan the next game, see it on the map, and call it off", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Plan the next game" }).tap();
  await heading("Next game", 1).waitFor();
  await inspect("plan");
  const button = page.getByRole("button", { name: "Plan this game" });
  // The player's own team, and the only other one.
  assert.equal(await page.getByLabel("One side").inputValue(), "lamps");
  assert.equal(await page.getByLabel("The other side").inputValue(), "rust");
  await page.getByLabel("The other side").selectOption("The Lamplighters");
  await page.getByRole("alert").getByText("Choose two different kill teams.").waitFor();
  assert.ok(await button.isDisabled());
  await page.getByLabel("Planet", { exact: true }).selectOption("Vesper Hold");
  await page.getByLabel("The other side").selectOption("Ninth Cog");
  api["PUT campaigns/war/next-game"] = (response) => response.writeHead(502).end();
  await button.tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();

  let sent;
  api["PUT campaigns/war/next-game"] = async (response, request) => {
    sent = await bodyOf(request);
    serveCampaign(CAMPAIGN, PLAN);
    response.writeHead(204).end();
  };
  await button.tap();
  await heading("The Lamplighters against Ninth Cog", 1).waitFor();
  assert.deepEqual(sent, { planet_id: planetId("Vesper Hold"), team_a_id: "lamps", team_b_id: "rust" });
  await page.getByRole("link", { name: "Ninth Cog For Rust Synod" }).waitFor();
  await inspect("next-game");
  await section("Map").tap();
  await page.locator(".sky.ready").waitFor({ timeout: 60_000 });
  await label("Vesper Hold").getByText("Next game").waitFor();
  await section("Overview").tap();
  await page.locator("main").getByRole("link", { name: "Vesper Hold" }).first().tap();
  await page.getByText("The next game is here: The Lamplighters against Ninth Cog.").waitFor();
  await inspect("next-game-planet");

  await section("Overview").tap();
  api["DELETE campaigns/war/next-game"] = (response) => response.writeHead(204).end();
  await page.getByRole("button", { name: "Call it off" }).tap();
  await heading("Ember war", 1).waitFor();
  assert.equal(await page.getByText("Next game", { exact: true }).count(), 0);
  assert.deepEqual(problems, []);
});

test("the page of a planet leads to a plan for a game there", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/planets/${planetId("Glasswater")}`);
  await page.getByRole("link", { name: "Plan the next game here" }).tap();
  await heading("Next game", 1).waitFor();
  assert.equal(await page.getByLabel("Planet", { exact: true }).inputValue(), planetId("Glasswater"));
  assert.deepEqual(problems, []);
});

test("a player adds a kill team, which has a page", async () => {
  serveTeams([]);
  await page.goto(`${address}/campaigns/war/record`);
  await page.getByText("A game is between two kill teams. Add them first.").waitFor();
  await section("Overview").tap();
  await page.getByRole("link", { name: "Add a kill team" }).waitFor();
  await inspect("overview-new");
  await section("Teams").tap();
  await page.getByText("Nobody has added a kill team yet.").waitFor();
  await inspect("teams-empty");
  await page.getByRole("link", { name: "Add a kill team" }).tap();
  await page.getByLabel("Name", { exact: true }).fill("The Lamplighters");
  await page.getByLabel("Fights for").selectOption("Lantern Host");
  // The player who adds it, unless they say otherwise.
  assert.equal(await page.getByLabel("Led by").inputValue(), "user");
  await page.getByLabel("What is it on the tabletop?").fill("Lamp keepers");
  await page.getByLabel("Roster in KTDash").fill("example.org");
  await inspect("add-team");
  const button = page.getByRole("button", { name: "Add this team" });
  const wrong = { code: "invalid", message: "Use the address of a roster in KTDash." };
  api["POST campaigns/war/teams"] = (response) => send(response, 400, wrong);
  await button.tap();
  await page.getByRole("alert").getByText(wrong.message).waitFor();
  await page.getByLabel("Roster in KTDash").fill(TEAM.ktdash);
  let sent;
  api["POST campaigns/war/teams"] = async (response, request) => {
    sent = await bodyOf(request);
    serveTeams([TEAM, RIVALS]);
    send(response, 200, TEAM);
  };
  await button.tap();
  await heading("The Lamplighters", 1).waitFor();
  assert.deepEqual(sent, {
    name: "The Lamplighters", faction_id: TEAM.faction_id, owner_id: "user", kind: "Lamp keepers", ktdash: TEAM.ktdash, story: "",
  });
  const roster = page.getByRole("link", { name: "Roster in KTDash" });
  assert.equal(await roster.getAttribute("href"), TEAM.ktdash);
  await page.locator("main").getByRole("link", { name: "Lantern Host" }).tap();
  await heading("Its kill teams", 2).waitFor();
  await section("Overview").tap();
  await heading("Kill teams", 2).waitFor();
  assert.equal(await page.getByRole("link", { name: /Add .* kill team/ }).count(), 0);
  await section("Teams").tap();
  await page.getByText("Led by Bram for Rust Synod").waitFor();
  await inspect("teams");
  assert.deepEqual(problems, []);
});

test("a player fills a kill team with operatives, and writes about them", async () => {
  serveTeams([TEAM]);
  await page.goto(`${address}/campaigns/war/teams/lamps`);
  await page.locator("dl").getByText("Lamp keepers").waitFor();
  await page.getByRole("button", { name: "Remove this team" }).waitFor();
  const sent = [];
  api["POST campaigns/war/teams/lamps/operatives"] = async (response, request) => {
    sent.push(await bodyOf(request));
    send(response, 200, { ...VESNA, ...sent.at(-1), id: `operative-${sent.length}` });
  };
  const name = page.getByLabel("Name of an operative");
  await name.fill("Vesna");
  await page.getByLabel("Role").fill("Sniper");
  await name.press("Enter");
  await page.getByRole("link", { name: "Vesna Sniper" }).waitFor();
  // Ready for the next one.
  await page.waitForFunction(() => document.activeElement.id === "recruit" && !document.activeElement.value);
  await name.fill("Osk");
  await name.press("Enter");
  await page.getByRole("link", { name: "Osk" }).waitFor();
  assert.deepEqual(sent.map(({ name, role }) => [name, role]), [["Vesna", "Sniper"], ["Osk", ""]]);
  assert.equal(await page.getByRole("button", { name: "Remove this team" }).count(), 0);
  await inspect("team");

  serveTeams([TEAM], [VESNA]);
  await page.goto(`${address}/campaigns/war/operatives/vesna`);
  await page.getByRole("link", { name: "Edit or write more" }).tap();
  await page.getByLabel("Nickname").fill("Wick");
  await page.getByLabel("The story of the operative").fill("She never sleeps.");
  await inspect("edit-operative");
  let edit;
  api["PUT campaigns/war/operatives/vesna"] = async (response, request) => {
    edit = await bodyOf(request);
    serveTeams([TEAM], [{ ...VESNA, ...edit }]);
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Save" }).tap();
  await heading("Vesna “Wick”", 1).waitFor();
  assert.deepEqual(edit, { name: "Vesna", nickname: "Wick", role: "Sniper", story: "She never sleeps.", profile_id: null });
  await page.getByText("She never sleeps.").waitFor();
  await inspect("operative");

  api["DELETE campaigns/war/operatives/vesna"] = (response) => {
    serveTeams([TEAM]);
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Remove this operative" }).tap();
  await page.getByRole("button", { name: "Yes, remove it" }).tap();
  await heading("The Lamplighters", 1).waitFor();
  await page.goto(`${address}/campaigns/war/operatives/vesna`);
  await page.getByText("This campaign has no such operative.").waitFor();
  assert.deepEqual(problems, []);
});

const SHEET = { id: "sheet", owner_id: "user", name: "Lamp keepers", revision: 1, created_at: 1_798_000_000, updated_at: 1_798_000_000, removed_at: null };
// Made up, as everything here.
const LIGHT = { id: "light", kind: "ability", name: "Light", cost: "", text: "Friends nearby see in the dark.", page: "" };
const GLARE = { id: "glare", kind: "weapon", name: "Glare", cost: "", text: "Whoever is hit looks away.", page: "" };
const OIL = { id: "oil", kind: "ploy", name: "More oil", cost: "1 CP", text: "Light one lamp again.\nIt burns until the end.", page: "p. 7" };
const WICKS = { id: "wicks", kind: "equipment", name: "Spare wicks", cost: "", text: "", page: "" };
const LONG_LAMP = { name: "Long lamp", attacks: 4, hit: 3, damage: 2, critical: 5, note: "Too bright", rules: ["glare"] };
const SNIPER = {
  id: "sniper", name: "Sniper", wounds: 9, actions: 2, movement: 6, save: 4, weapons: [LONG_LAMP], rules: ["light"], page: "p. 4",
};
const CONTENT = { operatives: [SNIPER, { id: "stoker", name: "Stoker" }], rules: [LIGHT, GLARE, OIL, WICKS] };

/** Puts a sheet into the stand-in, and keeps what the app saves. */
function serveSheet(content = CONTENT, sheet = SHEET, teams = []) {
  const owner = { id: sheet.owner_id, name: sheet.owner_id === "user" ? "Ansel" : "Bram" };
  const saved = [];
  let now = { ...sheet, content: JSON.stringify(content) };
  const summary = () => {
    const { operatives = [], rules = [] } = JSON.parse(now.content);
    return { ...now, content: undefined, owner_name: owner.name, operatives: operatives.length, rules: rules.length };
  };
  api["GET sheets"] = (response) => send(response, 200, [summary()]);
  api["GET sheets/sheet"] = (response) => send(response, 200, { sheet: now, owner, teams });
  api["PUT sheets/sheet"] = async (response, request) => {
    const edit = await bodyOf(request);
    if (edit.revision !== now.revision) return send(response, 409, { code: "conflict", message: "This sheet was changed in the meantime." });
    saved.push(edit);
    now = { ...now, name: edit.name, content: JSON.stringify(edit.content), revision: now.revision + 1 };
    return send(response, 200, now);
  };
  /** As if it was changed on another device. */
  const change = (content) => { now = { ...now, content: JSON.stringify(content), revision: now.revision + 1 }; };
  return { saved, change };
}

test("a player starts a sheet and fills in an operative", async () => {
  api["GET sheets"] = (response) => send(response, 200, []);
  await page.goto(address);
  await page.getByRole("link", { name: "Stats and rules" }).tap();
  await heading("Stats and rules", 1).waitFor();
  await inspect("sheets-empty");
  let started;
  api["POST sheets"] = async (response, request) => {
    started = await bodyOf(request);
    send(response, 200, { ...SHEET, content: "{}" });
  };
  const { saved } = serveSheet({});
  await page.getByLabel("Name of the kill team").fill("Lamp keepers");
  await page.getByRole("button", { name: "Start this sheet" }).tap();
  await heading("Lamp keepers", 1).waitFor();
  assert.deepEqual(started, { name: "Lamp keepers", copy_of: null });
  await inspect("sheet-empty");

  await page.getByRole("link", { name: "Add an operative" }).tap();
  await page.getByLabel("Name", { exact: true }).fill("Sniper");
  await page.getByLabel("Wounds").fill("9");
  await page.getByLabel("Save", { exact: true }).fill("4+");
  await page.getByRole("button", { name: "Add a weapon" }).tap();
  const weapon = page.getByRole("group", { name: "New weapon" });
  await weapon.getByLabel("Name", { exact: true }).fill("Long lamp");
  const lamp = page.getByRole("group", { name: "Long lamp" });
  await lamp.getByLabel("Attacks").fill("4");
  await lamp.getByLabel("Hits on").fill("3");
  await lamp.getByText("Weapon rules that others can have too").tap();
  await lamp.getByRole("button", { name: "Write a weapon rule" }).tap();
  await lamp.getByLabel("Name", { exact: true }).nth(1).fill("Glare");
  await lamp.getByLabel("What it does").fill("Whoever is hit looks away.");
  await page.getByRole("button", { name: "Write an ability" }).tap();
  await inspect("edit-profile");
  // A second one was started by mistake.
  await page.getByRole("button", { name: "Leave it out" }).last().tap();
  await page.getByRole("button", { name: "Save and add another" }).tap();
  await page.waitForFunction(() => location.search.startsWith("?after="));
  assert.equal(await page.getByLabel("Name", { exact: true }).inputValue(), "");
  const [{ content: { operatives: [one], rules: [glare] } }] = saved;
  assert.deepEqual({ ...glare, id: "glare" }, GLARE);
  assert.deepEqual({ ...one, id: "sniper" }, {
    ...SNIPER, actions: null, movement: null, rules: [], page: "",
    weapons: [{ ...LONG_LAMP, damage: null, critical: null, note: "", rules: [glare.id] }],
  });

  // The next one can start from a weapon that is there already.
  await page.getByLabel("Name", { exact: true }).fill("Scout");
  await page.getByLabel("Next weapon").selectOption("Long lamp");
  await page.getByRole("button", { name: "Add a weapon" }).tap();
  assert.equal(await lamp.getByLabel("Attacks").inputValue(), "4");
  await page.getByRole("button", { name: "Save", exact: true }).tap();
  await heading("Scout", 1).waitFor();
  await page.getByText("4 attacks, hits on 3+").waitFor();
  assert.deepEqual(saved[1].content.operatives[1].weapons, one.weapons);
  assert.equal(saved[1].content.rules.length, 1);
  assert.deepEqual(problems, []);
});

test("a player changes what is in a sheet", async () => {
  const { saved, change } = serveSheet();
  await page.goto(`${address}/sheets/sheet`);
  await page.getByRole("link", { name: "Sniper 9 wounds, 1 weapon" }).waitFor();
  await page.getByText("Light one lamp again.").waitFor();
  // It is there to be read, until the player wants to change something.
  assert.equal(await page.getByRole("link", { name: /Edit|Add/ }).count(), 0);
  assert.equal(await page.getByRole("button", { name: "Remove this sheet" }).count(), 0);
  await inspect("sheet");
  await page.getByRole("button", { name: "Edit this sheet" }).tap();
  await page.getByRole("link", { name: "Edit More oil" }).waitFor();
  await inspect("sheet-edit");
  await page.getByRole("link", { name: "Sniper" }).tap();
  await heading("Sniper", 1).waitFor();
  await page.getByText("4 attacks, hits on 3+, damage 2, critical 5").waitFor();
  await inspect("profile");

  // A copy has everything but the name.
  await page.getByRole("link", { name: "Copy to a new operative" }).tap();
  await page.getByLabel("Name", { exact: true }).first().fill("Lookout");
  await page.getByLabel("Wounds").fill("8");
  assert.ok(await page.getByRole("checkbox", { name: "Light" }).isChecked());
  await page.getByRole("button", { name: "Save", exact: true }).tap();
  await heading("Lookout", 1).waitFor();
  const copy = saved[0].content.operatives[2];
  assert.deepEqual({ ...copy, id: "sniper" }, { ...SNIPER, name: "Lookout", wounds: 8 });
  assert.notEqual(copy.id, "sniper");

  // A rule is given to several operatives at once.
  await page.getByRole("link", { name: "Lamp keepers" }).tap();
  await page.getByRole("link", { name: "Add a unique action" }).tap();
  await heading("Add a unique action", 1).waitFor();
  await page.getByLabel("Name", { exact: true }).fill("Signal");
  await page.getByLabel("Cost").fill("1 AP");
  await page.getByRole("checkbox", { name: "Sniper" }).tap();
  await page.getByRole("checkbox", { name: "Stoker" }).tap();
  await inspect("edit-rule");
  await page.getByRole("button", { name: "Save" }).tap();
  await page.getByRole("link", { name: "Edit Signal" }).waitFor();
  const last = () => saved.at(-1).content;
  const signal = last().rules.at(-1);
  assert.deepEqual({ ...signal, id: "" }, { id: "", kind: "action", name: "Signal", cost: "1 AP", text: "", page: "" });
  assert.deepEqual(last().operatives.map(({ rules }) => rules.includes(signal.id)), [true, true, false]);

  // Another device added something meanwhile, which stays.
  await page.getByRole("link", { name: "Edit More oil" }).tap();
  const added = { ...WICKS, id: "added", name: "Added elsewhere" };
  change({ ...last(), rules: [...last().rules, added] });
  await page.getByLabel("Cost").fill("2 CP");
  await page.getByRole("button", { name: "Save" }).tap();
  await page.getByText("Added elsewhere").waitFor();
  await page.getByText("2 CP · Book: p. 7").waitFor();
  // The same rule was changed there too, so the player has to look at it first.
  await page.getByRole("link", { name: "Edit More oil" }).tap();
  change({ ...last(), rules: last().rules.map((rule) => (rule.id === "oil" ? { ...rule, cost: "3 CP" } : rule)) });
  await page.getByLabel("Cost").fill("0 CP");
  await page.getByRole("button", { name: "Save" }).tap();
  await page.getByRole("alert").getByText("changed in the meantime").waitFor();

  await page.goto(`${address}/sheets/sheet/edit-rule?rule=light`);
  await page.getByRole("button", { name: "Remove this rule" }).tap();
  await page.getByRole("button", { name: "Yes, remove it" }).tap();
  await heading("Lamp keepers", 1).waitFor();
  assert.ok(!last().rules.some(({ id }) => id === "light"));
  await page.goto(`${address}/sheets/sheet/edit-rule?rule=light`);
  await heading("Not found", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("a sheet can be renamed, brought back to an earlier version, and removed", async () => {
  const { saved } = serveSheet();
  await page.goto(`${address}/sheets/sheet`);
  await page.getByRole("button", { name: "Edit this sheet" }).tap();
  await page.getByLabel("Name", { exact: true }).fill("Keepers");
  await page.getByRole("button", { name: "Rename" }).tap();
  await heading("Keepers", 1).waitFor();
  assert.deepEqual(saved[0].name, "Keepers");
  api["GET sheets/sheet/versions"] = (response) =>
    send(response, 200, [{ revision: 1, name: "Lamp keepers", updated_at: 1_798_000_000, operatives: 2, rules: 4 }]);
  await page.getByRole("link", { name: "Earlier versions" }).tap();
  await page.getByText("Lamp keepers, 2 operatives and 4 rules").waitFor();
  await inspect("versions");
  api["POST sheets/sheet/versions/1/restore"] = (response) =>
    send(response, 200, { ...SHEET, revision: 3, content: JSON.stringify(CONTENT) });
  await page.getByRole("button", { name: "Go back to" }).tap();
  await heading("Lamp keepers", 1).waitFor();

  const refused = { code: "conflict", message: "A kill team still uses this sheet." };
  api["DELETE sheets/sheet"] = (response) => send(response, 409, refused);
  await page.getByRole("button", { name: "Remove this sheet" }).tap();
  await page.getByRole("button", { name: "Yes, remove it" }).tap();
  await page.getByRole("alert").getByText(refused.message).waitFor();
  api["DELETE sheets/sheet"] = (response) => {
    serveSheet(CONTENT, { ...SHEET, removed_at: 1_798_000_001 });
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Yes, remove it" }).tap();
  await heading("Removed", 2).waitFor();
  await inspect("sheets-removed");
  api["POST sheets/sheet/restore"] = (response) => {
    serveSheet();
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Bring back Lamp keepers" }).tap();
  await heading("Lamp keepers", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("a player reads the sheet of a friend, and copies it", async () => {
  serveSheet(CONTENT, { ...SHEET, owner_id: "other" }, [{ campaign_id: "war", campaign_name: "Ember war", team_id: "rust", team_name: "Ninth Cog" }]);
  await page.goto(`${address}/sheets`);
  await heading("From friends", 2).waitFor();
  await inspect("sheets");
  await page.getByRole("link", { name: "Lamp keepers By Bram, 2 operatives and 4 rules" }).tap();
  await page.getByText("Filled in by Bram").waitFor();
  await page.getByRole("link", { name: "Ninth Cog Ember war" }).waitFor();
  assert.equal(await page.getByRole("link", { name: /Edit|Add/ }).count(), 0);
  await inspect("sheet-friend");
  await page.getByRole("link", { name: "Sniper" }).tap();
  await heading("Sniper", 1).waitFor();
  assert.equal(await page.getByRole("link", { name: "Edit" }).count(), 0);
  await page.goto(`${address}/sheets/sheet/edit-operative?operative=sniper`);
  await heading("Not found", 1).waitFor();
  await page.getByRole("link", { name: "Go to the sheet" }).tap();
  let copied;
  api["GET sheets/copy"] = (response) => send(response, 200, { sheet: { ...SHEET, id: "copy", name: "Mine now", content: "{}" }, owner: { id: "user", name: "Ansel" }, teams: [] });
  api["POST sheets"] = async (response, request) => {
    copied = await bodyOf(request);
    send(response, 200, { ...SHEET, id: "copy", content: "{}" });
  };
  await page.getByRole("button", { name: "Copy this sheet" }).tap();
  await heading("Mine now", 1).waitFor();
  assert.deepEqual(copied, { name: "Lamp keepers (copy)", copy_of: "sheet" });
  assert.deepEqual(problems, []);
});

test("a team uses a sheet, and its operatives have their stats", async () => {
  serveSheet();
  serveTeams([TEAM], [VESNA]);
  await page.goto(`${address}/campaigns/war/teams/lamps`);
  await page.getByRole("link", { name: "Add stats and rules" }).tap();
  await page.getByRole("radio", { name: "Lamp keepers By Ansel" }).tap();
  await inspect("choose-sheet");
  let chosen;
  const team = { ...TEAM, sheet_id: "sheet" };
  api["PUT campaigns/war/teams/lamps/sheet"] = async (response, request) => {
    chosen = await bodyOf(request);
    serveTeams([team], [{ ...VESNA, profile_id: "sniper" }, { ...VESNA, id: "osk", name: "Osk", role: "Cook" }]);
    send(response, 200, { ...SHEET, content: JSON.stringify(CONTENT) });
  };
  await page.getByRole("button", { name: "Use this" }).tap();
  await heading("The Lamplighters", 1).waitFor();
  assert.deepEqual(chosen, { sheet_id: "sheet" });
  await page.getByText("Light one lamp again.").waitFor();
  await heading("Equipment", 2).waitFor();
  assert.equal(await page.getByText("Friends nearby see in the dark.").count(), 0);
  await inspect("team-rules");
  await page.getByRole("link", { name: "Vesna Sniper" }).tap();
  await heading("Stats and rules", 2).waitFor();
  await page.locator("dl.stats").getByText("4+").waitFor();
  await page.getByText("Friends nearby see in the dark.").waitFor();
  await page.getByText("Whoever is hit looks away.").waitFor();
  await inspect("operative-rules");

  // One that has no entry yet gets one by hand.
  await page.goto(`${address}/campaigns/war/operatives/osk`);
  await page.getByText("has no entry called like this role or name").waitFor();
  await page.getByRole("link", { name: "Edit or write more" }).tap();
  await page.getByLabel("Stats and rules").selectOption("Stoker");
  let edit;
  api["PUT campaigns/war/operatives/osk"] = async (response, request) => {
    edit = await bodyOf(request);
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Save" }).tap();
  await heading("Osk", 1).waitFor();
  assert.equal(edit.profile_id, "stoker");
  // The form has the entry of someone who is linked already.
  await page.goto(`${address}/campaigns/war/edit-operative?operative=vesna`);
  await page.waitForFunction(() => document.querySelector("#profile")?.value === "sniper");

  // A new sheet leads to filling it in.
  await page.goto(`${address}/campaigns/war/team-sheet?team=lamps`);
  assert.ok(await page.getByRole("radio", { name: "Lamp keepers By Ansel" }).isChecked());
  await page.getByRole("radio", { name: "A new one" }).tap();
  serveSheet({ operatives: [{ id: "stoker", name: "Stoker" }] });
  await page.getByRole("button", { name: "Use this" }).tap();
  await page.getByText("Only names are needed.").waitFor();
  assert.deepEqual(chosen, { sheet_id: null });

  let left = false;
  api["DELETE campaigns/war/teams/lamps/sheet"] = (response) => {
    left = true;
    serveTeams([TEAM], [VESNA]);
    response.writeHead(204).end();
  };
  await page.goto(`${address}/campaigns/war/team-sheet?team=lamps`);
  await page.getByRole("radio", { name: "None" }).tap();
  await page.getByRole("button", { name: "Use this" }).tap();
  await page.getByRole("link", { name: "Add stats and rules" }).waitFor();
  assert.ok(left);
  assert.deepEqual(problems, []);
});

/** A game on Vesper Hold, which Lantern Host held, as Bram reported it. */
/** Merges a change as the server does. */
function merge(old, change) {
  if (typeof change !== "object" || change === null) return change;
  const merged = { ...old };
  for (const [name, value] of Object.entries(change)) merged[name] = merge(merged[name], value);
  return merged;
}

/** A game between two teams that is being played, and how the server has it. */
function serveGame() {
  serveSheet();
  const osk = { ...VESNA, id: "osk", name: "Osk", role: "Stoker" };
  const cog = { ...VESNA, id: "cog", team_id: "rust", name: "Brann", role: "Gunner" };
  const game = { state: {}, sent: [] };
  serveCampaign(CAMPAIGN, PLAN, [], MAP, [{ ...TEAM, sheet_id: "sheet" }, RIVALS], [VESNA, osk, cog]);
  api["GET campaigns/war/live/game"] = (response) => send(response, 200, game.state);
  api["PATCH campaigns/war/live/game"] = async (response, request) => {
    const change = await bodyOf(request);
    game.sent.push(change);
    game.state = merge(game.state, change);
    send(response, 200, game.state);
  };
  return game;
}

/** The phone of the other player, next to this one. */
async function otherPhone() {
  const other = await browser.newPage({ viewport: PHONE, hasTouch: true, reducedMotion: "reduce" });
  other.setDefaultTimeout(40_000);
  other.on("pageerror", (error) => problems.push(error.message));
  await other.addInitScript(leaveMapDark);
  await other.route("**/api/me", (route) => route.fulfill({ json: { ...USER, id: "other", name: "Bram" } }));
  return other;
}

const person = (phone, name) => phone.locator(".person", { hasText: name });
const wounds = (phone, name, number) => person(phone, name).locator(".glance b").first().getByText(number, { exact: true }).waitFor();
const button = (phone, name) => phone.getByRole("button", { name, exact: true });

test("two phones show the same game while it is played", async () => {
  const game = serveGame();
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Play this game" }).tap();
  await heading("Vesper Hold", 1).waitFor();
  await heading("The Lamplighters", 2).waitFor();
  // The player's own team, and nothing of the campaign around it.
  assert.equal(await page.locator(".sky:visible, nav:visible").count(), 0);
  assert.ok(!(await person(page, "Brann").isVisible()));
  await inspect("battle");
  const other = await otherPhone();
  await other.goto(`${address}/campaigns/war/battle`);
  await other.getByRole("heading", { name: "Ninth Cog" }).waitFor();
  assert.ok(!(await person(other, "Vesna").isVisible()));

  await person(page, "Vesna").locator("summary").tap();
  await page.getByText("Whoever is hit looks away.").first().waitFor();
  const less = button(page, "One less: Vesna, wounds left");
  await less.tap();
  await less.tap();
  await less.tap();
  await wounds(page, "Vesna", "6");
  await inspect("battle-open");
  await button(other, "Opponent").tap();
  const start = Date.now();
  await wounds(other, "Vesna", "6");
  assert.ok(Date.now() - start < 5000, "the other phone is slow");
  // A wrong tap is corrected right there. What is open stays open.
  await button(page, "One more: Vesna, wounds left").tap();
  await wounds(page, "Vesna", "7");
  await wounds(other, "Vesna", "7");
  assert.ok(await less.isVisible());

  // Activated in this turn, and a new turn begins with nobody activated.
  await person(page, "Vesna").getByRole("button", { name: "Mark as activated" }).tap();
  assert.ok(!(await less.isVisible()));
  await person(other, "Vesna").locator(".word", { hasText: "Activated" }).waitFor();
  await button(other, "Mission").tap();
  await button(other, "One more: Turn").tap();
  await button(other, "One more: Score of Ninth Cog").tap();
  await page.locator(".now", { hasText: "Turn 2" }).getByText("0 : 1").waitFor();
  await person(page, "Vesna").locator(".word").waitFor({ state: "detached" });

  // Without stats, the page counts the damage. Out is only out of this game.
  await button(page, "Opponent").tap();
  await person(page, "Brann").locator("summary").tap();
  await button(page, "One more: Brann, damage taken").tap();
  await wounds(page, "Brann", "1");
  await inspect("battle-opponent");
  await person(page, "Brann").getByRole("button", { name: "Take out" }).tap();
  await button(other, "My team").tap();
  await person(other, "Brann").locator(".word", { hasText: "Out" }).waitFor();

  await button(page, "Mission").tap();
  await inspect("battle-mission-empty");
  await button(page, "Add the mission").tap();
  await page.getByLabel("Name").fill("Hold the lamp");
  await page.getByLabel("What to do, in your own words").fill("Whoever stands next to it scores.");
  await page.getByLabel("Page in the book, or a link").fill("Page 4");
  await inspect("battle-mission-form");
  await button(page, "Save the mission").tap();
  await inspect("battle-mission");
  await button(other, "Mission").tap();
  await other.getByText("Whoever stands next to it scores.").waitFor();
  await button(page, "Ploys").tap();
  await page.getByText("Light one lamp again.").waitFor();
  assert.deepEqual(game.state.operatives.vesna, { damage: 2, activated: 1 });
  await other.close();
  assert.deepEqual(problems, []);
});

test("a phone without a connection keeps its changes and sends them later", async () => {
  const game = serveGame();
  await page.goto(`${address}/campaigns/war/battle`);
  await person(page, "Vesna").locator("summary").tap();
  await page.context().setOffline(true);
  const less = button(page, "One less: Vesna, wounds left");
  await less.tap();
  await less.tap();
  await wounds(page, "Vesna", "7");
  await page.getByText("No connection. Not sent yet: Vesna.").waitFor();
  await inspect("battle-offline");
  // Meanwhile, the other phone changes the same operative and another one.
  game.state = { operatives: { vesna: { damage: 5, activated: 1 }, cog: { out: true } } };
  await page.context().setOffline(false);
  await page.getByText("No connection").waitFor({ state: "detached" });
  // The last one to arrive counts, and both phones have it.
  await wounds(page, "Vesna", "7");
  assert.deepEqual(game.state.operatives, { vesna: { damage: 2, activated: 1 }, cog: { out: true } });
  await person(page, "Vesna").locator(".word", { hasText: "Activated" }).waitFor();

  // Also if the page is closed before they are sent.
  const take = api["PATCH campaigns/war/live/game"];
  api["PATCH campaigns/war/live/game"] = (response) => response.destroy();
  await less.tap();
  await page.getByText("Not sent yet: Vesna.").waitFor();
  await page.goto("about:blank");
  api["PATCH campaigns/war/live/game"] = take;
  assert.equal(game.state.operatives.vesna.damage, 2);
  await page.goto(`${address}/campaigns/war/battle`);
  await wounds(page, "Vesna", "6");
  await page.waitForFunction(() => localStorage.length === 0);
  assert.equal(game.state.operatives.vesna.damage, 3);
  // What was sent is not sent again.
  const { length } = game.sent;
  await page.reload();
  await wounds(page, "Vesna", "6");
  assert.equal(game.sent.length, length);
  assert.deepEqual(problems, []);
});

test("ending the game opens the report with what is known", async () => {
  const game = serveGame();
  game.state = { scores: { lamps: 4, rust: 3 }, operatives: { cog: { out: true, damage: 9 }, osk: { away: true } } };
  await page.goto(`${address}/campaigns/war/battle`);
  await page.getByText("1 stayed at home").tap();
  await inspect("battle-home");
  await button(page, "Mission").tap();
  await button(page, "End the game and report it").tap();
  await heading("Record a game", 1).waitFor();
  await page.getByText("The points at the end: The Lamplighters 4, Ninth Cog 3").waitFor();
  assert.equal(await page.getByLabel("One side").inputValue(), "lamps");
  assert.ok(await page.getByRole("checkbox", { name: "Vesna" }).isChecked());
  assert.ok(!(await page.getByRole("checkbox", { name: "Osk" }).isChecked()));
  assert.equal(await page.getByLabel("What became of Vesna").inputValue(), "0");
  assert.equal(await page.getByLabel("What became of Brann").inputValue(), "1");
  await inspect("battle-report");

  // The other phone learns that the game is over, and leads to the result.
  const other = await otherPhone();
  await other.goto(`${address}/campaigns/war/battle`);
  await other.getByRole("heading", { name: "Ninth Cog" }).waitFor();
  api["GET campaigns/war/live/game"] = (response) => send(response, 404, { code: "not_found", message: "This game is over." });
  serveCampaign(CAMPAIGN, null, [{ ...battle({}), reported_by_id: "user" }], MAP, [TEAM, RIVALS], [VESNA]);
  await other.getByText("No game is being played.").waitFor();
  await other.getByRole("link", { name: "Ninth Cog beat The Lamplighters" }).tap();
  await button(other, "Confirm the result").waitFor();
  await other.close();
  await page.goto(`${address}/campaigns/war/battle`);
  await page.getByText("No game is being played.").waitFor();
  await inspect("battle-over");
  assert.deepEqual(problems, []);
});

test("at the table, a player sees only their own team", async () => {
  serveSheet();
  const own = { ...TEAM, sheet_id: "sheet" };
  const osk = { ...VESNA, id: "osk", name: "Osk", role: "Stoker" };
  const other = { ...VESNA, id: "cog", team_id: "rust", name: "Cog" };
  serveCampaign(CAMPAIGN, PLAN, [], MAP, [own, RIVALS], [VESNA, osk, other]);
  await page.goto(`${address}/campaigns/war/teams/lamps`);
  await page.getByRole("link", { name: "Play with this team" }).tap();
  await heading("The Lamplighters", 1).waitFor();
  const vesna = page.locator("summary", { hasText: "Vesna" });
  await vesna.getByText("4+").waitFor();
  assert.equal(await page.getByText("Cog", { exact: false }).count(), 0);
  // Nothing to fill in or to change, and nothing of the campaign around it.
  assert.equal(await page.locator("input, textarea, select, main form").count(), 0);
  assert.equal(await page.getByRole("link", { name: /Edit|Add/ }).count(), 0);
  assert.equal(await page.locator(".sky:visible, nav:visible").count(), 0);
  await inspect("play");
  await vesna.tap();
  const lamp = page.locator(".person[open] .rule", { hasText: "Long lamp" });
  await lamp.getByText("Whoever is hit looks away.").waitFor();
  await page.getByText("Friends nearby see in the dark.").waitFor();
  await inspect("play-open");
  // Only one is open at a time.
  await page.locator("summary", { hasText: "Osk" }).tap();
  assert.equal(await page.locator(".person[open]").count(), 1);
  const ploy = page.getByText("Light one lamp again.");
  assert.ok(!(await ploy.isVisible()));
  await page.getByRole("button", { name: "Ploys and equipment" }).tap();
  await ploy.waitFor();
  assert.ok(!(await vesna.isVisible()));
  await inspect("play-ploys");
  await page.getByRole("link", { name: "Stop playing" }).tap();
  await page.getByRole("link", { name: "Record the result" }).waitFor();
  assert.deepEqual(problems, []);
});

test("playing says what is missing, and asks which team when there are several", async () => {
  serveSheet();
  serveTeams([RIVALS]);
  await page.goto(`${address}/campaigns/war/play`);
  await page.getByText("You do not lead a kill team").waitFor();
  await inspect("play-none");
  const second = { ...TEAM, id: "wicks", name: "The Wicks", sheet_id: "sheet" };
  serveTeams([TEAM, second, RIVALS]);
  await page.reload();
  await page.getByText("Which team do you play?").waitFor();
  assert.equal(await page.getByRole("link", { name: "Ninth Cog" }).count(), 0);
  await inspect("play-choose");
  await page.getByRole("link", { name: "The Lamplighters" }).tap();
  await page.getByRole("link", { name: "Add stats and rules" }).waitFor();
  await page.goto(`${address}/campaigns/war/teams/wicks`);
  await page.getByRole("link", { name: "Play with this team" }).tap();
  await heading("The Wicks", 1).waitFor();
  await page.getByText("This team has no operatives yet.").waitFor();
  assert.deepEqual(problems, []);
});

const battle = (changes) => ({
  id: "battle", campaign_id: "war", planet_id: planetId("Vesper Hold"),
  side_a_id: factionId("Lantern Host"), side_b_id: factionId("Rust Synod"), team_a_id: "lamps", team_b_id: "rust",
  outcome: "side_b", new_holder_id: factionId("Rust Synod"), story: "The lamps went out.\nNobody ran.", fighters: null,
  reported_by_id: "other", reported_at: 1_798_400_000, confirmed_by_id: null, confirmed_at: null, ...changes,
});
const CONFIRMED = { confirmed_by_id: "user", confirmed_at: 1_798_400_100 };

/** The map after a kill team took a planet. */
const mapWith = (planet, team) => ({
  ...MAP,
  planets: MAP.planets.map((one) => (one.name === planet ? { ...one, controller_id: team.faction_id, holding_team_id: team.id } : one)),
});

test("a player records the planned game, which ends the plan", async () => {
  const plan = PLAN;
  // The team that took the planet holds it, whatever it did there before.
  serveCampaign(CAMPAIGN, plan, [], mapWith("Vesper Hold", TEAM));
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Record the result" }).tap();
  await heading("Record a game", 1).waitFor();
  assert.equal(await page.getByLabel("Planet", { exact: true }).inputValue(), plan.planet_id);
  await page.getByText("Recording it ends the plan for the next game.").waitFor();
  await page.getByRole("radio", { name: "The Lamplighters" }).check();
  await page.getByText("Vesper Hold is still held by The Lamplighters for Lantern Host.").waitFor();
  await page.getByRole("radio", { name: "Nobody, it was a draw" }).check();
  assert.equal(await page.getByRole("checkbox").count(), 0);
  await page.getByRole("radio", { name: "Ninth Cog" }).check();
  assert.ok(await page.getByRole("checkbox", { name: "Ninth Cog now holds Vesper Hold" }).isChecked());
  await page.getByLabel("What will everyone remember?").fill("The lamps went out.");
  await inspect("record");

  const button = page.getByRole("button", { name: "Record this game" });
  api["POST campaigns/war/battles"] = (response) => response.writeHead(502).end();
  await button.tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();
  let sent;
  api["POST campaigns/war/battles"] = async (response, request) => {
    sent = await bodyOf(request);
    const { takes_planet, fighters, ...rest } = sent;
    const mine = battle({ ...rest, reported_by_id: "user" });
    api["GET campaigns/war"] = (response) => response.writeHead(502).end();
    send(response, 200, mine);
  };
  await button.tap();
  // It is saved, but the campaign did not load. Another try must not record it twice.
  await page.waitForFunction(() => document.querySelector("form .wrong") && !document.querySelector("form .main").disabled);
  let again = 0;
  api["POST campaigns/war/battles"] = (response) => { again += 1; response.writeHead(502).end(); };
  api["PUT campaigns/war/battles/battle"] = (response) => {
    const { takes_planet, fighters, ...rest } = sent;
    serveCampaign(CAMPAIGN, null, [battle({ ...rest, reported_by_id: "user" })]);
    response.writeHead(204).end();
  };
  await button.tap();
  await page.getByText("This counts once another player confirms it.").waitFor();
  assert.equal(again, 0);
  assert.deepEqual(sent, {
    planet_id: plan.planet_id, team_a_id: "lamps", team_b_id: "rust", outcome: "side_b", takes_planet: true, story: "The lamps went out.", fighters: [],
  });
  assert.equal(await page.getByRole("button", { name: "Confirm the result" }).count(), 0);
  await inspect("reported");
  await section("Overview").tap();
  await heading("Ember war", 1).waitFor();
  await heading("Waiting to be confirmed", 2).waitFor();
  assert.equal(await page.getByRole("link", { name: "Record the result" }).count(), 0);
  assert.deepEqual(problems, []);
});

test("another player confirms a result, and the planet changes hands", async () => {
  const reported = battle();
  serveCampaign(CAMPAIGN, null, [reported]);
  await page.goto(`${address}/campaigns/war`);
  await page.locator("main").getByRole("link", { name: "Ninth Cog beat The Lamplighters" }).tap();
  await page.getByText("Bram reported this. Is it right?").waitFor();
  await page.getByText("Ninth Cog takes Vesper Hold for Rust Synod.").waitFor();
  await inspect("confirm");
  const button = page.getByRole("button", { name: "Confirm the result" });
  const corrected = { code: "conflict", message: "This report was corrected in the meantime. Look at it again." };
  api["PUT campaigns/war/battles/battle/confirmation"] = (response) => send(response, 409, corrected);
  await button.tap();
  await page.getByRole("alert").getByText(corrected.message).waitFor();

  let seen;
  api["PUT campaigns/war/battles/battle/confirmation"] = async (response, request) => {
    seen = await bodyOf(request);
    serveCampaign(CAMPAIGN, null, [battle(CONFIRMED)], mapWith("Vesper Hold", RIVALS));
    response.writeHead(204).end();
  };
  await button.tap();
  await page.getByText("Ninth Cog took Vesper Hold for Rust Synod.").waitFor();
  assert.deepEqual(seen, reported);
  await inspect("confirmed");
  await page.locator("main").getByRole("link", { name: "Vesper Hold" }).tap();
  await page.getByText("held by Ninth Cog for Rust Synod").first().waitFor();
  await heading("Games fought here", 2).waitFor();
  await inspect("planet-with-games");
  await page.locator("main").getByRole("link", { name: "Rust Synod", exact: true }).tap();
  await heading("Its games", 2).waitFor();
  await page.locator("main").getByRole("link", { name: "Ninth Cog Led by Bram for Rust Synod" }).tap();
  await heading("Holds 1 planet", 2).waitFor();
  await page.getByText("1 of 1").waitFor();
  await inspect("team-with-games");
  // It has games, so it stays and keeps its faction.
  assert.equal(await page.getByRole("button", { name: "Remove this team" }).count(), 0);
  await page.getByRole("link", { name: "Edit this team" }).tap();
  assert.ok(await page.getByLabel("Fights for").isDisabled());
  await page.goBack();

  await page.locator("main").getByRole("link", { name: "Ninth Cog beat The Lamplighters" }).tap();
  api["DELETE campaigns/war/battles/battle/confirmation"] = (response) => {
    serveCampaign(CAMPAIGN, null, [reported]);
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Take the confirmation back" }).tap();
  await page.getByText("Bram reported this. Is it right?").waitFor();
  assert.deepEqual(problems, []);
});

test("a report can be corrected and removed", async () => {
  serveCampaign(CAMPAIGN, null, [battle({ new_holder_id: null })]);
  await page.goto(`${address}/campaigns/war/games/battle`);
  await page.getByRole("link", { name: "Correct it" }).tap();
  await heading("Correct the result", 1).waitFor();
  assert.ok(await page.getByRole("radio", { name: "Ninth Cog" }).isChecked());
  assert.equal(await page.getByLabel("What will everyone remember?").inputValue(), "The lamps went out.\nNobody ran.");
  await page.getByRole("radio", { name: "Nobody, it was a draw" }).check();
  let sent;
  api["PUT campaigns/war/battles/battle"] = async (response, request) => {
    sent = await bodyOf(request);
    serveCampaign(CAMPAIGN, null, [battle({ outcome: "draw", new_holder_id: null, reported_by_id: "user" })]);
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Save the correction" }).tap();
  await heading("The Lamplighters and Ninth Cog drew", 1).waitFor();
  assert.equal(sent.outcome, "draw");
  assert.equal(sent.takes_planet, false);

  api["DELETE campaigns/war/battles/battle"] = (response) => {
    serveCampaign();
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Remove it" }).tap();
  await page.getByRole("button", { name: "Yes, remove it" }).tap();
  await heading("Games", 1).waitFor();
  await page.getByText("No game is recorded yet.").waitFor();
  await inspect("games-empty");
  await page.goto(`${address}/campaigns/war/games/battle`);
  await page.getByText("This campaign has no such game.").waitFor();
  assert.deepEqual(problems, []);
});

const OSK = { ...VESNA, id: "osk", team_id: "rust", name: "Osk", role: "" };
const fighter = (operative_id, changes) => ({ operative_id, kills: 0, fate: "standing", scar: "", ...changes });

test("a player writes down who fought, and the operatives remember it", async () => {
  const ilse = { ...VESNA, id: "ilse", name: "Ilse" };
  const operatives = [VESNA, ilse, OSK];
  const past = battle({ id: "past", ...CONFIRMED, new_holder_id: null, fighters: JSON.stringify([fighter("ilse", { fate: "fallen" })]) });
  serveCampaign(CAMPAIGN, PLAN, [past], MAP, undefined, operatives);
  await page.goto(`${address}/campaigns/war/record`);
  await page.getByRole("radio", { name: "Ninth Cog" }).check();
  await page.getByText("Write down who fought").tap();
  await page.getByRole("checkbox", { name: "Vesna" }).check();
  // Ilse fell in the game before.
  assert.equal(await page.getByRole("checkbox", { name: "Ilse" }).count(), 0);
  await page.getByLabel("Kills of Vesna").fill("2");
  await page.getByLabel("What became of Vesna").selectOption("Was taken out");
  await page.getByLabel("Scar or memory of Vesna").pressSequentially("Lost an eye");
  await page.getByRole("checkbox", { name: "Osk" }).check();
  await page.getByLabel("What became of Osk").selectOption("Fell, and will not return");
  await inspect("record-fighters");
  let sent;
  const fought = () => battle({ fighters: JSON.stringify(sent.fighters) });
  api["POST campaigns/war/battles"] = async (response, request) => {
    sent = await bodyOf(request);
    serveCampaign(CAMPAIGN, null, [fought(), past], MAP, undefined, operatives);
    send(response, 200, fought());
  };
  await page.getByRole("button", { name: "Record this game" }).tap();
  await heading("Who fought", 2).waitFor();
  assert.deepEqual(sent.fighters, [
    fighter("vesna", { kills: 2, fate: "taken_out", scar: "Lost an eye" }), fighter("osk", { fate: "fallen" }),
  ]);
  await inspect("fought");

  // A correction starts with what the report says.
  await page.getByRole("link", { name: "Correct it" }).tap();
  assert.equal(await page.getByLabel("Kills of Vesna").inputValue(), "2");
  assert.equal(await page.getByLabel("What became of Osk").evaluate((select) => select.selectedOptions[0].text), "Fell, and will not return");
  await page.goBack();
  await page.getByRole("link", { name: "Vesna 2 kills, taken out. Lost an eye" }).tap();
  // Nobody has confirmed it yet, but it names Vesna.
  await heading("Vesna", 1).waitFor();
  assert.equal(await heading("History", 2).count(), 0);
  assert.equal(await page.getByRole("button", { name: "Remove this operative" }).count(), 0);

  serveCampaign(CAMPAIGN, null, [{ ...fought(), ...CONFIRMED }, past], MAP, undefined, operatives);
  await page.reload();
  await heading("History", 2).waitFor();
  await heading("Scars and memories", 2).waitFor();
  await inspect("operative-history");
  await section("Teams").tap();
  await heading("In memory", 2).waitFor();
  await page.getByRole("link", { name: /^Osk Ninth Cog\. Fell at Vesper Hold, / }).waitFor();
  await inspect("memorial");
  await page.getByRole("link", { name: "The Lamplighters Lamp keepers" }).tap();
  await page.getByRole("link", { name: "Vesna Sniper, 1 game, 2 kills" }).waitFor();
  await page.getByRole("link", { name: /^Ilse Fell at/ }).waitFor();
  assert.deepEqual(problems, []);
});

test("a game from before there were kill teams names the factions, and asks for the teams when corrected", async () => {
  const before = { team_a_id: null, team_b_id: null };
  serveCampaign(CAMPAIGN, { ...PLAN, ...before }, [battle(before)]);
  await page.goto(`${address}/campaigns/war`);
  await heading("Lantern Host against Rust Synod", 1).waitFor();
  await page.locator("main").getByRole("link", { name: "Rust Synod beat Lantern Host" }).tap();
  await page.getByText("Rust Synod takes Vesper Hold.").waitFor();
  await page.getByRole("link", { name: "Correct it" }).tap();
  const button = page.getByRole("button", { name: "Save the correction" });
  assert.ok(await button.isDisabled());
  await page.getByRole("combobox", { name: "One side" }).selectOption("The Lamplighters");
  await page.getByRole("combobox", { name: "The other side" }).selectOption("Ninth Cog");
  await page.getByRole("checkbox", { name: "Ninth Cog now holds Vesper Hold" }).waitFor();
  assert.ok(await button.isEnabled());
  assert.deepEqual(problems, []);
});

test("the war so far is under the map, and on a phone on the overview", async () => {
  const battles = Array.from({ length: 7 }, (_, index) => battle({
    id: `battle-${index}`, ...CONFIRMED, outcome: ["side_a", "side_b", "draw"][index % 3], new_holder_id: null,
  }));
  const plan = { ...PLAN, planet_id: planetId("Hoarfall") };
  serveCampaign(CAMPAIGN, plan, [battle(), ...battles]);
  await page.goto(`${address}/campaigns/war`);
  await heading("The war so far", 2).waitFor();
  assert.equal(await page.locator(".war").getByRole("listitem").count(), 5);
  assert.ok(await page.locator(".time").isHidden());
  await page.setViewportSize(WIDE);
  await mapReady();
  await inspect("war");
  await page.setViewportSize(WIDE);
  const timeline = page.getByRole("region", { name: "The war so far" });
  assert.equal(await timeline.getByRole("listitem").count(), 6);
  assert.ok(await page.locator(".war").isHidden());
  // The oldest of the latest five comes first.
  await timeline.getByRole("link").first().click();
  await page.waitForURL("**/games/battle-4");
  assert.equal(await timeline.getByRole("link").first().getAttribute("aria-current"), "true");
  await page.setViewportSize(PHONE);
  await page.getByRole("link", { name: "Games", exact: true }).tap();
  await heading("Waiting to be confirmed", 2).waitFor();
  assert.equal(await page.locator("main").getByRole("listitem").count(), 8);
  await inspect("games");
  assert.deepEqual(problems, []);
});

test("what others did shows when a player comes back to the page", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/games`);
  await page.getByText("No game is recorded yet.").waitFor();
  serveCampaign(CAMPAIGN, null, [battle()]);
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange", { bubbles: true })));
  await heading("Waiting to be confirmed", 2).waitFor();
  assert.deepEqual(problems, []);
});

test("an address opens its screen, or says that there is none", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/settings`);
  await heading("Settings", 1).waitFor();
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
  await heading("Ember war", 1).waitFor();
  const names = ["Skip to content", "All campaigns", "Ember war", "Overview", "Map", "Games", "Planets", "Teams", "Settings", "Account"];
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
  await page.getByRole("link", { name: "All campaigns" }).tap();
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
  await page.getByRole("banner").getByText("Long war").waitFor();
  assert.deepEqual(sent, { name: "Long war", description: null });
  assert.deepEqual(problems, []);
});

test("the page says so if the app cannot start", async () => {
  await page.route("**/*.wasm", (route) => route.abort());
  await page.goto(address);
  await page.getByText("Mimir could not start.").waitFor();
});
