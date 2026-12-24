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

const connected = (response) => response.writeHead(200, JSON_TYPE).end('{"ok":true}');

let server;
let address;
let browser;
let page;
let problems;
/** Answers requests to the API. */
let api;

before(async () => {
  await mkdir(PICTURES, { recursive: true });
  const index = await readFile(new URL("index.html", APP));
  server = createServer(async (request, response) => {
    const { pathname } = new URL(request.url, "http://localhost");
    if (pathname.startsWith("/api/")) return api(response);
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
  api = connected;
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
    small: [...document.querySelectorAll("button, nav a")]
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
  api = (response) => { answer = response; };
  await page.goto(address);
  await page.getByText("Loading the server's state").waitFor();
  await inspect("loading");

  answer.writeHead(500, JSON_TYPE).end('{"code":"internal","message":"The cogitator is on fire."}');
  await page.getByRole("alert").getByText("The cogitator is on fire.").waitFor();
  await inspect("error");

  // As from a proxy that cannot reach the server.
  api = (response) => response.writeHead(502).end("Bad gateway");
  await page.getByRole("button", { name: "Try again" }).tap();
  await page.getByRole("alert").getByText("The server did not answer.").waitFor();

  api = connected;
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

test("the page says so if the app cannot start", async () => {
  await page.route("**/*.wasm", (route) => route.abort());
  await page.goto(address);
  await page.getByText("Mimir could not start.").waitFor();
});
