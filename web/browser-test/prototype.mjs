// Opens the prototype as GitHub Pages serves it: in a folder, without a server, and with 404.html
// for every address that has no file. Uses Chrome, or the browser in BROWSER, such as msedge.

import assert from "node:assert/strict";
import { mkdir, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const SITE = new URL("../prototype/dist/", import.meta.url);
const PICTURES = new URL("./pictures/", import.meta.url);
const BASE = process.env.BASE ?? "/mimir/";
const TYPES = {
  ".css": "text/css", ".html": "text/html", ".js": "text/javascript",
  ".wasm": "application/wasm", ".webp": "image/webp", ".woff2": "font/woff2",
};
const PHONE = { width: 412, height: 915 };
const WIDE = { width: 1440, height: 900 };

let server;
let origin;
let browser;

before(async () => {
  await mkdir(PICTURES, { recursive: true });
  const missing = await readFile(new URL("404.html", SITE));
  server = createServer(async (request, response) => {
    const { pathname } = new URL(request.url, "http://localhost");
    const name = pathname === BASE ? "index.html" : pathname.slice(BASE.length);
    try {
      if (!pathname.startsWith(BASE)) throw new Error("outside of the folder");
      const file = await readFile(new URL(name, SITE));
      response.writeHead(200, { "content-type": TYPES[extname(name)] ?? "text/plain" }).end(file);
    } catch {
      response.writeHead(404, { "content-type": "text/html" }).end(missing);
    }
  });
  await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
  origin = `http://127.0.0.1:${server.address().port}`;
  const args = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];
  browser = await chromium.launch({ channel: process.env.BROWSER ?? "chrome", args });
});

after(async () => {
  await browser?.close();
  server.closeAllConnections();
  server.close();
});

/** A browser of its own, with a list of what goes wrong in it. */
async function open(viewport, { drawn = false } = {}) {
  const context = await browser.newContext({ viewport, hasTouch: viewport === PHONE, reducedMotion: "reduce" });
  context.setDefaultTimeout(40_000);
  // Filling in the pixels of the 3D views takes long without a graphics chip.
  if (!drawn) {
    await context.addInitScript(() => {
      for (const name of ["drawArrays", "drawElements", "generateMipmap"]) WebGL2RenderingContext.prototype[name] = () => {};
    });
  }
  const problems = [];
  const listen = (page) => {
    page.on("pageerror", (error) => problems.push(`${page.url()}: ${error.message}`));
    page.on("response", (response) => {
      // Links into the app come with this status, and work.
      if (response.status() >= 400 && !response.request().isNavigationRequest()) problems.push(`${response.status()} ${response.url()}`);
    });
  };
  context.on("page", listen);
  return { context, problems };
}

/** Waits until nothing on the page is loading any more. */
const loaded = (page) => page.waitForFunction(() => !document.getElementById("start") && document.querySelector("h1") && ![...document.querySelectorAll("[role=status]")].some((one) => one.textContent.startsWith("Loading") || one.closest("#start")));

for (const [size, viewport] of [["phone", PHONE], ["wide", WIDE]]) {
  test(`every page opens from its own address, ${size}`, async () => {
    const { context, problems } = await open(viewport);
    const found = [BASE];
    const known = new Set(found);
    const kinds = new Map();
    const page = await context.newPage();
    for (const path of found) {
      await page.goto(origin + path);
      await loaded(page).catch(() => assert.fail(`${path} does not finish loading`));
      const { title, failed, wide, links } = await page.evaluate(() => ({
        title: document.querySelector("h1").textContent,
        failed: [...document.querySelectorAll("[role=alert]")].map((one) => one.textContent).filter((text) => text.startsWith("Could not load")),
        wide: document.documentElement.scrollWidth > innerWidth,
        links: [...document.querySelectorAll("a[href]")].map((link) => new URL(link.href)).filter((url) => url.origin === location.origin).map((url) => url.pathname + url.search),
      }));
      assert.notEqual(title, "Not found", path);
      assert.deepEqual(failed, [], path);
      assert.ok(!wide, `${path} is wider than the screen`);
      for (const link of links) {
        assert.ok(link.startsWith(BASE), `${path} leads out of the prototype, to ${link}`);
        if (link.includes("view.html") || known.has(link)) continue;
        // Two of each kind of page are enough, such as two teams.
        const kind = link.replace(/=[^&]*/g, "=").replace(/\/(campaigns|galaxy|factions|games|teams|operatives|stories|sheets|missions|wars)\/(?!search|replay|settings|new|edit)[^/?]+/g, "/$1/:id");
        const before = kinds.get(kind) ?? 0;
        if (before === 2) continue;
        kinds.set(kind, before + 1);
        known.add(link);
        found.push(link);
      }
    }
    assert.ok(kinds.size > 30, `only ${kinds.size} kinds of pages`);
    assert.deepEqual(problems, []);
    await context.close();
  });
}

test("the first page that comes with the prototype is the one that the app shows", async () => {
  const { context, problems } = await open(WIDE);
  const page = await context.newPage();
  await page.goto(origin + BASE);
  await loaded(page);
  const [given, own] = await page.evaluate(() => [window.firstPage, localStorage.getItem("first-page")]);
  assert.equal(given, own, "run pictures.mjs again");
  assert.deepEqual(problems, []);
  await context.close();
});

