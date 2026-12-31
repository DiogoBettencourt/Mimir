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
/** What players did in the galaxy, without the games. */
let entries;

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
  api = { me: signedIn, "GET wars": (response) => send(response, 200, []) };
  problems = [];
  entries = [];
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
      .filter((element) => !element.matches(".choice input, .button input") && element.checkVisibility() && Math.min(element.offsetWidth, element.offsetHeight) < 44)
      .map(({ textContent }) => textContent),
  }));
  await page.setViewportSize(PHONE);
  assert.ok(!wide, `${name} is wider than a small phone`);
  assert.deepEqual(small, [], `${name} has things that are too small to tap`);
}

const LONG_WAR = { id: "long", name: "Long war", created_at: 1_798_000_000 };
const PLAYERS = [{ id: "user", name: "Ansel" }, { id: "other", name: "Bram" }];
const CAMPAIGN = {
  id: "war", war_id: "long", name: "Ember war", template: "conquest", description: "For the gate.", created_at: 1_798_000_000,
};
const FACTIONS = [["Ashen Concord", "#ff7a45", "flame"], ["Lantern Host", "#ffc04d", "lantern"], ["Rust Synod", "#ff4f6d", "cog"], ["Thornborn", "#8fdc4a", "thorns"]]
  .map(([name, colour, sign], index) => ({ id: `faction-${index}`, war_id: "long", name, colour, sign }));
const factionId = (name) => FACTIONS.find((faction) => faction.name === name).id;

// Where everyone starts, and the planet that most tests fight for.
const START = "DBBJ-009P-P00E";
const PLACE = `${START}.5`;
const PLANET = "Firstlight V";
const GALAXY = "/campaigns/war/galaxy";
const HOME = `${GALAXY}/${START}`;

const TEAM = {
  id: "lamps", war_id: "long", faction_id: factionId("Lantern Host"), owner_id: "user", name: "The Lamplighters",
  kind: "Lamp keepers", ktdash: "https://ktdash.app/rosters/abc", story: "They keep the lamps.", ships: "sail", created_at: 1_798_000_000,
};
const RIVALS = {
  ...TEAM, id: "rust", faction_id: factionId("Rust Synod"), owner_id: "other", name: "Ninth Cog", kind: "", ktdash: null, story: "", ships: "scrap",
};
const VESNA = {
  id: "vesna", war_id: "long", team_id: "lamps", name: "Vesna", nickname: "", role: "Sniper", story: "", created_at: 1_798_000_000,
};
const serveTeams = (teams, operatives = []) => serveCampaign({ teams, operatives });

/** A game as the galaxy counts it. */
const fight = ({ id, place, player_a_id, team_a_id, player_b_id, team_b_id, outcome }) => ({
  type: "fight", battle: id, place, winner: { side_a: 0, side_b: 1, draw: null }[outcome],
  sides: [{ player: player_a_id, team: team_a_id }, { player: player_b_id, team: team_b_id }],
});

/** Puts Wars into the stand-in, each with a campaign and those who joined it. */
function serveWars(...wars) {
  const all = wars.map(([war, campaign, joined]) => ({ war, players: PLAYERS, campaigns: [{ campaign, joined: joined.map(({ id }) => id) }] }));
  api["GET wars"] = (response) => send(response, 200, all);
  for (const one of all) {
    api[`GET wars/${one.war.id}`] = (response) => send(response, 200, one);
    api[`GET wars/${one.war.id}/invites`] ??= (response) => send(response, 200, []);
  }
}

/** Puts a campaign into the stand-in, with two kill teams unless told otherwise. */
function serveCampaign({ next_games = [], battles = [], teams = [TEAM, RIVALS], operatives = [], factions = FACTIONS, players = PLAYERS } = {}) {
  const details = { campaign: CAMPAIGN, players, war_players: PLAYERS, factions, teams, operatives, next_games, battles };
  serveWars([LONG_WAR, CAMPAIGN, players]);
  api["GET campaigns/war"] = (response) => send(response, 200, details);
  api["GET campaigns/war/lore"] ??= (response) => send(response, 200, []);
  api["GET campaigns/war/galaxy"] = (response) => {
    const counted = battles.filter((battle) => battle.confirmed_by_id).reverse();
    const fights = counted.map((battle) => ({ player: "user", at: battle.confirmed_at, deed: fight(battle) }));
    send(response, 200, [...entries, ...fights].map((entry, index) => ({ campaign: "war", ...entry, number: index + 1 })));
  };
  // Keeps what players do there, as the server does.
  api["POST campaigns/war/galaxy"] = async (response, request) => {
    const { known, deed } = await bodyOf(request);
    if (known !== entries.length) return send(response, 409, { code: "conflict", message: "Something else happened." });
    entries.push({ player: "user", at: 1_798_100_000 + known, deed });
    api[`DELETE campaigns/war/galaxy/${known + 1}`] = (response) => {
      entries.splice(known, 1);
      response.writeHead(204).end();
    };
    response.writeHead(204).end();
  };
}

/** The player takes a planet of the first system from nobody. */
const winAt = (planet) => entries.push({
  player: "other", at: 1_798_100_000, deed: fight(battle({ id: `won-${planet}`, place: `${START}.${planet}`, outcome: "side_a" })),
});

async function bodyOf(request) {
  let body = "";
  for await (const part of request) body += part;
  return JSON.parse(body);
}

/** Waits for the first page with a War on it. */
const first = () => page.locator(".front").getByRole("link", { name: "Open Long war" }).waitFor();

const section = (name) => page.getByRole("navigation").getByRole("link", { name, exact: true });

/** Opens what the menu under the name of the campaign leads to. */
async function choose(name) {
  await page.getByRole("banner").getByRole("button").tap();
  await page.getByRole("banner").getByRole("link", { name }).tap();
}

/** Chooses what to add to the chronicle. */
async function add(name) {
  await page.getByRole("button", { name: "Add", exact: true }).tap();
  await page.getByRole("link", { name }).tap();
}
const tab = (name) => page.locator(".tabs").getByRole("link", { name, exact: true });
/** Opens the three dots next to the title of a planet or a system. */
const moreAbout = () => page.getByRole("button", { name: /^More about this/ }).tap();
/** Opens the three dots next to the buttons of a page. */
const more = () => page.locator(".read").getByRole("button", { name: "More", exact: true }).tap();

test("the sections of a campaign", async () => {
  serveCampaign();
  await page.goto(address);
  await first();
  await inspect("wars");
  await page.getByRole("link", { name: "Open Long war" }).tap();
  await heading("Long war", 1).waitFor();
  await page.getByRole("link", { name: /^Ember war/ }).tap();
  await page.waitForURL("**/campaigns/war");
  await heading("Ember war", 1).waitFor();
  await inspect("start");
  for (const [name, path] of [["Chronicle", "/chronicle"], ["Teams", "/teams"], ["Galaxy", ""]]) {
    await section(name).tap();
    await page.waitForFunction((title) => document.title === title, `${name} · Ember war · Mimir`);
    assert.equal(new URL(page.url()).pathname, `/campaigns/war${path}`);
    assert.equal(await page.locator("nav [aria-current=page]").textContent(), name);
  }
  // The address that the galaxy had before.
  await page.goto(address + GALAXY);
  await page.waitForURL("**/campaigns/war");
  // Everything else is in the menu.
  for (const [name, title] of [[/^The War/, "Long war"], [/^Galaxy settings/, "Galaxy settings"], [/^Campaign settings/, "Settings"]]) {
    await choose(name);
    await heading(title, 1).waitFor();
    if (title === "Long war") await page.goBack();
  }
  await section("Galaxy").tap();
  const menu = page.getByRole("banner").getByRole("button", { name: "Ember war" });
  await menu.tap();
  await page.getByRole("link", { name: /^The War/ }).waitFor();
  await page.setViewportSize(PHONE);
  await inspect("menu");
  await page.keyboard.press("Escape");
  assert.equal(await menu.getAttribute("aria-expanded"), "false");
  await menu.tap();
  await heading("Ember war", 1).tap();
  assert.ok(await page.getByRole("link", { name: /^The War/ }).isHidden());
  // The sheets lead back to the campaign that they were opened from.
  api["GET sheets"] = (response) => send(response, 200, []);
  await choose("Stats and rules");
  await page.getByRole("link", { name: "Campaign", exact: true }).tap();
  await heading("Ember war", 1).waitFor();
  await choose("All Wars");
  await first();
  assert.deepEqual(problems, []);
});

const label = (text) => page.locator(".names .label", { hasText: text });

const stars = () => page.locator(".sky.galaxy.ready").waitFor({ timeout: 60_000 });
/** Waits for the planets in 3D. Generous, because CI computers draw without a graphics chip. */
const planets = () => page.locator(".sky.ready:not(.galaxy)").waitFor({ timeout: 60_000 });

