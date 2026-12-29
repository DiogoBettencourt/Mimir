// Opens the built galaxy in a real browser, and checks that it is the same galaxy as everywhere
// else, that it draws, and that it can be flown through.
// Usage: node galaxy.mjs [chrome | msedge]

import assert from "node:assert/strict";
import { mkdir, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const PAGE = new URL("../../galaxy/", import.meta.url);
const PICTURES = new URL("./pictures/", import.meta.url);
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

const server = createServer(async (request, response) => {
  let { pathname } = new URL(request.url, "http://localhost");
  if (pathname === "/") pathname = "/index.html";
  if (pathname === "/favicon.ico") return response.writeHead(204).end();
  try {
    const file = await readFile(new URL(`.${pathname}`, PAGE));
    response.setHeader("content-type", TYPES[extname(pathname)] ?? "text/plain");
    return response.end(file);
  } catch {
    return response.writeHead(404).end();
  }
});
await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
await mkdir(PICTURES, { recursive: true });

// Draws on the processor, so that the result does not depend on the computer.
const args = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];
const browser = await chromium.launch(
  process.env.CHROMIUM
    ? { executablePath: process.env.CHROMIUM, args }
    : { channel: process.argv[2] ?? "chrome", args },
);
// Without motion it jumps instead of flying, which saves most of the time.
const page = await browser.newPage({
  viewport: { width: 412, height: 915 },
  hasTouch: true,
  reducedMotion: "reduce",
});
page.setDefaultTimeout(60_000);
const problems = [];
page.on("pageerror", (error) => problems.push(error.message));
page.on("console", (message) => {
  if (message.type() === "error") problems.push(message.text());
});

async function settled() {
  const stats = await page.waitForFunction(() => {
    const stats = globalThis.galaxy.stats();
    return stats.settled && !stats.flying ? stats : undefined;
  }, undefined, { polling: 200 });
  return stats.jsonValue();
}
const picture = (name) =>
  page.screenshot({ path: fileURLToPath(new URL(`galaxy-${name}.png`, PICTURES)) });

await page.goto(`http://127.0.0.1:${server.address().port}/`);
await page.waitForSelector("html[data-state=ready]");
const whole = await settled();
assert.ok(whole.stars > 30_000, `only ${whole.stars} stars`);
await picture("whole");

// The number in the test of stars.rs, which ran without a browser.
const source = await readFile(new URL("src/stars.rs", PAGE), "utf8");
const expected = source.match(/fingerprint\(&Shape::new\(\)\),\s*([\d_]+)/)[1].replaceAll("_", "");
assert.equal(await page.evaluate(() => globalThis.galaxy.fingerprint()), expected);

// Scrolling goes all the way down to one star, and selects it.
await page.mouse.move(120, 420);
for (let step = 0; step < 60; step++) {
  await page.mouse.wheel(0, -200);
  if (await page.isVisible("#system")) break;
  await settled();
}
await page.waitForSelector("#system:not([hidden])");
const near = await settled();
assert.ok(near.distance < 25, `still ${near.distance} light years away`);
assert.ok(near.stars > 20_000 && near.stars < 150_000, `${near.stars} stars`);
assert.ok(near.bytes < 5_000_000, `${near.bytes} bytes`);
await picture("star");

// Anyone can go to the same system by its address.
const address = await page.textContent("#address");
const name = await page.textContent("#name");
await page.click("#home");
assert.ok((await settled()).distance > 50_000);
assert.ok(await page.isHidden("#system"));
await page.fill("#where", address.toLowerCase());
await page.click("#find button:not([type])");
await page.waitForSelector("#system:not([hidden])");
assert.equal(await page.textContent("#name"), name);
assert.equal((await settled()).distance, 9);
assert.equal(await page.evaluate(() => globalThis.galaxy.visit("nowhere")), false);

// It comes back when the browser takes the graphics chip away.
await page.evaluate(() => {
  const gl = document.querySelector("canvas").getContext("webgl2");
  const chip = gl.getExtension("WEBGL_lose_context");
  chip.loseContext();
  setTimeout(() => chip.restoreContext(), 100);
});
await page.waitForTimeout(500);
await settled();
await picture("again");

assert.deepEqual(problems, []);
await browser.close();
server.close();
console.log(`The galaxy works. It made ${near.made} stars on the way to ${name}.`);