test("the sample data can be used, by each player", async () => {
  const { context, problems } = await open(PHONE);
  const page = await context.newPage();
  await page.goto(origin + BASE);
  await page.getByRole("link", { name: "Open Sample War", exact: true }).click();
  await page.waitForURL(`**${BASE}wars/war-war`);
  await page.getByRole("link", { name: /^Sample campaign/ }).click();
  await page.waitForURL(`**${BASE}campaigns/war`);
  await page.getByRole("navigation").getByRole("link", { name: "Chronicle", exact: true }).click();
  await page.waitForURL(`**${BASE}campaigns/war/chronicle`);
  assert.equal(await page.locator("nav [aria-current=page]").textContent(), "Chronicle");
  await page.goto(`${origin}${BASE}campaigns/war/write`);
  await page.getByLabel("Title").fill("A new sample");
  await page.locator("main textarea").first().fill("Sample text.");
  const picture = await readFile(new URL("../pictures/hive.webp", import.meta.url));
  await page.getByLabel("Add pictures").setInputFiles({ name: "hive.webp", mimeType: "image/webp", buffer: picture });
  await page.getByLabel("What picture 1 shows").fill("A sample hive");
  await page.locator("main form button[type=submit]").click();
  await page.getByRole("heading", { name: "A new sample" }).waitFor();
  const isShown = () => page.waitForFunction(() => document.querySelector("img[alt='A sample hive']")?.naturalWidth > 0);
  await isShown();
  // A faction can be added, and one that is still needed stays.
  await page.goto(`${origin}${BASE}campaigns/war/edit-faction`);
  await page.getByLabel("Name").fill("Sample choir");
  await page.locator("input[type=file]").setInputFiles({ name: "hive.webp", mimeType: "image/webp", buffer: picture });
  await page.getByRole("img", { name: "The icon" }).waitFor();
  await page.getByRole("button", { name: "Add this faction" }).click();
  await page.getByRole("heading", { name: "Sample choir" }).waitFor();
  await page.waitForFunction(() => document.querySelector("main img.emblem")?.naturalWidth > 0);
  const refused = await page.evaluate(async () => (await fetch("/api/campaigns/war/factions/war-faction-3", { method: "DELETE" })).status);
  assert.equal(refused, 409);
  await page.goto(`${origin}${BASE}campaigns/war/chronicle/stories`);
  await page.getByRole("link", { name: /A new sample/ }).click();
  // It is still there after loading again, for others too.
  const bar = page.getByRole("complementary", { name: "Prototype" });
  await bar.getByRole("combobox").selectOption("A");
  await page.getByRole("heading", { name: "A new sample" }).waitFor();
  await isShown();
  await page.goto(`${origin}${BASE}account`);
  await page.getByText("Signed in as Sample friend A").waitFor();
  await page.getByRole("button", { name: "Sign out" }).click();
  await page.getByRole("button", { name: "Continue with Discord" }).click();
  await page.getByRole("link", { name: "Open Sample War", exact: true }).waitFor();
  assert.equal(new URL(page.url()).pathname, BASE);
  await bar.getByRole("button").click();
  // It leads to the address that the page has already, so only loading tells that it is done.
  await Promise.all([page.waitForEvent("load"), bar.getByRole("button").click()]);
  assert.equal(page.url(), origin + BASE);
  await page.goto(`${origin}${BASE}campaigns/war/chronicle/stories`);
  await loaded(page);
  assert.equal(await page.getByText("A new sample").count(), 0);
  // A campaign that only a friend is in so far.
  await page.goto(`${origin}${BASE}wars/other-war`);
  await page.getByRole("button", { name: "Join Sample campaign to join" }).click();
  await page.waitForURL(`**${BASE}campaigns/other`);
  await page.getByRole("link", { name: "Add a kill team" }).waitFor();
  assert.deepEqual(problems, []);
  await context.close();
});

test("a phone shows the view of a computer, and the other way round", async () => {
  for (const [name, viewport, other, width] of [["phone", PHONE, "computer", 1440], ["wide", WIDE, "phone", 412]]) {
    const { context, problems } = await open(viewport, { drawn: true });
    const page = await context.newPage();
    await page.goto(`${origin}${BASE}campaigns/war`);
    await page.locator(".sky.galaxy.ready").waitFor({ timeout: 60_000 });
    await page.screenshot({ path: fileURLToPath(new URL(`prototype-${name}.png`, PICTURES)) });
    await page.getByRole("link", { name: `See it on a ${other}` }).click();
    const frame = page.frameLocator("iframe");
    await frame.locator(".sky.galaxy.ready").waitFor({ timeout: 60_000 });
    const inside = page.frame("mimir-view");
    assert.equal(await inside.evaluate(() => innerWidth), width);
    assert.equal(new URL(inside.url()).pathname, `${BASE}campaigns/war`);
    await page.screenshot({ path: fileURLToPath(new URL(`prototype-${name}-shows-${other}.png`, PICTURES)) });
    await page.getByRole("link", { name: "This screen" }).click();
    await page.waitForURL(`**${BASE}campaigns/war`);
    assert.deepEqual(problems, []);
    await context.close();
  }
});