/** How many different colours the middle of the view has, about. */
async function colours() {
  const { x, y, width, height } = await page.locator(".space").boundingBox();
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

/** Counts what the 3D view draws, from the next page that opens. */
const countDrawing = () => page.addInitScript(() => {
  window.drawn = 0;
  const { drawArrays } = WebGL2RenderingContext.prototype;
  WebGL2RenderingContext.prototype.drawArrays = function (...how) {
    window.drawn += 1;
    return drawArrays.apply(this, how);
  };
});

/** Waits until the 3D view draws again, however slow the computer is. */
async function viewMoves() {
  const before = await page.evaluate(() => window.drawn);
  await page.waitForFunction((before) => window.drawn > before, before);
}

/** How much the 3D view draws during the next twenty pictures of the browser. */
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

/** Waits for the planet behind the first page. */
const backdrop = () => page.locator(".backdrop.ready").waitFor({ timeout: 60_000 });

const kept = (name) => page.evaluate((name) => localStorage.getItem(name), name);

/** Waits for the picture of a planet that shows until the real one is drawn. */
const picture = (where, start) => page.waitForFunction(([where, start]) => {
  const image = document.querySelector(`${where} .backdrop img`);
  return image?.naturalWidth && image.getAttribute("src").startsWith(start);
}, [where, start]);

/** Adds a second War, whose campaign has these games. */
function serveSecond(details) {
  const war = { ...LONG_WAR, id: "frost", name: "Ice war" };
  const campaign = { ...CAMPAIGN, id: "ice", war_id: "frost", name: "First thaw", description: "" };
  const one = { players: PLAYERS, war_players: PLAYERS, factions: FACTIONS, teams: [TEAM, RIVALS], operatives: [], next_games: [], battles: [], ...details };
  serveWars([war, campaign, PLAYERS], [LONG_WAR, CAMPAIGN, PLAYERS]);
  api["GET campaigns/ice"] = (response) => send(response, 200, { campaign, ...one });
  api["GET campaigns/ice/galaxy"] = (response) => send(response, 200, []);
}

test("the first page leads with the next game, on its planet", async () => {
  await drawMap();
  serveCampaign({ next_games: [PLAN], battles: [battle(CONFIRMED)] });
  serveSecond({ battles: [battle({ ...CONFIRMED, place: `${START}.2`, outcome: "side_a" })] });
  await page.goto(address);
  // The War with a next game comes first, although the other one is newer.
  await heading("Ninth Cog against The Lamplighters", 1).waitFor();
  await page.getByText(`Next game, at ${PLANET} in Firstlight`).waitFor();
  await backdrop();
  assert.equal(await page.title(), "Wars · Mimir");
  await inspect("first-page");
  // Both sides have the ships of their kill teams.
  assert.match(await page.locator(".backdrop img").getAttribute("data-planet"), /Scrap.*Sail/);

  const other = page.getByRole("button", { name: /^Ice war/ });
  assert.match(await other.textContent(), /Latest game, at Firstlight II in Firstlight/);
  await other.tap();
  await heading("The Lamplighters beat Ninth Cog", 1).waitFor();
  assert.equal(await page.evaluate(() => document.activeElement.id), "content");
  await page.getByRole("button", { name: /^Long war/ }).waitFor();
  await page.getByRole("link", { name: "Open Ice war" }).waitFor();

  // Everything else is in the menu.
  await page.getByRole("banner").getByRole("button", { name: "Mimir" }).tap();
  for (const name of ["New War", "Join with a code", "Stats and rules", "Missions and terrain"]) {
    await page.getByRole("banner").getByRole("link", { name }).waitFor();
  }
  await inspect("first-page-menu");
  assert.deepEqual(problems, []);
});

test("the first page leads to a War whose campaign does not answer", async () => {
  serveCampaign();
  api["GET campaigns/war"] = (response) => response.writeHead(502).end();
  await page.goto(address);
  await first();
  await heading("Long war", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("the first page shows a picture where the planet cannot be drawn", async () => {
  await page.route("**/map3d_bg.wasm", (route) => route.abort());
  serveCampaign({ next_games: [PLAN] });
  await page.goto(address);
  await heading("Ninth Cog against The Lamplighters", 1).waitFor();
  await page.locator("#start").waitFor({ state: "detached" });
  await picture("body", "/pictures/");
  assert.equal(await page.locator(".backdrop.ready").count(), 0);
  await inspect("first-page-flat");
  assert.deepEqual(problems, []);
});

test("the first page shows at once, before the app has loaded", async () => {
  // Nobody has been here yet, so it is the sign-in screen, exactly as the app has it.
  api.me = signedOut;
  let load;
  const loads = new Promise((resolve) => { load = resolve; });
  await page.route("**/web-*_bg.wasm", async (route) => { await loads; await route.continue(); });
  const looks = () => page.evaluate(() => {
    const places = [...document.querySelectorAll(".entry *")].filter((one) => one.checkVisibility() && one.tagName !== "NOSCRIPT");
    return places.map((one) => `${one.tagName} ${one.textContent.replace(/\s+/g, "")} ${JSON.stringify(one.getBoundingClientRect())}`);
  });
  await page.goto(address, { waitUntil: "commit" });
  await picture("#start", "/pictures/sign-in.webp");
  await page.evaluate(() => document.fonts.ready);
  await page.getByText("I have an invite code").tap();
  await page.getByLabel("Invite code").fill("abcd");
  const before = await looks();
  await inspect("first-page-before-app");
  load();
  await page.locator("#start").waitFor({ state: "detached" });
  assert.equal(await page.getByLabel("Invite code").inputValue(), "abcd");
  assert.deepEqual(await looks(), before);
  assert.deepEqual(problems, []);
});

test("the first page is as on the last visit until the app has loaded", async () => {
  await drawMap();
  serveCampaign({ next_games: [PLAN] });
  serveSecond({ battles: [battle({ ...CONFIRMED, place: `${START}.2`, outcome: "side_a" })] });
  await page.goto(address);
  await backdrop();
  await picture("body", "/pictures/");
  await page.waitForFunction(() => localStorage.getItem("planet"));

  let answer;
  const answered = new Promise((resolve) => { answer = resolve; });
  api.me = async (response) => { await answered; signedIn(response); };
  await page.reload();
  await picture("#start", "data:");
  await heading("Ninth Cog against The Lamplighters", 1).waitFor();
  await inspect("first-page-again");
  // What the player presses meanwhile happens as soon as it can.
  await page.getByRole("button", { name: /^Ice war/ }).tap();
  answer();
  await heading("The Lamplighters beat Ninth Cog", 1).waitFor();
  assert.equal(await page.locator("#start").count(), 0);

  // The next game may be on another planet by now.
  serveCampaign({ next_games: [{ ...PLAN, place: `${START}.2` }] });
  await page.reload();
  await page.locator("#start").waitFor({ state: "detached" });
  await picture("body", "/pictures/");
  await backdrop();
  assert.deepEqual(problems, []);
});

test("the first page forgets a player who signs out", async () => {
  serveCampaign({ next_games: [PLAN] });
  await page.goto(address);
  await heading("Ninth Cog against The Lamplighters", 1).waitFor();
  await page.waitForFunction(() => localStorage.getItem("first-page"));
  // The session may also have ended by itself.
  api.me = signedOut;
  await page.reload();
  await page.locator("#start").waitFor({ state: "detached" });
  await heading("Mimir", 1).waitFor();
  assert.equal(await kept("first-page"), null);
  assert.deepEqual(problems, []);
});

test("the planet of the first page rests once a player goes on", async () => {
  await drawMap();
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await countDrawing();
  serveCampaign({ next_games: [PLAN] });
  await page.goto(address);
  await backdrop();
  await viewMoves();
  await page.getByRole("link", { name: "Account" }).tap();
  await heading("Account", 1).waitFor();
  assert.equal(await drawnMeanwhile(), 0, "the planet moves while nobody sees it");
  assert.deepEqual(problems, []);
});

test("on a phone, the galaxy only runs where it can be seen", async () => {
  await drawMap();
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await countDrawing();
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await stars();
  await viewMoves();
  await section("Chronicle").tap();
  await heading("Chronicle", 1).waitFor();
  assert.ok(await page.locator(".space").isHidden());
  assert.equal(await drawnMeanwhile(), 0, "the view runs while nobody sees it");
  await page.goto(`${address}/campaigns/war/teams`);
  await heading("Kill teams", 1).waitFor();
  assert.equal(await page.locator("canvas").count(), 0);
  await page.goto(`${address}${HOME}.5`);
  await planets();
  await viewMoves();
  assert.ok(await colours() > 60, "the planet cannot be seen");
  await choose(/^Campaign settings/);
  await heading("Settings", 1).waitFor();
  assert.ok(await page.locator(".space").isHidden());
  assert.equal(await drawnMeanwhile(), 0, "the view runs while nobody sees it");

  // Next to every page on a wide screen, also when the window changes its size.
  await page.setViewportSize(WIDE);
  await stars();
  assert.ok(await page.locator(".space").isVisible());
  assert.deepEqual(problems, []);
});

test("the galaxy comes back after leaving the campaign", async () => {
  serveCampaign();
  await page.goto(address + GALAXY);
  for (let visit = 0; visit < 3; visit++) {
    if (visit > 0) await section("Galaxy").tap();
    await stars();
    await choose("All Wars");
    await first();
    assert.equal(await page.locator(".sky canvas").count(), 0);
    await page.getByRole("link", { name: "Go to the campaign" }).tap();
  }
  assert.deepEqual(problems, []);
});

test("the view leaves room for the page below it on small screens", async () => {
  serveCampaign({ battles: [battle(CONFIRMED)] });
  for (const path of ["/campaigns/war", `${HOME}.5`, "/campaigns/war/games/battle"]) {
    await page.goto(address + path);
    await (path === "/campaigns/war" ? stars() : planets());
    for (const size of [PHONE, { width: 320, height: 568 }, { width: 740, height: 360 }]) {
      await page.setViewportSize(size);
      const { height } = await page.locator(".space").boundingBox();
      const room = size.height - height - 66;
      assert.ok(size.width > size.height || room > 100, "the page below the view cannot be seen");
    }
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
  ["when the galaxy does not load", () => page.route("**/galaxy_bg.wasm", (route) => route.abort())],
]) {
  test(`lists lead to every place ${reason}`, async () => {
    serveCampaign();
    await prevent();
    await page.goto(address + GALAXY);
    await page.getByText("This device cannot show them in 3D").waitFor();
    assert.ok(await page.locator(".space").isHidden());
    assert.equal(await page.getByRole("button", { name: "The whole galaxy" }).count(), 0);
    await heading("Famous systems", 2).waitFor();
    await inspect("flat");
    await page.setViewportSize(PHONE);
    await page.locator(".read .row", { hasText: "Everyone starts here" }).tap();
    await heading("Firstlight", 1).waitFor();
    await page.locator(".read").getByRole("link", { name: PLANET }).tap();
    await heading(PLANET, 1).waitFor();
    await page.getByRole("link", { name: "Plan a game here" }).tap();
    assert.equal(await page.getByLabel("Planet", { exact: true }).inputValue(), PLACE);
    // A wide screen says why there is nothing next to the page.
    await page.setViewportSize(WIDE);
    await page.getByText("This device cannot show the galaxy in 3D").waitFor();
    assert.deepEqual(problems, []);
  });
}

const PLAN = {
  id: "game", war_id: "long", campaign_id: "war", place: PLACE, player_a_id: "other", team_a_id: "rust", player_b_id: "user", team_b_id: "lamps",
};

test("two players plan their next game, see it in the galaxy, and call it off", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Plan the next game" }).tap();
  await heading("Next game", 1).waitFor();
  await inspect("plan");
  const button = page.getByRole("button", { name: "Plan this game" });
  // The player's own team, and the only one of someone else.
  assert.equal(await page.getByLabel("One side").inputValue(), "lamps");
  assert.equal(await page.getByLabel("The other side").inputValue(), "rust");
  assert.ok(await button.isDisabled());
  await page.getByLabel("Planet", { exact: true }).selectOption(PLANET);
  await page.getByLabel("The other side").selectOption("lamps");
  await page.getByRole("alert").getByText("A game is between two different players.").waitFor();
  assert.ok(await button.isDisabled());
  await page.getByLabel("The other side").selectOption("rust");
  api["PUT campaigns/war/next-games"] = (response) => response.writeHead(502).end();
  await button.tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();

  let sent;
  api["PUT campaigns/war/next-games"] = async (response, request) => {
    sent = await bodyOf(request);
    serveCampaign({ next_games: [PLAN] });
    response.writeHead(204).end();
  };
  await button.tap();
  await heading("Ninth Cog against The Lamplighters", 1).waitFor();
  assert.deepEqual(sent, { place: PLACE, team_a_id: "lamps", team_b_id: "rust" });
  await inspect("next-game");
  await more();
  await page.getByRole("link", { name: "Change the plan" }).tap();
  await page.getByText(`These two players plan to fight at ${PLANET}.`).waitFor();
  assert.equal(await page.getByLabel("Planet", { exact: true }).inputValue(), PLACE);
  await section("Galaxy").tap();
  await page.locator("main").getByRole("link", { name: PLANET }).first().tap();
  await planets();
  await label(PLANET).getByText("Next game").waitFor({ state: "attached" });
  await heading("Ninth Cog against The Lamplighters", 2).waitFor();
  // Only that game counts now.
  assert.equal(await page.getByRole("link", { name: "Plan a game here" }).count(), 0);
  assert.equal(await page.getByRole("button", { name: /^More about/ }).count(), 0);
  await inspect("next-game-planet");

  await section("Galaxy").tap();
  api["DELETE campaigns/war/next-games/game"] = (response) => response.writeHead(204).end();
  await more();
  await page.getByRole("button", { name: "Call it off" }).tap();
  await heading("Ember war", 1).waitFor();
  assert.equal(await page.getByText(/^Next game, at/).count(), 0);
  assert.deepEqual(problems, []);
});

test("everyone sees who holds how much, and where a player is", async () => {
  winAt(1);
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  const held = page.locator(".holders");
  await held.locator(".power i").waitFor();
  const bram = held.getByRole("button", { name: /^Bram/ });
  assert.equal(await bram.getAttribute("aria-expanded"), "false");
  await bram.tap();
  await held.getByRole("link", { name: "Firstlight" }).waitFor();
  await inspect("holders");
  await bram.tap();
  assert.equal(await held.getByRole("link").count(), 0);
  assert.deepEqual(problems, []);
});

test("the player with fewer planets chooses where to fight", async () => {
  winAt(1);
  serveCampaign();
  await page.goto(`${address}/campaigns/war/next-game?place=${PLACE}`);
  await page.getByRole("alert").getByText("The player with fewer planets chooses").waitFor();
  assert.ok(await page.getByRole("button", { name: "Plan this game" }).isDisabled());
  await page.getByText("Bram chooses where you fight, with fewer planets than you.").waitFor();
  assert.deepEqual(problems, []);
});

test("a player adds a kill team, which has a page", async () => {
  serveTeams([]);
  await page.goto(`${address}/campaigns/war/record`);
  await page.getByText("A game is between kill teams of two players.").waitFor();
  await section("Galaxy").tap();
  await page.getByRole("link", { name: "Add a kill team" }).waitFor();
  await inspect("start-new");
  await section("Teams").tap();
  await page.getByText("Nobody has added a kill team yet.").waitFor();
  await inspect("teams-empty");
  await page.getByRole("link", { name: "Add a kill team" }).tap();
  await page.getByLabel("Name", { exact: true }).fill("The Lamplighters");
  await page.getByLabel("Fights for").selectOption("Lantern Host");
  // The player who adds it, unless they say otherwise.
  assert.equal(await page.getByLabel("Led by").inputValue(), "user");
  await page.getByLabel("What is it on the tabletop?").fill("Lamp keepers");
  assert.equal(await page.getByLabel("Its ships").inputValue(), "cathedral");
  await page.getByLabel("Its ships").selectOption(TEAM.ships);
  await page.getByText("Link its roster in KTDash").tap();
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
    name: "The Lamplighters", faction_id: TEAM.faction_id, owner_id: "user", kind: "Lamp keepers", ktdash: TEAM.ktdash, story: "", ships: "sail",
  });
  await moreAbout();
  const roster = page.getByRole("link", { name: "Roster in KTDash" });
  assert.equal(await roster.getAttribute("href"), TEAM.ktdash);
  await page.locator("main").getByRole("link", { name: "Lantern Host" }).tap();
  await heading("Its kill teams", 2).waitFor();
  await section("Galaxy").tap();
  await heading("Ember war", 1).waitFor();
  assert.equal(await page.getByRole("link", { name: /Add .* kill team/ }).count(), 0);
  await section("Teams").tap();
  await page.getByText("Led by Bram for Rust Synod").waitFor();
  await inspect("teams");
  assert.deepEqual(problems, []);
});

test("a player adds a faction, changes it and removes it", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/settings`);
  await heading("Factions", 2).waitFor();
  await inspect("settings-with-factions");
  await page.getByRole("link", { name: "Add a faction" }).tap();
  await heading("Add a faction", 1).waitFor();
  // It starts with a sign that no other faction has.
  assert.ok(await page.getByRole("radio", { name: "Moon" }).isChecked());
  await page.getByLabel("Name").fill("Pale Choir");
  await page.getByRole("radio", { name: "Eye" }).tap();
  await page.getByLabel("Colour").fill("#201010");
  await inspect("add-faction");
  const sent = [];
  let factions = FACTIONS;
  const choir = { id: "choir", war_id: "long", name: "Pale Choir", colour: "#c9a0ff", sign: "eye" };
  api["POST campaigns/war/factions"] = async (response, request) => {
    sent.push(await bodyOf(request));
    factions = [...FACTIONS, choir];
    serveCampaign({ factions });
    send(response, 200, choir);
  };
  await page.getByRole("button", { name: "Add this faction" }).tap();
  await page.getByRole("alert").getByText("too dark to see").waitFor();
  assert.deepEqual(sent, []);
  await page.getByLabel("Colour").fill("#c9a0ff");
  await page.getByRole("button", { name: "Add this faction" }).tap();
  await heading("Pale Choir", 1).waitFor();
  assert.deepEqual(sent, [{ name: "Pale Choir", colour: "#c9a0ff", sign: "eye", icon: null }]);

  await moreAbout();
  await page.getByRole("link", { name: "Edit this faction" }).tap();
  await heading("Edit the faction", 1).waitFor();
  assert.ok(await page.getByRole("radio", { name: "Eye" }).isChecked());
  await page.getByLabel("Name").fill("Loud Choir");
  api["PUT campaigns/war/factions/choir"] = async (response, request) => {
    sent.push(await bodyOf(request));
    factions = [...FACTIONS, { ...choir, name: "Loud Choir" }];
    serveCampaign({ factions });
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Save" }).tap();
  await heading("Loud Choir", 1).waitFor();
  assert.equal(sent[1].name, "Loud Choir");

  await moreAbout();
  await page.getByRole("link", { name: "Edit this faction" }).tap();
  // The page of a relic only tells the server who held it.
  const held = { code: "conflict", message: "The story “The Cold Lamp” names this faction." };
  api["DELETE campaigns/war/factions/choir"] = (response) => send(response, 409, held);
  await page.getByRole("button", { name: "Remove this faction" }).tap();
  await page.getByRole("button", { name: "Yes, remove it" }).tap();
  await page.getByRole("alert").getByText(held.message).waitFor();
  api["DELETE campaigns/war/factions/choir"] = (response) => { serveCampaign(); response.writeHead(204).end(); };
  await page.getByRole("button", { name: "Yes, remove it" }).tap();
  await heading("Settings", 1).waitFor();
  await page.getByRole("link", { name: /^Thornborn/ }).waitFor();
  assert.equal(await page.getByText("Loud Choir").count(), 0);

  // A kill team fights for this one.
  await page.getByRole("link", { name: /^Rust Synod/ }).tap();
  await moreAbout();
  await page.getByRole("link", { name: "Edit this faction" }).tap();
  await page.getByText("You can remove this faction once no kill team fights for it.").waitFor();
  assert.equal(await page.getByRole("button", { name: "Remove this faction" }).count(), 0);
  await inspect("edit-faction");
  assert.deepEqual(problems, []);
});

test("a player fills a kill team with operatives, and writes about them", async () => {
  serveTeams([TEAM]);
  await page.goto(`${address}/campaigns/war/teams/lamps`);
  await page.getByText("Lamp keepers, led by Ansel.").waitFor();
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
  await choose("Stats and rules");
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
  await tab("Rules").tap();
  await inspect("team-without-rules");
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
  await tab("Operatives").tap();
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

/** A game on a planet that nobody held, as Bram reported it. */
const battle = (changes) => ({
  id: "battle", war_id: "long", campaign_id: "war", place: PLACE, player_a_id: "user", team_a_id: "lamps", player_b_id: "other", team_b_id: "rust",
  outcome: "side_b", story: "The lamps went out.\nNobody ran.", fighters: null,
  reported_by_id: "other", reported_at: 1_798_400_000, confirmed_by_id: null, confirmed_at: null, mission_name: null, ...changes,
});
const CONFIRMED = { confirmed_by_id: "user", confirmed_at: 1_798_400_100 };

test("a player records the planned game, which ends the plan", async () => {
  winAt(5);
  serveCampaign({ next_games: [PLAN] });
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Record the result" }).tap();
  await heading("Record a game", 1).waitFor();
  assert.equal(await page.getByLabel("Planet", { exact: true }).inputValue(), PLACE);
  await page.getByText("It also ends what these two players had planned.").waitFor();
  await page.getByText(`You hold ${PLANET}. It takes 2 wins in a row there to take it from you.`).waitFor();
  await page.getByRole("radio", { name: "The Lamplighters" }).check();
  await page.getByText(`You still hold ${PLANET}.`).waitFor();
  await page.getByRole("radio", { name: "Nobody, it was a draw" }).check();
  await page.getByText("A draw changes nothing.").waitFor();
  await page.getByRole("radio", { name: "Ninth Cog" }).check();
  await page.getByText(`You still hold ${PLANET}. Bram needs 1 more win to take it.`).waitFor();
  await page.getByLabel("What will everyone remember?").fill("The lamps went out.");
  await inspect("record");

  const button = page.getByRole("button", { name: "Record this game" });
  api["POST campaigns/war/battles"] = (response) => response.writeHead(502).end();
  await button.tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();
  let sent;
  api["POST campaigns/war/battles"] = async (response, request) => {
    sent = await bodyOf(request);
    const mine = battle({ reported_by_id: "user" });
    api["GET campaigns/war"] = (response) => response.writeHead(502).end();
    send(response, 200, mine);
  };
  await button.tap();
  // It is saved, but the campaign did not load. Another try must not record it twice.
  await page.waitForFunction(() => document.querySelector("form .wrong") && !document.querySelector("form .main").disabled);
  let again = 0;
  api["POST campaigns/war/battles"] = (response) => { again += 1; response.writeHead(502).end(); };
  api["PUT campaigns/war/battles/battle"] = (response) => {
    serveCampaign({ battles: [battle({ reported_by_id: "user" })] });
    response.writeHead(204).end();
  };
  await button.tap();
  await page.getByText("This counts once another player confirms it.").waitFor();
  assert.equal(again, 0);
  assert.deepEqual(sent, {
    place: PLACE, team_a_id: "rust", team_b_id: "lamps", outcome: "side_a", story: "The lamps went out.", fighters: [], has_mission: true,
  });
  assert.equal(await page.getByRole("button", { name: "Confirm the result" }).count(), 0);
  await inspect("reported");
  await section("Galaxy").tap();
  await heading("Ember war", 1).waitFor();
  await section("Chronicle").tap();
  await heading("Waiting to be confirmed", 2).waitFor();
  await section("Galaxy").tap();
  await heading("Ember war", 1).waitFor();
  // Only the others are asked about it.
  assert.equal(await page.locator(".asked").count(), 0);
  assert.equal(await page.getByRole("link", { name: "Record the result" }).count(), 0);
  assert.deepEqual(problems, []);
});

test("another player confirms a result, and the planet changes hands", async () => {
  const reported = battle();
  serveCampaign({ battles: [reported] });
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Did Ninth Cog beat The Lamplighters?" }).waitFor();
  await inspect("asked");
  await page.getByRole("link", { name: "Did Ninth Cog beat The Lamplighters?" }).tap();
  await page.getByText("Bram reported this. Is it right?").waitFor();
  await page.getByText(`Bram takes ${PLANET}.`).waitFor();
  await inspect("confirm");
  const button = page.getByRole("button", { name: "Confirm the result" });
  const corrected = { code: "conflict", message: "This report was corrected in the meantime. Look at it again." };
  api["PUT campaigns/war/battles/battle/confirmation"] = (response) => send(response, 409, corrected);
  await button.tap();
  await page.getByRole("alert").getByText(corrected.message).waitFor();

  let seen;
  api["PUT campaigns/war/battles/battle/confirmation"] = async (response, request) => {
    seen = await bodyOf(request);
    serveCampaign({ battles: [battle(CONFIRMED)] });
    response.writeHead(204).end();
  };
  await button.tap();
  await page.getByText(`Bram took ${PLANET}.`).waitFor();
  assert.deepEqual(seen, reported);
  await inspect("confirmed");
  await page.locator("main").getByRole("link", { name: PLANET }).tap();
  await page.getByText(`Bram holds ${PLANET}.`).waitFor();
  await heading("What happened here", 2).waitFor();
  await page.getByText("Bram took it").waitFor();
  await inspect("planet-with-games");
  await page.locator("main").getByRole("link", { name: "Ninth Cog", exact: true }).tap();
  await page.getByText(`1 of 1 game won. Guards ${PLANET}.`).waitFor();
  await tab("History").tap();
  await heading("Guards 1 planet", 2).waitFor();
  await page.getByText("Bram took it").waitFor();
  await inspect("team-with-games");
  // It has games, so it stays.
  assert.equal(await page.getByRole("button", { name: "Remove this team" }).count(), 0);
  await page.locator("main").getByRole("link", { name: "Rust Synod", exact: true }).tap();
  await heading("Its games", 2).waitFor();
  await inspect("faction");

  await page.locator("main").getByRole("link", { name: "Ninth Cog beat The Lamplighters" }).tap();
  api["DELETE campaigns/war/battles/battle/confirmation"] = (response) => {
    serveCampaign({ battles: [reported] });
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Take the confirmation back" }).tap();
  await page.getByText("Bram reported this. Is it right?").waitFor();
  assert.deepEqual(problems, []);
});

test("a report can be corrected and removed", async () => {
  serveCampaign({ battles: [battle()] });
  await page.goto(`${address}/campaigns/war/games/battle`);
  await page.getByRole("link", { name: "Correct it" }).tap();
  await heading("Correct the result", 1).waitFor();
  assert.ok(await page.getByRole("radio", { name: "Ninth Cog" }).isChecked());
  assert.equal(await page.getByLabel("What will everyone remember?").inputValue(), "The lamps went out.\nNobody ran.");
  await page.getByRole("radio", { name: "Nobody, it was a draw" }).check();
  let sent;
  api["PUT campaigns/war/battles/battle"] = async (response, request) => {
    sent = await bodyOf(request);
    serveCampaign({ battles: [battle({ outcome: "draw", reported_by_id: "user" })] });
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Save the correction" }).tap();
  await heading("The Lamplighters and Ninth Cog drew", 1).waitFor();
  assert.equal(sent.outcome, "draw");

  api["DELETE campaigns/war/battles/battle"] = (response) => {
    serveCampaign();
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Remove it" }).tap();
  await page.getByRole("button", { name: "Yes, remove it" }).tap();
  await heading("Chronicle", 1).waitFor();
  await page.getByText("Nothing has happened yet.").waitFor();
  await inspect("chronicle-empty");
  await page.goto(`${address}/campaigns/war/games/battle`);
  await page.getByText("This campaign has no such game.").waitFor();
  assert.deepEqual(problems, []);
});

const OSK = { ...VESNA, id: "osk", team_id: "rust", name: "Osk", role: "" };
const fighter = (operative_id, changes) => ({ operative_id, kills: 0, fate: "standing", scar: "", ...changes });

test("a player writes down who fought, and the operatives remember it", async () => {
  const ilse = { ...VESNA, id: "ilse", name: "Ilse" };
  const operatives = [VESNA, ilse, OSK];
  const past = battle({ id: "past", ...CONFIRMED, fighters: JSON.stringify([fighter("ilse", { fate: "fallen" })]) });
  serveCampaign({ battles: [past], operatives });
  await page.goto(`${address}/campaigns/war/record?place=${PLACE}`);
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
    serveCampaign({ battles: [fought(), past], operatives });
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

  serveCampaign({ battles: [{ ...fought(), ...CONFIRMED }, past], operatives });
  await page.reload();
  await heading("History", 2).waitFor();
  await heading("Scars and memories", 2).waitFor();
  await inspect("operative-history");
  await section("Teams").tap();
  await heading("In memory", 2).waitFor();
  await page.getByRole("link", { name: /^Osk Ninth Cog\. Fell at Firstlight V, / }).waitFor();
  await inspect("memorial");
  await page.getByRole("link", { name: "The Lamplighters Lamp keepers" }).tap();
  await page.getByRole("link", { name: "Vesna Sniper, 1 game, 2 kills" }).waitFor();
  await page.getByRole("link", { name: /^Ilse Fell at/ }).waitFor();
  assert.deepEqual(problems, []);
});

test("the war so far is under the galaxy, and on a phone below what comes next", async () => {
  const battles = Array.from({ length: 7 }, (_, index) => battle({
    id: `battle-${index}`, ...CONFIRMED, outcome: ["side_a", "side_b", "draw"][index % 3],
  }));
  serveCampaign({ next_games: [PLAN], battles: [battle(), ...battles] });
  await page.goto(`${address}/campaigns/war`);
  await heading("The war so far", 2).waitFor();
  assert.equal(await page.locator(".war").getByRole("listitem").count(), 1);
  await page.locator(".war").getByRole("link", { name: "Replay the war" }).waitFor();
  assert.ok(await page.locator(".time").isHidden());
  await page.setViewportSize(WIDE);
  await stars();
  await inspect("war");
  await page.setViewportSize(WIDE);
  const timeline = page.getByRole("region", { name: "The war so far" });
  assert.equal(await timeline.getByRole("listitem").count(), 6);
  assert.ok(await page.locator(".war").isHidden());
  await timeline.getByRole("link", { name: "Replay the war" }).waitFor();
  // The oldest of the latest five comes first.
  await timeline.getByRole("link").first().click();
  await page.waitForURL("**/games/battle-4");
  assert.equal(await timeline.getByRole("link").first().getAttribute("aria-current"), "true");
  await page.setViewportSize(PHONE);
  await section("Chronicle").tap();
  await page.getByRole("link", { name: "Did Ninth Cog beat The Lamplighters?" }).waitFor();
  assert.equal(await page.locator(".chronicle").getByRole("listitem").count(), 7);
  assert.deepEqual(problems, []);
});

test("what others did shows when a player comes back to the page", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/chronicle`);
  await page.getByText("Nothing has happened yet.").waitFor();
  serveCampaign({ battles: [battle()] });
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange", { bubbles: true })));
  await page.getByRole("link", { name: "Did Ninth Cog beat The Lamplighters?" }).waitFor();
  assert.deepEqual(problems, []);
});

test("an address opens its screen, or says that there is none", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/settings`);
  await heading("Settings", 1).waitFor();
  await page.goto(`${address}/nothing/here`);
  await heading("Not found", 1).waitFor();
  await inspect("not-found");
  await page.getByRole("link", { name: "Go to your Wars" }).tap();
  await first();
  assert.deepEqual(problems, []);
});

test("a screen shows that it is loading, what went wrong, and tries again", async () => {
  let answer;
  const asked = new Promise((resolve) => { api["GET wars"] = (response) => { answer = response; resolve(); }; });
  // As for someone who comes back from Discord, whose page is not known yet.
  await page.addInitScript(() => { localStorage.setItem("first-page", ""); });
  await page.goto(address);
  await page.locator("#start").getByText("Loading your Wars").waitFor();
  await asked;
  await inspect("loading");

  answer.writeHead(500, JSON_TYPE).end('{"code":"internal","message":"The cogitator is on fire."}');
  await page.getByRole("alert").getByText("The cogitator is on fire.").waitFor();
  await inspect("error");

  // As from a proxy that cannot reach the server.
  api["GET wars"] = (response) => response.writeHead(502).end("Bad gateway");
  await page.getByRole("button", { name: "Try again" }).tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();

  serveCampaign();
  await page.getByRole("button", { name: "Try again" }).tap();
  await first();
  assert.deepEqual(problems, []);
});

test("the keyboard reaches everything, with a visible focus", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await heading("Ember war", 1).waitFor();
  const names = ["Skip to content", "Ember war", "Galaxy", "Chronicle", "Teams", "Account"];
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
  await drawMap();
  await page.goto(`${address}/codex`);
  await heading("Mimir", 1).waitFor();
  await backdrop();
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
  await heading("Wars", 1).waitFor();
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

test("the sign-in address leads a player with an account to the Wars", async () => {
  await page.goto(`${address}/sign-in`);
  await heading("Wars", 1).waitFor();
  assert.equal(new URL(page.url()).pathname, "/");
});

test("a fault while loading the account is not taken for signed out", async () => {
  api.me = (response) => send(response, 500, { code: "internal", message: "It broke." });
  await page.goto(address);
  await page.getByRole("alert").getByText("It broke.").waitFor();
  await inspect("account-error");
  api.me = signedIn;
  await page.getByRole("button", { name: "Try again" }).tap();
  await heading("Wars", 1).waitFor();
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
  api["GET wars/long/invites"] = (response) => send(response, 200, open);
  api["POST wars/long/invites"] = (response) => response.writeHead(502).end();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  // The address that they had before.
  await page.goto(`${address}/campaigns/war/players`);
  await page.waitForURL("**/wars/long");
  await page.getByText("Bram", { exact: true }).waitFor();
  await page.getByRole("button", { name: "Create a code" }).tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();

  api["POST wars/long/invites"] = (response) => {
    open = [{ id: "one", hint: "A1B2", created_by: "Ansel", expires_at }];
    send(response, 200, { code, expires_at });
  };
  await page.getByRole("button", { name: "Create a code" }).tap();
  await page.getByText(code).waitFor();
  await page.getByText("From Ansel, 29 days left").waitFor();
  await inspect("war");
  await page.getByRole("button", { name: "Copy" }).tap();
  await page.getByText("Copied.").waitFor();
  assert.equal(await page.evaluate(() => navigator.clipboard.readText()), code);

  const gone = { code: "not_found", message: "This code is already used or cancelled." };
  api["DELETE wars/long/invites/one"] = (response) => send(response, 404, gone);
  const cancel = page.getByRole("button", { name: "Cancel the code A1B2" });
  await cancel.tap();
  await page.getByRole("alert").getByText(gone.message).waitFor();
  api["DELETE wars/long/invites/one"] = (response) => {
    open = [];
    response.writeHead(204).end();
  };
  await cancel.tap();
  await cancel.waitFor({ state: "detached" });
  assert.deepEqual(problems, []);
});

test("a player starts a War and sees what is in it", async () => {
  await page.goto(address);
  await page.getByText("You are not in a War yet.").waitFor();
  await inspect("wars-empty");
  await page.getByRole("link", { name: "New War" }).tap();
  await heading("New War", 1).waitFor();
  await inspect("new-war");
  await page.getByLabel("Name of the War").fill("Long war");
  await page.getByLabel("Name of its first campaign").fill("Ember war");
  await page.getByLabel("Description").fill("For the gate.");
  api["POST wars"] = (response) => send(response, 400, { code: "invalid", message: "Not that name." });
  const button = page.getByRole("button", { name: "Start the War" });
  await button.tap();
  await page.getByRole("alert").getByText("Not that name.").waitFor();

  let sent;
  api["POST wars"] = async (response, request) => {
    sent = await bodyOf(request);
    serveCampaign();
    send(response, 200, CAMPAIGN);
  };
  await button.tap();
  await page.waitForURL("**/wars/long");
  assert.deepEqual(sent, { name: "Long war", campaign: { name: "Ember war", description: "For the gate." } });
  await page.getByRole("link", { name: /^Ember war/ }).tap();
  await page.getByText("For the gate.").waitFor();
  await choose("All Wars");
  await first();
  assert.deepEqual(problems, []);
});

test("a player joins a War with a code, and its campaign with one tap", async () => {
  const refused = { code: "not_found", message: "This invite code does not work." };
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
    serveCampaign({ players: [PLAYERS[1]] });
    send(response, 200, { war_id: "long" });
  };
  await button.tap();
  await heading("Long war", 1).waitFor();
  await inspect("war-to-join");
  const join = page.getByRole("button", { name: "Join Ember war" });
  api["POST campaigns/war/join"] = (response) => response.writeHead(502).end();
  await join.tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();
  api["POST campaigns/war/join"] = (response) => {
    serveCampaign();
    response.writeHead(204).end();
  };
  await join.tap();
  await page.waitForURL("**/campaigns/war");
  await heading("Ember war", 1).waitFor();
  assert.equal(await page.getByText("You are only looking at this campaign.").count(), 0);
  assert.deepEqual(problems, []);
});

test("whoever has not joined a campaign looks at it, and can join it there", async () => {
  serveCampaign({ players: [PLAYERS[1]], battles: [battle()] });
  await page.goto(`${address}/campaigns/war`);
  await page.getByText("You are only looking at this campaign.").waitFor();
  await inspect("looking");
  // Nothing to press that the server would refuse.
  await page.goto(`${address}/campaigns/war/games/battle`);
  await page.getByText("Bram reported this. Is it right?").waitFor();
  assert.ok(await page.getByRole("button", { name: "Confirm the result" }).isHidden());
  // A form comes once they joined.
  await page.goto(`${address}/campaigns/war/edit-team`);
  await heading("Join the campaign", 1).waitFor();
  await inspect("join-campaign");
  api["POST campaigns/war/join"] = (response) => {
    serveCampaign();
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Join the campaign" }).tap();
  await heading("Add a kill team", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("a player changes the name of a War", async () => {
  serveCampaign();
  await page.goto(`${address}/wars/long`);
  await page.getByLabel("Name of the War").fill(" Longer war ");
  let sent;
  api["PATCH wars/long"] = async (response, request) => {
    sent = await bodyOf(request);
    response.writeHead(204).end();
  };
  await page.getByRole("button", { name: "Save" }).tap();
  await page.getByText("Saved.").waitFor();
  await heading("Longer war", 1).waitFor();
  assert.equal(await page.title(), "Longer war · Mimir");
  assert.deepEqual(sent, { name: "Longer war" });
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

/** Puts stories into the stand-in, which saves them as the server does. */
function serveLore(entries) {
  const sent = [];
  const text = (links) => (links?.length ? JSON.stringify(links) : null);
  const whole = (entry) => ({ ...entry, links: text(entry.links), holders: text(entry.holders), pictures: text(entry.pictures) });
  const list = (found) => found.map(({ body, shared_with_id, campaign_id, holders, pictures, ...entry }) => whole({ ...entry, opening: body.slice(0, 160) }));
  const serve = (entry) => {
    api[`GET campaigns/war/lore/${entry.id}`] = (response) => send(response, 200, whole(entry));
    api[`PUT campaigns/war/lore/${entry.id}`] = async (response, request) => {
      const { seen_at, ...edit } = await bodyOf(request);
      sent.push({ seen_at, ...edit });
      Object.assign(entry, edit, { updated_at: entry.updated_at + 1 });
      response.writeHead(204).end();
    };
    api[`DELETE campaigns/war/lore/${entry.id}`] = (response) => {
      entries.splice(entries.indexOf(entry), 1);
      response.writeHead(204).end();
    };
  };
  entries.forEach(serve);
  api["GET campaigns/war/lore"] = (response, request) => {
    const search = new URL(request.url, "http://localhost").searchParams.get("search") ?? "";
    send(response, 200, list(entries.filter(({ title }) => title.toLowerCase().includes(search.toLowerCase()))));
  };
  api["POST campaigns/war/lore"] = async (response, request) => {
    const { seen_at, ...edit } = await bodyOf(request);
    sent.push({ seen_at, ...edit });
    const entry = { id: "new", campaign_id: "war", author_id: "user", created_at: 1_798_000_000, updated_at: 1_798_000_000, ...edit };
    entries.unshift(entry);
    serve(entry);
    send(response, 200, whole(entry));
  };
  return sent;
}

const LAMP = {
  id: "lamp", campaign_id: "war", author_id: "user", kind: "relic", title: "The Cold Lamp", body: "It burns without heat.\n\nNobody knows who lit it.",
  visibility: "public", shared_with_id: null, links: [{ kind: "place", id: PLACE }, { kind: "team", id: "lamps" }, { kind: "team", id: "gone" }],
  chronicle_at: null, holders: [], created_at: 1_798_000_000, updated_at: 1_798_000_000,
};
const OATH = {
  ...LAMP, id: "oath", author_id: "other", kind: "story", title: "Bram’s oath", body: "He swore it at the gate.",
  visibility: "private", shared_with_id: "user", links: [{ kind: "entry", id: "lamp" }],
};

test("stories are read, found and lead to what they are about", async () => {
  serveTeams([TEAM, RIVALS], [VESNA]);
  serveLore([{ ...LAMP }, { ...OATH }]);
  await page.goto(`${address}/campaigns/war`);
  // The address that the stories had before.
  await page.goto(`${address}/campaigns/war/stories?search=nothing`);
  await page.getByText("No story has all of these words.").waitFor();
  await section("Chronicle").tap();
  await tab("Stories").tap();
  const read = page.locator("main");
  await read.getByText("Story, by Bram, private").waitFor();
  await inspect("stories");
  await page.getByRole("searchbox").fill("cold");
  await page.getByRole("button", { name: "Search" }).tap();
  await page.getByText("1 story found").waitFor();
  assert.ok(page.url().endsWith("/chronicle/stories?search=cold"));
  assert.equal(await read.getByRole("link", { name: "Bram’s oath" }).count(), 0);
  await read.getByRole("link", { name: "The Cold Lamp" }).tap();

  await heading("The Cold Lamp", 1).waitFor();
  await page.getByText("Everyone in the campaign").waitFor();
  await heading("Stories that lead here", 2).waitFor();
  await inspect("story");
  await read.getByRole("link", { name: "Bram’s oath" }).tap();
  await page.getByText("Only you and Bram").waitFor();
  await read.getByRole("link", { name: "The Cold Lamp" }).tap();
  await read.getByRole("link", { name: PLANET }).tap();
  await heading(PLANET, 1).waitFor();
  await read.getByRole("link", { name: "The Cold Lamp" }).waitFor();
  await page.goto(`${address}/campaigns/war/teams/lamps/history`);
  await read.getByRole("link", { name: "The Cold Lamp" }).waitFor();
  api["GET campaigns/war/lore/secret"] = (response) => send(response, 404, { code: "not_found", message: "There is nothing at this address." });
  await page.goto(`${address}/campaigns/war/stories/secret`);
  await page.getByText("This campaign has no such story.").waitFor();
  assert.deepEqual(problems, []);
});

test("a player writes a story about an operative, and changes and removes it", async () => {
  winAt(5);
  serveTeams([TEAM, RIVALS], [VESNA]);
  const sent = serveLore([{ ...LAMP }]);
  await page.goto(`${address}/campaigns/war/operatives/vesna`);
  await page.getByRole("link", { name: "Write a story" }).tap();
  await heading("Write a story", 1).waitFor();
  const kind = page.getByLabel("What kind of story is it?");
  assert.equal(await kind.locator("option:checked").textContent(), "Operative");
  await page.getByLabel("Title").fill("The long watch");
  await page.getByLabel("Text", { exact: true }).fill('<img src=x onerror="window.broken = true"> <b>She</b> waits.\n\nStill.');
  const link = page.getByLabel("What does it link to?");
  await link.selectOption({ label: "The Cold Lamp" });
  await page.getByRole("button", { name: "Add", exact: true }).tap();
  await page.getByRole("button", { name: "Remove the link to The Cold Lamp" }).waitFor();
  await link.selectOption({ label: PLANET });
  await page.getByRole("button", { name: "Add", exact: true }).tap();
  await page.getByRole("button", { name: `Remove the link to ${PLANET}` }).tap();
  await page.getByLabel("Only you and Bram").check();
  await inspect("write");
  await page.getByRole("button", { name: "Save this story" }).tap();
  await heading("The long watch", 1).waitFor();
  assert.deepEqual(sent[0], {
    seen_at: null, kind: "operative", title: "The long watch", body: '<img src=x onerror="window.broken = true"> <b>She</b> waits.\n\nStill.',
    visibility: "private", shared_with_id: "other", links: [{ kind: "operative", id: "vesna" }, { kind: "entry", id: "lamp" }], chronicle_at: null, holders: [], pictures: [],
  });
  // What a player types is only ever text.
  await page.getByText('onerror="window.broken = true"> <b>She</b>').waitFor();
  assert.equal(await page.locator("article img, article .story b").count(), 0);
  assert.equal(await page.evaluate(() => window.broken), undefined);

  await page.getByRole("link", { name: "Edit or write more" }).tap();
  assert.ok(await page.getByLabel("Only you and Bram").isChecked());
  await page.getByLabel("Everyone in the campaign").check();
  await page.getByRole("button", { name: "Save", exact: true }).tap();
  await page.getByRole("link", { name: "Edit or write more" }).waitFor();
  assert.equal(sent[1].seen_at, 1_798_000_000);
  assert.deepEqual([sent[1].visibility, sent[1].shared_with_id], ["public", null]);
  await page.getByRole("button", { name: "Remove this story" }).tap();
  await page.getByRole("button", { name: "Yes, remove it" }).tap();
  await page.getByRole("searchbox").waitFor();
  assert.equal(await page.getByRole("link", { name: "The long watch" }).count(), 0);
  assert.deepEqual(problems, []);
});

/** A photo with 2000 by 1000 pixels that says where it was taken, and that it has to be turned. */
const photo = async () => {
  const file = Buffer.from(await page.evaluate(async () => {
    const canvas = Object.assign(document.createElement("canvas"), { width: 2000, height: 1000 });
    const brush = canvas.getContext("2d");
    const sky = brush.createLinearGradient(0, 0, 2000, 1000);
    sky.addColorStop(0, "#27466b");
    sky.addColorStop(1, "#d99a4e");
    brush.fillStyle = sky;
    brush.fillRect(0, 0, 2000, 1000);
    const blob = await new Promise((done) => { canvas.toBlob(done, "image/jpeg"); });
    return [...new Uint8Array(await blob.arrayBuffer())];
  }));
  const turned = Buffer.from("4d4d002a00000008000101120003000000010006000000000000", "hex");
  const exif = Buffer.concat([Buffer.from("Exif\0\0"), turned, Buffer.from("taken at home")]);
  const head = Buffer.from([0xff, 0xe1, 0, exif.length + 2]);
  return Buffer.concat([file.subarray(0, 2), head, exif, file.subarray(2)]);
};

test("a player adds pictures to a story, which are small and do not say where they were taken", async () => {
  serveCampaign();
  const sent = serveLore([{ ...LAMP, pictures: [] }]);
  const files = [];
  api["POST campaigns/war/pictures"] = async (response, request) => {
    const parts = [];
    for await (const part of request) parts.push(part);
    const file = Buffer.concat(parts);
    const id = `picture-${files.push(file)}`;
    for (const story of ["lamp", "new"]) {
      api[`GET campaigns/war/lore/${story}/pictures/${id}`] = (response) => response.writeHead(200, { "content-type": "image/jpeg" }).end(file);
    }
    assert.equal(request.headers["content-type"], "image/jpeg");
    send(response, 200, { id, about: "", width: 800, height: 1600 });
  };
  await page.goto(`${address}/campaigns/war/write`);
  await page.getByLabel("Title").fill("The long watch");
  await page.getByLabel("Text", { exact: true }).fill("She waits.");
  const input = page.getByLabel("Add pictures");
  const buffer = await photo();
  const file = (name) => ({ name, mimeType: "image/jpeg", buffer });
  await input.setInputFiles([file("one.jpg"), file("two.jpg")]);
  await page.getByLabel("What picture 1 shows").fill("The tower");
  await page.getByLabel("What picture 2 shows").fill("The gate");
  // The size that the server would find, upright and made smaller.
  const sizes = await page.locator(".chosen-pictures img").evaluateAll((all) => Promise.all(all.map(async (one) => { await one.decode(); return [one.naturalWidth, one.naturalHeight]; })));
  assert.deepEqual(sizes, [[800, 1600], [800, 1600]]);
  assert.ok(files.every((one) => !one.includes("home") && one.length < 200_000));
  await page.locator(".chosen-pictures").scrollIntoViewIfNeeded();
  await inspect("write-pictures");

  await input.setInputFiles({ name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("No picture") });
  await page.getByText("“notes.txt” is not a picture that this browser can open.").waitFor();
  await page.getByRole("button", { name: "Remove picture 1" }).tap();
  assert.equal(await page.getByLabel("What picture 1 shows").inputValue(), "The gate");
  await input.setInputFiles(file("three.jpg"));
  await page.getByLabel("What picture 2 shows").waitFor();
  await page.getByRole("button", { name: "Save this story" }).tap();
  await heading("The long watch", 1).waitFor();
  assert.deepEqual(sent[0].pictures.map(({ id, about }) => [id, about]), [["picture-2", "The gate"], ["picture-3", ""]]);

  // The first one leads the story, and has its room before it is there.
  const first = page.getByRole("img", { name: "The gate" });
  await first.evaluate((one) => one.decode());
  await page.evaluate(() => scrollTo(0, 0));
  await inspect("story-pictures");
  const { width, height, text } = await first.evaluate((one) => ({ ...one.getBoundingClientRect().toJSON(), text: document.querySelector(".story").getBoundingClientRect().top }));
  assert.ok(Math.abs(height / width - 2) < 0.02 && height <= PHONE.height * 0.65 + 1, `${width} by ${height}`);
  assert.ok(text > height);
  await page.getByRole("img", { name: "Picture 2" }).waitFor();

  // What is there already stays, up to ten.
  await page.getByRole("link", { name: "Edit or write more" }).tap();
  assert.equal(await page.getByLabel("What picture 1 shows").inputValue(), "The gate");
  await input.setInputFiles(Array.from({ length: 9 }, (_, index) => file(`${index}.jpg`)));
  await page.getByText("A story can have at most 10 pictures.").waitFor();
  assert.equal(await page.locator(".chosen-pictures li").count(), 10);
  assert.equal(await input.count(), 0);
  await page.getByRole("button", { name: "Save", exact: true }).tap();
  await page.getByRole("link", { name: "Edit or write more" }).waitFor();
  assert.equal(sent[1].pictures.length, 10);
  assert.deepEqual(problems, []);
});

test("a faction gets an icon, which shows wherever its sign did", async () => {
  let files = 0;
  let factions = FACTIONS;
  const sent = [];
  serveCampaign({ factions });
  api["POST campaigns/war/pictures"] = async (response, request) => {
    const parts = [];
    for await (const part of request) parts.push(part);
    const file = Buffer.concat(parts);
    const id = `icon-${files += 1}`;
    api[`GET campaigns/war/factions/faction-2/icons/${id}`] = (response) => response.writeHead(200, { "content-type": "image/jpeg" }).end(file);
    send(response, 200, { id, about: "", width: 256, height: 256 });
  };
  api["PUT campaigns/war/factions/faction-2"] = async (response, request) => {
    sent.push(await bodyOf(request));
    factions = FACTIONS.map((one) => (one.id === "faction-2" ? { ...one, ...sent.at(-1) } : one));
    serveCampaign({ factions });
    response.writeHead(204).end();
  };
  await page.goto(`${address}/campaigns/war/edit-faction?faction=faction-2`);
  const input = page.locator("input[type=file]");
  const icon = page.getByRole("img", { name: "The icon" });
  const pixel = (x, y) => icon.evaluate(async (one, [x, y]) => {
    await one.decode();
    const canvas = Object.assign(document.createElement("canvas"), { width: one.naturalWidth, height: one.naturalHeight });
    const brush = canvas.getContext("2d");
    brush.drawImage(one, 0, 0);
    return [canvas.width, canvas.height, brush.getImageData(x, y, 1, 1).data[0] > 128];
  }, [x, y]);
  const drawing = (fill) => ({
    name: "sign.svg", mimeType: "image/svg+xml",
    buffer: Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><ellipse cx="100" cy="50" rx="100" ry="50" fill="${fill}"/></svg>`),
  });
  // A drawing stays whole, on a ground that it stands out from.
  await input.setInputFiles(drawing("#ffffff"));
  await icon.waitFor();
  assert.deepEqual([await pixel(128, 128), await pixel(2, 2)], [[256, 256, true], [256, 256, false]]);
  assert.ok(!await page.getByRole("radio", { name: "Cog" }).isVisible());
  await inspect("faction-icon");
  await page.getByRole("button", { name: "Remove icon" }).tap();
  assert.ok(await page.getByRole("radio", { name: "Cog" }).isChecked());
  await input.setInputFiles(drawing("#000000"));
  await icon.waitFor();
  assert.deepEqual([await pixel(128, 128), await pixel(2, 2)], [[256, 256, false], [256, 256, true]]);
  await input.setInputFiles({ name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("No picture") });
  await page.getByText("“notes.txt” is not a picture that this browser can open.").waitFor();
  // A photo fills the square.
  await input.setInputFiles({ name: "photo.jpg", mimeType: "image/jpeg", buffer: await photo() });
  await page.waitForFunction(() => !document.querySelector(".busy"));
  await page.getByRole("button", { name: "Save" }).tap();
  await heading("Rust Synod", 1).waitFor();
  assert.deepEqual(sent, [{ name: "Rust Synod", colour: "#ff4f6d", sign: "cog", icon: "icon-3" }]);
  const shown = page.locator("main img.emblem");
  await shown.first().evaluate((one) => one.decode());
  await section("Teams").tap();
  await heading("Kill teams", 1).waitFor();
  await shown.first().evaluate((one) => one.decode());
  assert.equal(await shown.count(), 1);
  await inspect("teams-with-icon");
  // Without its file, the sign is back.
  api["GET campaigns/war/factions/faction-2/icons/icon-3"] = (response) => response.writeHead(404).end();
  await page.reload();
  await heading("Kill teams", 1).waitFor();
  await page.waitForFunction(() => document.querySelectorAll("main svg.emblem").length === 2);
  assert.ok(problems.every((one) => one.includes("404") || one.includes("icon-3")), `${problems}`);
});

test("a story of someone else can be edited, but not shown to others, and a refusal keeps the text", async () => {
  serveCampaign();
  serveLore([{ ...OATH, links: [] }]);
  api["PUT campaigns/war/lore/oath"] = (response) => send(response, 409, { code: "conflict", message: "Someone else changed this." });
  await page.goto(`${address}/campaigns/war/write?edit=oath`);
  await page.getByText("Bram wrote this, and decides who can read it.").waitFor();
  assert.equal(await page.getByRole("radio").count(), 0);
  await page.getByLabel("Text", { exact: true }).fill("A long new text");
  await page.getByRole("button", { name: "Save" }).tap();
  await page.getByRole("alert").getByText("Someone else changed this.").waitFor();
  assert.equal(await page.getByLabel("Text", { exact: true }).inputValue(), "A long new text");
  assert.deepEqual(problems, []);
});

test("the chronicle tells the games and the stories as one history", async () => {
  const DAY = 24 * 60 * 60;
  const first = battle({ id: "first", ...CONFIRMED, story: "The gate fell at dawn." });
  const later = battle({ id: "later", ...CONFIRMED, outcome: "draw", reported_at: first.reported_at + 2 * DAY });
  const open = battle({ id: "open", reported_at: first.reported_at + 3 * DAY });
  serveCampaign({ battles: [open, later, first], operatives: [VESNA] });
  const told = { links: [], visibility: "public", shared_with_id: null };
  const sent = serveLore([
    { ...LAMP },
    { ...OATH, chronicle_at: first.reported_at },
    { ...LAMP, ...told, id: "dawn", kind: "event", title: "Before the gate", chronicle_at: 0 },
  ]);
  await page.goto(`${address}/campaigns/war`);
  await section("Chronicle").tap();
  const history = page.locator(".chronicle");
  const titles = () => history.locator("b").allTextContents();
  await history.waitFor();
  const before = await titles();
  assert.equal(before.length, 4);
  assert.deepEqual([before[3], before[1]], ["Before the gate", "Bram’s oath"]);
  await history.getByText("The gate fell at dawn.").waitFor();
  await history.getByText("Story, by Bram, private").waitFor();
  await inspect("chronicle");
  await tab("Games").tap();
  await page.waitForFunction(() => document.querySelectorAll(".chronicle li").length === 2);
  await tab("Everything").tap();
  await history.getByText("Before the gate").waitFor();

  // A new story comes after the last game, unless the player chooses another place.
  await add("Write a story");
  const place = page.getByLabel("Where does it stand in the chronicle?");
  assert.equal(await place.inputValue(), "open");
  await place.selectOption("first");
  await page.getByLabel("Title").fill("The long road");
  await page.getByLabel("Text", { exact: true }).fill("They walked for two days.");
  await page.getByRole("button", { name: "Save this story" }).tap();
  await heading("The long road", 1).waitFor();
  assert.equal(sent[0].chronicle_at, first.reported_at);
  await page.getByText("In the chronicle").waitFor();
  await section("Chronicle").tap();
  await history.getByText("The long road").waitFor();
  assert.equal((await titles()).length, 5);
  assert.deepEqual((await titles()).slice(1, 3).sort(), ["Bram’s oath", "The long road"]);

  // What nobody touches stays, also when the time is not that of a game.
  await history.getByRole("link", { name: "Before the gate" }).tap();
  await page.getByText("Before the first game").waitFor();
  await page.getByRole("link", { name: "Edit or write more" }).tap();
  await place.selectOption({ label: "It is not in the chronicle" });
  await page.getByRole("button", { name: "Save", exact: true }).tap();
  await page.getByRole("link", { name: "Edit or write more" }).waitFor();
  assert.equal(sent[1].chronicle_at, null);
  await section("Chronicle").tap();
  await history.waitFor();
  assert.ok(!(await titles()).includes("Before the gate"));
  assert.deepEqual(problems, []);
});

test("the page of a relic shows who held it", async () => {
  const game = battle({ ...CONFIRMED });
  serveCampaign({ battles: [game], operatives: [VESNA] });
  const sent = serveLore([{ ...LAMP, holders: [{ kind: "team", id: "rust", since: 0 }, { kind: "team", id: "gone", since: 1 }] }]);
  await page.goto(`${address}/campaigns/war/stories/lamp`);
  await heading("Who held it", 2).waitFor();
  await page.getByText("Holds it now. From the start").waitFor();
  await page.getByRole("link", { name: "Edit or write more" }).tap();
  await page.getByLabel("Who held it?").selectOption({ label: "Vesna" });
  await page.getByRole("button", { name: "Add who held it" }).tap();
  await page.getByRole("button", { name: "Remove Vesna from those who held it" }).waitFor();
  await inspect("write-relic");
  await page.getByRole("button", { name: "Save", exact: true }).tap();
  await page.getByText("Holds it now. Since").waitFor();
  assert.deepEqual(sent[0].holders, [
    { kind: "team", id: "rust", since: 0 }, { kind: "team", id: "gone", since: 1 }, { kind: "operative", id: "vesna", since: game.reported_at },
  ]);
  await inspect("relic");
  await page.getByRole("link", { name: "Vesna" }).tap();
  await heading("Vesna", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("whoever holds a planet changes what it is like", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await stars();
  await page.locator(".space").getByRole("link", { name: "Search" }).tap();
  await page.locator(".read .row", { hasText: "Everyone starts here" }).tap();
  await heading("Firstlight", 1).waitFor();
  await page.getByRole("button", { name: "See its planets" }).tap();
  await page.locator(".sky.ready:not(.galaxy)").waitFor();
  await inspect("galaxy-system");
  await page.locator(".read").getByRole("link", { name: "Firstlight I", exact: false }).first().tap();
  await heading("Firstlight I", 1).waitFor();
  await moreAbout();
  await page.getByRole("link", { name: "Record a game here" }).waitFor();
  assert.equal(await page.getByRole("link", { name: "Change this planet" }).count(), 0);
  await inspect("galaxy-planet");

  winAt(1);
  await page.reload();
  await moreAbout();
  await page.getByRole("link", { name: "Change this planet" }).tap();
  await page.getByLabel("Name").fill("Lantern Hold");
  await page.getByLabel("Type").selectOption({ label: "Ice world" });
  await inspect("galaxy-design");
  await page.getByRole("button", { name: "Save", exact: true }).tap();
  await heading("Lantern Hold", 1).waitFor();
  await page.getByText("Ice world in Firstlight, guarded by").waitFor();
  assert.equal(entries.length, 2);
  assert.deepEqual(problems, []);
});

test("whoever holds more than half of the planets changes the system", async () => {
  serveCampaign();
  winAt(1);
  await page.goto(address + HOME);
  await heading("Planets", 2).waitFor();
  assert.equal(await page.getByRole("button", { name: /^More about/ }).count(), 0);
  winAt(2);
  winAt(3);
  await page.reload();
  await moreAbout();
  await page.getByRole("link", { name: "Change this system" }).tap();
  await page.locator(".choice").first().waitFor();
  await inspect("galaxy-build");
  await page.getByLabel("Name", { exact: true }).fill("Lanternfall");
  await page.getByRole("button", { name: "Save", exact: true }).tap();
  await heading("Lanternfall", 1).waitFor();
  assert.equal(entries.length, 4);
  // The player can take that back, and nobody takes a game back here.
  await choose(/^Galaxy settings/);
  await page.getByRole("button", { name: "Take back your last change to a system" }).tap();
  await page.waitForFunction(() => !document.querySelector("article").textContent.includes("Take back"));
  await page.goto(`${address}${GALAXY}/search`);
  await page.getByRole("link", { name: "Firstlight 3 of 5 planets held" }).waitFor();
  assert.equal(entries.length, 3);
  assert.deepEqual(problems, []);
});

test("a setting gives the galaxy other zones, and leaves what was fought over", async () => {
  serveCampaign();
  winAt(1);
  await page.goto(`${address}${GALAXY}/settings`);
  await stars();
  await page.getByText("This galaxy is The Unlit Galaxy.").waitFor();
  const file = page.locator("input[type=file]");
  const setting = {
    name: "Two shores",
    home: "Harbour",
    zones: [{ name: "The Near Shore", colour: "#4488cc", outline: [[-30000, 0], [0, 0], [0, 30000], [-30000, 30000]] }],
    landmarks: [{ name: "Harbour", at: [-15000, 12000] }],
  };
  await file.setInputFiles({ name: "wrong.json", mimeType: "application/json", buffer: Buffer.from("[1") });
  await page.getByText("This is not the file of a setting").waitFor();
  await file.setInputFiles({ name: "shores.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(setting)) });
  await page.getByText("This galaxy is Two shores.").waitFor();
  await page.locator(".zones", { hasText: "The Near Shore" }).waitFor();
  assert.equal(entries.length, 2);
  await inspect("galaxy-setting");
  await page.goto(address + HOME);
  await heading("Firstlight", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("the names of planets go away on every way back to the stars", async () => {
  serveCampaign();
  // The map shows each name itself, so asking for the element around them is not enough.
  const names = () => page.locator(".names .label").evaluateAll((labels) => labels
    .filter((label) => label.checkVisibility({ opacityProperty: true, visibilityProperty: true })).length);
  const gone = async (way) => {
    await stars();
    assert.equal(await names(), 0, way);
  };
  const enter = async () => {
    await page.goto(`${address}${GALAXY}/search`);
    await page.locator(".read .row", { hasText: "Everyone starts here" }).click();
    await page.getByRole("button", { name: "See its planets" }).click();
    await page.locator(".sky.ready:not(.galaxy)").waitFor();
    await page.waitForFunction(() => [...document.querySelectorAll(".names .label")]
      .some((label) => label.checkVisibility({ opacityProperty: true, visibilityProperty: true })));
  };
  // The bar of a phone leads there too, from a planet as well.
  await enter();
  await page.locator(".read ul .row").first().click();
  await heading("Firstlight I", 1).waitFor();
  await section("Galaxy").tap();
  await heading("Ember war", 1).waitFor();
  await gone("the bar on a phone");
  await page.setViewportSize(WIDE);
  await enter();
  await page.locator(".space").getByRole("button", { name: "Back to the stars" }).click();
  await gone("the button on the map");
  await enter();
  await page.goBack();
  await heading("Search", 1).waitFor();
  await gone("back in the browser");
  await enter();
  await section("Galaxy").click();
  await heading("Ember war", 1).waitFor();
  // From there, the whole galaxy is one step away.
  await page.getByRole("button", { name: "The whole galaxy" }).click();
  await page.waitForFunction(() => !document.querySelector(".space button"));
  await page.locator(".space").getByRole("link", { name: "Search" }).click();
  await page.getByLabel("Name or address").fill("DBBJ-009P-P00F");
  await page.locator(".read .row").click();
  await page.waitForFunction(() => location.pathname.endsWith("P00F"));
  await gone("another system");
  assert.deepEqual(problems, []);
});

/** What the search says once it rests, and the names it has found. */
async function searched() {
  // It waits a moment for the next letter.
  await page.waitForTimeout(250);
  await page.waitForFunction(() => !document.querySelector(".read [role=status]").textContent.startsWith("Searching"));
  const names = await page.locator(".read .row b").allTextContents();
  return [await page.locator(".read [role=status]").textContent(), names];
}

test("finds systems by name, by address and by what they are like", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/galaxy`);
  await stars();
  await page.locator(".space").getByRole("link", { name: "Search" }).tap();
  await heading("Search", 1).waitFor();
  const name = page.getByLabel("Name or address");
  let [status, names] = await searched();
  assert.match(status, /famous systems/);
  assert.equal(names[0], "Firstlight");

  await name.fill("firstl");
  [, names] = await searched();
  assert.equal(names[0], "Firstlight");
  await inspect("galaxy-search");

  // Any name in the galaxy leads straight to its system, wherever that is.
  await name.fill("gr");
  [, names] = await searched();
  assert.ok(names.length >= 30);
  assert.ok(names.every((one) => /gr/i.test(one)), names.join());
  const far = names.at(-1);
  await name.fill(far.toLowerCase());
  [, names] = await searched();
  assert.equal(names[0], far);
  await name.fill(`${far} II`);
  [, names] = await searched();
  assert.equal(names[0], `${far} II`);
  await name.fill("DBBJ-009P-P00E");
  [, names] = await searched();
  assert.deepEqual(names, ["Firstlight"]);
  await name.fill("xyzzy");
  [status, names] = await searched();
  assert.match(status, /^Nothing in the galaxy fits/);
  assert.deepEqual(names, []);

  await name.fill("");
  await page.getByText("Filters").tap();
  await page.getByLabel("Zone").selectOption({ label: "The Quiet" });
  await page.getByLabel("With a planet that is a").selectOption({ label: "Ice world" });
  await page.getByLabel("Number of planets").selectOption("7");
  [, names] = await searched();
  assert.ok(names.length >= 30);
  for (const about of await page.locator(".read .row small").allTextContents()) {
    assert.match(about, /^7 planets · The Quiet · /);
  }
  await inspect("galaxy-filters");
  await page.getByRole("button", { name: "Clear the filters" }).tap();
  await page.getByLabel("Held by").selectOption("user");
  [status] = await searched();
  assert.match(status, /^Nothing in the galaxy fits/);
  await page.getByLabel("Held by").selectOption("nobody");
  await name.fill("ma");
  [, names] = await searched();
  const chosen = names[3];
  await page.locator(".read .row").nth(3).tap();
  await heading(chosen, 1).waitFor();
  // The way back leads to the same search.
  await page.goBack();
  await heading("Search", 1).waitFor();
  assert.equal(await name.inputValue(), "ma");
  assert.equal(await page.getByLabel("Held by").inputValue(), "nobody");
  assert.deepEqual(problems, []);
});

test("shows which star a mouse points at, and lets a finger choose", async () => {
  serveCampaign();
  await page.goto(`${address}/campaigns/war/galaxy/DBBJ-009P-P00E`);
  await stars();
  const sky = await page.locator(".sky.galaxy").boundingBox();
  const offer = page.locator(".offer");
  // Somewhere here, a finger could mean more than one star.
  let tries = 0;
  while (!(await offer.count())) {
    assert.ok((tries += 1) < 40, "There was never a choice.");
    await page.touchscreen.tap(sky.x + 40 + ((tries * 71) % 300), sky.y + 100 + ((tries * 37) % 200));
    await page.waitForTimeout(200);
  }
  const link = offer.getByRole("link").nth(1);
  const name = await link.locator("b").textContent();
  await inspect("galaxy-offer");
  await link.tap();
  await heading(name, 1).waitFor();
  assert.equal(await offer.count(), 0);

  await page.setViewportSize(WIDE);
  await page.goto(`${address}/campaigns/war/galaxy`);
  await stars();
  const pointed = page.locator(".galaxy-names .pointed b");
  tries = 0;
  let under;
  while (!under) {
    assert.ok((tries += 1) < 40, "The mouse never pointed at a star.");
    await page.mouse.move(300 + tries * 11, 420 + tries * 5);
    await page.waitForTimeout(150);
    if (!(await pointed.count())) continue;
    // On a slow computer, this can still be the star at the place before.
    await page.waitForTimeout(1500);
    [under] = await pointed.allTextContents();
  }
  await page.mouse.down();
  await page.mouse.up();
  await heading(under, 1).waitFor();
  assert.deepEqual(problems, []);
});

const RECTANGLE = { kind: "rectangle" };
const terrainOf = (id, name, count, shape, width, depth, more = {}) => ({
  id, name, revision: 1, created_at: 0, updated_at: 0,
  content: JSON.stringify({ origin: "Kill Team: Armageddon", count, shape, size: { width, depth, height: 200 }, is_measured: false, ...more }),
});
const EMPTY_BOARD = { width: 3000, depth: 2200, pieces: [], zones: [], objectives: [] };

/** Keeps terrain and missions, as the server does. Returns them, and what was sent. */
function serveMissions(layout = EMPTY_BOARD) {
  const kept = {
    terrain: [
      terrainOf("bunker", "Bunker", 2, RECTANGLE, 600, 400),
      terrainOf("ruin", "Large ruin", 1, { kind: "l_shape", wall: 100 }, 800, 600),
      terrainOf("debris", "Light debris", 4, { kind: "circle" }, 200, 200),
      terrainOf("kiln", "Old kiln", 1, RECTANGLE, 0, 0, { origin: "", size: null }),
    ],
    missions: [{
      id: "lamp", name: "The last lamp", revision: 1, created_at: 0, updated_at: 0,
      content: JSON.stringify({ kind: "rescue", layout, terms: { killzone: "A flooded market", turns: 4, briefing: "One lamp still burns.", scoring: "", twists: "The water rises\nNobody can see far", events: "", consequences: "" } }),
    }],
    sent: [], undone: [],
  };
  const pieces = (one) => JSON.parse(one.content).layout.pieces.length;
  const summary = (one) => ({ id: one.id, name: one.name, kind: JSON.parse(one.content).kind, pieces: pieces(one) });
  const serve = (list) => {
    api[`GET ${list}`] = (response) => send(response, 200, list === "missions" ? kept.missions.map(summary) : kept.terrain);
    api[`GET ${list}/changes`] = (response) => send(response, 200, [
      { id: "last", player: "Bram", made_at: 1_798_000_000, name: "Bunker", action: "edited", is_undo: false },
    ]);
    api[`POST ${list}/changes/last/undo`] = (response) => {
      kept.undone.push(list);
      response.writeHead(204).end();
    };
    const about = (one) => {
      api[`GET ${list}/${one.id}`] = (response) => send(response, 200, one);
      api[`PUT ${list}/${one.id}`] = async (response, request) => {
        const edit = await bodyOf(request);
        if (edit.revision !== one.revision) return send(response, 409, { code: "conflict", message: "Someone else changed this." });
        kept.sent.push(edit);
        Object.assign(one, { name: edit.name, content: JSON.stringify(edit.content), revision: one.revision + 1 });
        return send(response, 200, one);
      };
      api[`DELETE ${list}/${one.id}`] = (response) => {
        kept[list] = kept[list].filter((other) => other !== one);
        response.writeHead(204).end();
      };
    };
    kept[list].forEach(about);
    api[`POST ${list}`] = async (response, request) => {
      const edit = await bodyOf(request);
      kept.sent.push(edit);
      const one = { id: `new-${kept.sent.length}`, name: edit.name, content: JSON.stringify(edit.content), revision: 1, created_at: 0, updated_at: 0 };
      kept[list].push(one);
      about(one);
      return send(response, 200, one);
    };
  };
  serve("terrain");
  serve("missions");
  return kept;
}

/** Moves a finger in steps, as a hand does. Unlike a mouse, it can also scroll the page. */
async function slide(from, to) {
  const client = await page.context().newCDPSession(page);
  const touch = (type, points) => client.send("Input.dispatchTouchEvent", { type, touchPoints: points });
  await touch("touchStart", [from]);
  for (let step = 1; step <= 8; step += 1) {
    const at = (name) => from[name] + ((to[name] - from[name]) * step) / 8;
    await touch("touchMove", [{ x: at("x"), y: at("y") }]);
  }
  await touch("touchEnd", []);
  await client.detach();
}

/** Where a place on the board is on the screen, from inches. */
async function onBoard(x, y) {
  const box = await page.locator(".board").boundingBox();
  return { x: box.x + (x / 30) * box.width, y: box.y + (y / 22) * box.height };
}

const inTray = (name) => page.locator(".to-add button", { hasText: name });
const button = (name) => page.getByRole("button", { name, exact: true });

test("the group keeps a list of its terrain", async () => {
  const kept = serveMissions();
  await page.goto(address);
  await choose("Missions and terrain");
  await page.getByRole("link", { name: "Your terrain" }).tap();
  await page.getByText("Not measured, drawn as 6 × 4″, 2″ high").waitFor();
  await inspect("terrain");

  // Measured with a ruler in centimetres, and with a comma.
  await page.getByRole("link", { name: "Bunker" }).tap();
  await heading("Change a piece", 1).waitFor();
  assert.equal(await page.getByLabel("Width").inputValue(), "6");
  await page.getByLabel("Measured in").selectOption("cm");
  assert.equal(await page.getByLabel("Width").inputValue(), "15.24");
  await page.getByLabel("Width").fill("12,7");
  await page.getByLabel("Depth").fill("ten");
  await button("Save").tap();
  await page.getByText("The depth is not a number.").waitFor();
  await page.getByLabel("Depth").fill("10.16");
  await page.getByLabel("This is the measured size").check();
  await page.getByText("From above: 5 × 4″, 2″ high").waitFor();
  await inspect("terrain-piece");
  await button("Save").tap();
  await page.getByText("5 × 4″, 2″ high", { exact: true }).waitFor();
  assert.deepEqual(kept.sent.pop().content.size, { width: 500, depth: 400, height: 200 });

  // An outline, corner by corner.
  await page.getByRole("link", { name: "Add a piece" }).tap();
  await page.getByLabel("Name").fill("Broken wall");
  await page.getByLabel("Shape from above").selectOption({ label: "Outline with straight sides" });
  await button("Add this piece").tap();
  await page.getByText("An outline needs at least 3 corners").waitFor();
  const field = page.locator(".outline");
  await field.scrollIntoViewIfNeeded();
  const box = await field.boundingBox();
  const corner = (x, y) => ({ x: box.x + (x / 12) * box.width, y: box.y + (y / 12) * box.height });
  for (const [x, y] of [[1, 1], [6, 1], [6, 3], [1, 4]]) await page.touchscreen.tap(corner(x, y).x, corner(x, y).y);
  assert.equal(await page.locator(".knob").count(), 4);
  await slide(corner(6, 3), corner(8, 4));
  await inspect("terrain-outline");
  await button("Add this piece").tap();
  await page.getByRole("link", { name: "Broken wall" }).waitFor();
  const { content } = kept.sent.pop();
  assert.deepEqual(content.shape.corners, [{ x: 0, y: 0 }, { x: 500, y: 0 }, { x: 700, y: 300 }, { x: 0, y: 300 }]);
  assert.deepEqual(content.size, { width: 700, depth: 300, height: 0 });

  await page.getByRole("link", { name: "Broken wall" }).tap();
  await page.getByText("Type the corners instead").tap();
  await page.getByLabel("Corner 3, from the left").fill("5");
  await page.getByLabel("Corner 3, from the left").blur();
  await page.getByText("From above: 5 × 3″").waitFor();
  await button("Remove this piece").tap();
  await button("Yes, remove it").tap();
  await page.getByRole("link", { name: "Bunker" }).waitFor();
  assert.equal(await page.getByText("Broken wall").count(), 0);

  await page.getByText("Latest changes").tap();
  const undo = page.getByRole("button", { name: "Undo: Bram changed this, Bunker" });
  await undo.waitFor();
  const again = page.waitForResponse((response) => response.url().endsWith("/api/terrain"));
  await undo.tap();
  await again;
  await undo.waitFor();
  assert.deepEqual(kept.undone, ["terrain"]);
  assert.deepEqual(problems, []);
});

test("a finger builds the board of a mission", async () => {
  const kept = serveMissions();
  await page.goto(`${address}/missions`);
  await inspect("missions");
  await page.getByRole("link", { name: "New mission" }).tap();
  await page.getByLabel("Name").fill("Night on the bridge");
  await page.getByLabel("Kind of mission").selectOption({ label: "Defence" });
  await button("Build the board").tap();
  await heading("Build the board", 1).waitFor();
  assert.equal(kept.sent.pop().content.kind, "defence");

  await inTray("Bunker").tap();
  await inTray("1 of 2 left").waitFor();
  assert.ok(await inTray("Old kiln").isDisabled());
  const pieces = page.locator(".board g[transform]");
  const placed = async (index) => (await pieces.nth(index).getAttribute("transform")).match(/[\d.]+/g).map(Number);
  assert.deepEqual(await placed(0), [1500, 1100, 0]);
  const scrolled = () => page.evaluate(() => scrollY);
  const before = await scrolled();
  await slide(await onBoard(15, 11), await onBoard(8, 5));
  assert.deepEqual(await placed(0), [800, 500, 0]);
  assert.equal(await scrolled(), before);
  // Off the board, it stays at the edge.
  await slide(await onBoard(8, 5), await onBoard(-1, 5));
  assert.deepEqual(await placed(0), [300, 500, 0]);
  await slide(await onBoard(3, 5), await onBoard(10, 11));

  // The handle turns it in steps.
  await page.screenshot({ path: fileURLToPath(new URL("board-turn.png", PICTURES)) });
  const handle = await page.locator(".turn").boundingBox();
  assert.ok(handle.width >= 44 && handle.height >= 44);
  await slide({ x: handle.x + 24, y: handle.y + 24 }, await onBoard(18, 11));
  assert.deepEqual(await placed(0), [1000, 1100, 90]);
  await button("Turn").tap();
  assert.deepEqual(await placed(0), [1000, 1100, 135]);
  await button("Undo").tap();
  assert.deepEqual(await placed(0), [1000, 1100, 90]);

  // A finger next to a small piece still means it, and one on an empty place scrolls.
  await inTray("Light debris").tap();
  const [x, y] = await placed(1);
  await slide(await onBoard(x / 100 + 1.8, y / 100), await onBoard(26, 18));
  assert.ok((await placed(1))[0] > 2400);
  await slide(await onBoard(22, 14), { x: 300, y: 10 });
  assert.ok((await scrolled()) > before);
  assert.ok((await page.locator(".board").boundingBox()).y >= 0, "The board stays in sight.");

  await inTray("Bunker").tap();
  await button("Copy").tap();
  await inTray("1 too many").waitFor();
  await page.getByText("This board needs more than you own: 3 × Bunker, but you own 2.").waitFor();
  await inTray("Large ruin").tap();
  await button("Zone for side A").tap();
  await button("Zone for side B").tap();
  const corner = await page.locator(".stretch").boundingBox();
  await slide({ x: corner.x + 24, y: corner.y + 20 }, await onBoard(30, 11));
  await page.getByText("Side B, 4 × 11″").waitFor();
  await button("Objective").tap();
  await inspect("board");

  // Leaving the page before saving loses nothing.
  await page.reload();
  await page.getByText("These are your changes from before").waitFor();
  assert.equal(await pieces.count(), 5);
  // Someone else changes the text meanwhile, which does not stand in the way.
  const mission = kept.missions[1];
  mission.revision += 1;
  mission.name = "Night at the bridge";
  await button("Save the board").tap();
  await heading("Night at the bridge", 1).waitFor();
  const { layout } = JSON.parse(mission.content);
  assert.deepEqual([layout.pieces.length, layout.zones.length, layout.objectives.length], [5, 2, 1]);
  assert.deepEqual(layout.zones[1], { side: "b", x: 2800, y: 550, width: 400, depth: 1100 });
  await inspect("mission");
  await page.getByRole("link", { name: "Change the board" }).tap();
  await button("Save the board").waitFor();
  assert.equal(await page.getByText("These are your changes from before").count(), 0);
  assert.deepEqual(problems, []);
});

test("a mouse and the keyboard build a board too", async () => {
  await page.setViewportSize(WIDE);
  const kept = serveMissions({ ...EMPTY_BOARD, pieces: [{ terrain_id: "bunker", x: 1000, y: 1000, turn: 0 }] });
  await page.goto(`${address}/missions/lamp/board`);
  const pieces = page.locator(".board g[transform]");
  const placed = async (index) => (await pieces.nth(index).getAttribute("transform")).match(/[\d.]+/g).map(Number);
  await pieces.first().waitFor();
  // From the list right onto the board.
  const from = await inTray("Light debris").boundingBox();
  await page.mouse.move(from.x + 60, from.y + 20);
  await page.mouse.down();
  const to = await onBoard(20, 15);
  await page.mouse.move(to.x + 200, to.y, { steps: 4 });
  await page.mouse.move(to.x, to.y, { steps: 4 });
  await page.mouse.up();
  assert.deepEqual(await placed(1), [2000, 1500, 0]);
  assert.equal(await pieces.count(), 2);
  await page.keyboard.press("Shift+ArrowLeft");
  await page.keyboard.press("ArrowUp");
  assert.deepEqual(await placed(1), [1900, 1475, 0]);
  await page.keyboard.press("Delete");
  assert.equal(await pieces.count(), 1);
  await page.getByRole("button", { name: /^Bunker, 10″ from the left/ }).focus();
  await page.keyboard.press("r");
  await page.keyboard.press("ArrowDown");
  await page.getByRole("button", { name: "Bunker, 10″ from the left, 10.25″ from the top, turned by 15°" }).waitFor();
  await page.keyboard.press("Escape");
  await page.getByText("Tap a piece in the list to add it.").waitFor();

  // A smaller board keeps everything on it.
  await page.getByText("Size of the board").click();
  await page.getByLabel("Width in inches").fill("12");
  await page.getByLabel("Width in inches").blur();
  assert.ok((await placed(0))[0] < 900);
  await button("Undo").click();
  assert.deepEqual(await placed(0), [1000, 1025, 15]);
  await button("Save the board").click();
  await heading("The last lamp", 1).waitFor();
  assert.deepEqual(kept.sent.pop().content.layout.pieces, [{ terrain_id: "bunker", x: 1000, y: 1025, turn: 15 }]);
  await page.getByText("Rescue · A flooded market · 30 × 22″ · 4 turns").waitFor();
  await page.getByRole("link", { name: "Change the text" }).click();
  await page.getByLabel("Scoring").fill("One point for each lamp.");
  await inspect("mission-text");
  await button("Save").click();
  await heading("Scoring", 2).waitFor();
  assert.equal(kept.sent.pop().content.layout.pieces.length, 1);
  assert.deepEqual(problems, []);
});

test("the next game can have a mission", async () => {
  serveMissions();
  const game = { ...PLAN, mission_id: null };
  serveCampaign({ next_games: [game] });
  api["PUT campaigns/war/next-games/game/mission"] = async (response, request) => {
    game.mission_id = (await bodyOf(request)).mission_id;
    response.writeHead(204).end();
  };
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Choose a mission" }).tap();
  await page.getByRole("link", { name: "The last lamp" }).tap();
  await button("Play this in the next game").tap();
  await page.getByRole("link", { name: "The last lamp" }).waitFor();
  assert.equal(game.mission_id, "lamp");
  await inspect("start-mission");
  await page.getByRole("link", { name: "The last lamp" }).tap();
  await page.getByText("This is the mission of your next game.").waitFor();
  await button("Play without it").tap();
  await page.getByRole("link", { name: "Choose a mission" }).waitFor();
  assert.equal(game.mission_id, null);
  // Without a next game, the menu leads to the missions too.
  serveCampaign();
  await page.goto(`${address}/campaigns/war`);
  await choose("Missions and terrain");
  await heading("Missions", 1).waitFor();
  await page.getByRole("link", { name: "The last lamp" }).tap();
  await heading("The last lamp", 1).waitFor();
  assert.equal(await button("Play this in the next game").count(), 0);
  await page.getByRole("link", { name: "Missions" }).tap();
  await page.getByRole("link", { name: "Campaign" }).tap();
  await heading("Ember war", 1).waitFor();
  assert.deepEqual(problems, []);
});

test("a game shows the mission it was played with, as it was that day", async () => {
  const layout = {
    ...EMPTY_BOARD, zones: [{ side: "a", x: 150, y: 1100, width: 300, depth: 2200 }], objectives: [{ x: 1500, y: 1100 }],
    pieces: [{ terrain_id: "bunker", x: 900, y: 700, turn: 30 }, { terrain_id: "ruin", x: 2100, y: 1500, turn: 0 }, { terrain_id: "ruin", x: 900, y: 1700, turn: 90 }],
  };
  const { missions: [mission], terrain } = serveMissions(layout);
  const kept = { mission: { ...mission }, terrain: terrain.slice(0, 2) };
  api["GET campaigns/war/battles/battle/mission"] = (response) => send(response, 200, kept);

  // A plan with a mission says that it stays with the game, unless they played something else.
  serveCampaign({ next_games: [{ ...PLAN, mission_id: "lamp" }] });
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Record the result" }).tap();
  const planned = page.getByRole("checkbox", { name: "It was played with the mission you planned" });
  assert.ok(await planned.isChecked());
  await page.getByRole("radio", { name: "The Lamplighters" }).check();
  await inspect("record-mission");
  const sent = [];
  const battles = [battle({ ...CONFIRMED, mission_name: "The last lamp" })];
  api["POST campaigns/war/battles"] = async (response, request) => {
    sent.push(await bodyOf(request));
    serveCampaign({ battles });
    send(response, 200, battles[0]);
  };
  await page.getByRole("button", { name: "Record this game" }).tap();

  const row = page.getByRole("link", { name: "The last lamp The mission, as it was that day" });
  await row.waitFor();
  assert.equal(sent[0].has_mission, true);
  await inspect("game-with-mission");
  await row.tap();
  await heading("The last lamp", 1).waitFor();
  await page.getByText("Rescue · A flooded market · 30 × 22″ · 4 turns").waitFor();
  await page.getByText("The water rises").waitFor();
  await page.getByText("Dashed pieces were not measured then.").waitFor();
  await heading("On the board", 2).waitFor();
  assert.equal(await page.locator(".board .piece").count(), 3);
  // Nothing here can be changed, or concerns what the group owns now.
  assert.equal(await page.getByText("You own").count(), 0);
  assert.equal(await page.getByRole("link", { name: "Change the board" }).count(), 0);
  await inspect("played-mission");
  await page.locator("main").getByRole("link", { name: "Ninth Cog beat The Lamplighters" }).tap();
  await row.waitFor();
  await section("Chronicle").tap();
  await page.getByText(/2026.*Mission: The last lamp/).waitFor();

  // A correction can take the mission off.
  serveCampaign({ battles: [battle({ mission_name: "The last lamp" })] });
  api["PUT campaigns/war/battles/battle"] = async (response, request) => {
    sent.push(await bodyOf(request));
    serveCampaign({ battles: [battle({ reported_by_id: "user" })] });
    response.writeHead(204).end();
  };
  await page.goto(`${address}/campaigns/war/games/battle`);
  await page.getByRole("link", { name: "Correct it" }).tap();
  await page.getByRole("checkbox", { name: "It was played with the mission “The last lamp”" }).uncheck();
  await page.getByRole("button", { name: "Save the correction" }).tap();
  await page.getByText("This counts once another player confirms it.").waitFor();
  assert.equal(sent[1].has_mission, false);
  assert.equal(await row.count(), 0);
  assert.deepEqual(problems, []);
});

/** A war over two systems: three planets are taken, one of them twice, and one game is a draw. */
const FAR = "DHH5-ZZQ1-M04T";
const WAR = [
  ["first", `${START}.1`, "side_a"], ["far", `${FAR}.1`, "side_b"], ["siege", `${START}.1`, "side_b"], ["retaken", `${START}.1`, "side_b"], ["drawn", `${FAR}.2`, "draw"],
].map(([id, place, outcome], index) => battle({ id, place, outcome, ...CONFIRMED, reported_at: 1_798_400_000 + index * 86_400, confirmed_at: 1_798_400_100 + index * 86_400 }));
const event = () => page.locator(".told");
const slider = () => page.getByRole("slider", { name: "Game" });
const standing = (name) => page.locator(".holds li", { hasText: name }).locator("b").textContent();
/** The colours of the planets of the system where the game is that shows, and which of them it was about. */
const beads = () => page.locator(".worlds i").evaluateAll((all) => ({
  held: all.map((one) => one.style.getPropertyValue("--by")).filter(Boolean),
  here: all.findIndex((one) => one.classList.contains("here")),
}));
/** Waits until the planets of a system in the view have these colours. The view writes its names again in its next picture. */
const dotsAre = (system, colours) => page.waitForFunction(([system, colours]) => {
  const name = [...document.querySelectorAll(".dotted")].find((one) => one.textContent === system);
  if (!name) return false;
  const found = [...name.querySelectorAll("i > i")].map((one) => one.style.getPropertyValue("--by"));
  return found.length > 0 && found.filter(Boolean).join() === colours.join();
}, [system, colours]);

test("the war plays back game by game, and shows who held what then", async () => {
  // A report that nobody confirmed is not part of it.
  serveCampaign({ next_games: [PLAN], battles: [battle({ id: "open", reported_at: 1_799_000_000 }), ...WAR.toReversed()] });
  await page.goto(`${address}/campaigns/war`);
  await page.getByRole("link", { name: "Replay the war" }).tap();
  await stars();
  await event().getByText("5 games in 2 systems").waitFor();
  assert.equal(await slider().getAttribute("max"), "5");
  await dotsAre("Firstlight", []);
  assert.equal(await page.locator(".dotted").count(), 2);
  await inspect("replay-start");

  await page.getByRole("button", { name: "One game on" }).tap();
  await heading("The war begins", 1).waitFor();
  await event().getByText("You take Firstlight I").waitFor();
  assert.deepEqual([await standing("You"), await standing("Bram")], ["1", "0"]);
  assert.deepEqual(await beads(), { held: ["#58b2ff"], here: 0 });
  assert.equal(await page.locator(".worlds span").textContent(), "Firstlight");

  await slider().fill("4");
  await heading("You are driven out", 1).waitFor();
  assert.deepEqual([await standing("You"), await standing("Bram")], ["0", "2"]);
  assert.equal(await slider().getAttribute("aria-valuetext"), "Game 4 of 5: Bram takes Firstlight I");
  assert.deepEqual(await beads(), { held: ["#ff8a5c"], here: 0 });
  // Among the planets, no name of a star is in the way.
  await page.waitForFunction(() => [...document.querySelectorAll(".dotted")].every((one) => one.style.visibility === "hidden"));
  await inspect("replay");
  await page.setViewportSize(PHONE);

  // The way back from the report leads to the same game.
  await event().getByRole("link", { name: "Bram takes Firstlight I from you" }).tap();
  await page.waitForURL("**/games/retaken");
  await page.goBack();
  await heading("You are driven out", 1).waitFor();
  assert.equal(await slider().inputValue(), "4");
  await slider().press("ArrowRight");
  await heading("The latest battle", 1).waitFor();
  await event().getByText("A draw over").waitFor();
  await page.getByRole("button", { name: "One game on" }).tap();
  await heading("Bram leads the war", 1).waitFor();
  await event().getByText("Fought over the most").waitFor();
  await dotsAre("Firstlight", ["#ff8a5c"]);
  await inspect("replay-end");
  await page.setViewportSize(PHONE);
  assert.ok(await page.getByRole("button", { name: "One game on" }).isDisabled());

  // Afterwards, the galaxy is as it is now.
  await section("Galaxy").tap();
  await heading("Ninth Cog against The Lamplighters", 1).waitFor();
  await page.waitForFunction(() => document.querySelectorAll(".dotted").length === 0);
  assert.deepEqual(problems, []);
});

test("the replay plays by itself until the end, and stops for a hand", async () => {
  serveCampaign({ battles: WAR.slice(0, 3).toReversed() });
  await page.goto(`${address}${GALAXY}/replay`);
  await page.getByRole("button", { name: "Play" }).tap();
  await heading("The war begins", 1).waitFor();
  await event().getByText("Bram takes").waitFor();
  await page.getByRole("button", { name: "One game back" }).tap();
  await page.getByRole("button", { name: "Play" }).waitFor();
  await page.waitForTimeout(5600);
  await heading("The war begins", 1).waitFor();
  await page.getByRole("button", { name: "Play" }).tap();
  await event().getByText("Bram wins on Firstlight I").waitFor();
  await heading("Nobody is ahead", 1).waitFor();
  await page.getByRole("button", { name: "Watch again" }).tap();
  await event().getByText("3 games in 2 systems").waitFor();
  await page.getByRole("button", { name: "Pause" }).waitFor();
  // It starts by itself for everyone who did not ask for less motion.
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.reload();
  await heading("The war begins", 1).waitFor();
  await page.getByRole("button", { name: "Pause" }).waitFor();
  assert.deepEqual(problems, []);
});

test("a result that is taken back leaves the replay, which stays where it is", async () => {
  serveCampaign({ battles: WAR.toReversed() });
  await page.goto(`${address}${GALAXY}/replay`);
  await slider().fill("4");
  await heading("You are driven out", 1).waitFor();
  serveCampaign({ battles: WAR.filter(({ id }) => id !== "siege").toReversed() });
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange", { bubbles: true })));
  await event().getByText("Bram wins on Firstlight I").waitFor();
  assert.equal(await slider().getAttribute("aria-valuetext"), "Game 3 of 4: Bram wins on Firstlight I");
  assert.deepEqual([await standing("You"), await standing("Bram")], ["1", "1"]);
  assert.deepEqual(problems, []);
});

test("the replay only says that a system falls when all of its planets do", async () => {
  // Five planets, of which three are more than half.
  const battles = [1, 2, 3, 4, 5].map((planet, index) => battle({
    id: `planet-${planet}`, place: `${START}.${planet}`, outcome: "side_a", ...CONFIRMED,
    reported_at: 1_798_400_000 + index * 86_400, confirmed_at: 1_798_400_100 + index * 86_400,
  }));
  serveCampaign({ next_games: [PLAN], battles: battles.toReversed() });
  await page.goto(`${address}${GALAXY}/replay`);
  await stars();
  await event().getByText("5 games in 1 system").waitFor();
  await slider().fill("3");
  await event().getByText("You take Firstlight III").waitFor();
  assert.equal(await page.getByText("Firstlight falls").count(), 0);
  assert.deepEqual(await beads(), { held: Array(3).fill("#58b2ff"), here: 2 });
  await slider().fill("5");
  await heading("Firstlight falls", 1).waitFor();
  await event().getByText("You hold all 5 planets now").waitFor();
  await inspect("replay-falls");
  assert.deepEqual(problems, []);
});

test("without 3D, the replay is a list of what changed", async () => {
  await page.route("**/galaxy_bg.wasm", (route) => route.abort());
  serveCampaign({ battles: WAR.toReversed() });
  await page.goto(address + GALAXY);
  await page.getByRole("link", { name: "Replay the war" }).tap();
  await page.getByText("What every game changed, from the start.").waitFor();
  const rows = page.locator(".changes").getByRole("listitem");
  assert.equal(await rows.count(), 5);
  assert.match(await rows.nth(3).textContent(), /Bram took Firstlight I from you\./);
  await inspect("replay-flat");
  await page.setViewportSize(PHONE);
  await rows.first().getByRole("link").tap();
  await page.waitForURL("**/games/first");
  assert.deepEqual(problems, []);
});

test("before the first game, there is nothing to replay", async () => {
  serveCampaign({ battles: [battle()] });
  await page.goto(address + GALAXY);
  await heading("Ember war", 1).waitFor();
  assert.equal(await page.getByRole("link", { name: "Replay the war" }).count(), 0);
  await page.goto(`${address}${GALAXY}/replay`);
  await page.getByText("There is nothing to replay yet.").waitFor();
  assert.deepEqual(problems, []);
});
