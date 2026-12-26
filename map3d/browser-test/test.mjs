// Opens the built map in a real browser and checks that it loads, draws and reacts to touch.
// Usage: node test.mjs [chrome | msedge | firefox | webkit]

import assert from "node:assert/strict";
import { mkdir, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, firefox, webkit } from "playwright-core";

const PAGE = new URL("../", import.meta.url);
const PICTURES = new URL("./pictures/", import.meta.url);
const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".json": "application/json",
  ".wasm": "application/wasm",
};
const SCREEN = { width: 412, height: 915 };
/** Milliseconds. Generous, because CI computers draw without a graphics chip. */
const PATIENCE = 60_000;

const browserName = process.argv[2] ?? "chrome";

function launch() {
  if (browserName === "firefox") {
    // Without a window, it cannot draw on a computer without a graphics chip.
    return firefox.launch({ headless: false });
  }
  if (browserName === "webkit") return webkit.launch();
  // Draws on the processor, so that the result does not depend on the computer.
  const args = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];
  return chromium.launch({ channel: browserName, args });
}

const server = createServer(async (request, response) => {
  let { pathname } = new URL(request.url, "http://localhost");
  if (pathname === "/") pathname = "/index.html";
  // Browsers ask for an icon on their own.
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
const browser = await launch();
const page = await browser.newPage({ viewport: SCREEN, hasTouch: true });
page.setDefaultTimeout(PATIENCE);

const problems = [];
page.on("pageerror", (error) => problems.push(`error: ${error.message}`));
page.on("console", (message) => {
  if (message.type() === "error") problems.push(`console: ${message.text()}`);
});
page.on("response", (response) => {
  if (response.status() >= 400) problems.push(`${response.status()}: ${response.url()}`);
});

await page.addInitScript(() => {
  window.mapEvents = [];
  window.addEventListener("map3d", ({ detail }) => window.mapEvents.push(detail));
});

/** Waits for an event from the map, and forgets the ones before it. */
async function event(type) {
  const found = await page.waitForFunction((type) => {
    const index = window.mapEvents.findIndex((event) => event.type === type);
    if (index >= 0) return window.mapEvents.splice(0, index + 1).at(-1);
    // The page hides the bar when it shows an error.
    if (!document.getElementById("progress")?.hidden) return undefined;
    return { type: "failed", message: document.getElementById("status").textContent };
  }, type);
  const detail = await found.jsonValue();
  assert.equal(detail.type, type, detail.message);
  return detail;
}

/** Lets the camera arrive. Slow computers need more time, because it moves with each frame. */
async function settle() {
  await page.evaluate(async () => {
    const start = performance.now();
    for (let frames = 0; frames < 40 || performance.now() - start < 1200; frames++) {
      await new Promise((next) => { requestAnimationFrame(next); });
    }
  });
}

/** Takes a picture and describes its middle: the share of lit pixels, and the average colour. */
async function look(name) {
  const picture = await page.screenshot({
    path: fileURLToPath(new URL(`${browserName}-${name}.png`, PICTURES)),
  });
  return page.evaluate(async (base64) => {
    const bytes = Uint8Array.from(atob(base64), (letter) => letter.charCodeAt(0));
    const image = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const size = Math.round(image.width / 2);
    const canvas = new OffscreenCanvas(size, size).getContext("2d");
    canvas.drawImage(image, (size - image.width) / 2, (size - image.height) / 2);
    const { data } = canvas.getImageData(0, 0, size, size);
    const sums = [0, 0, 0];
    let lit = 0;
    for (let at = 0; at < data.length; at += 4) {
      const colour = data.subarray(at, at + 3);
      if (Math.max(...colour) > 40) lit += 1;
      colour.forEach((value, channel) => { sums[channel] += value; });
    }
    const pixels = data.length / 4;
    return { lit: lit / pixels, colour: sums.map((sum) => sum / pixels) };
  }, picture.toString("base64"));
}

async function step(name, check) {
  const start = performance.now();
  await check();
  console.log(`ok: ${name} (${((performance.now() - start) / 1000).toFixed(1)} s)`);
}

try {
  await step("the map loads and generates every planet", async () => {
    await page.goto(`http://127.0.0.1:${server.address().port}/`);
    await event("ready");
    await event("complete");
    await page.locator("#loading.done").waitFor({ state: "attached" });
    await page.getByRole("button", { name: "Measure speed", exact: true }).waitFor();
  });

  await step("each planet is drawn, and looks different", async () => {
    await settle();
    await look("system");
    const seen = [];
    for (let index = 0; ; index++) {
      // The page and this import share one copy of the module.
      await page.evaluate(async (index) => {
        (await import("./pkg/map3d.js")).selectPlanet(index);
      }, index);
      const type = await page.evaluate(() =>
        window.mapEvents.findLast(({ type }) => type.endsWith("selected")).type);
      if (type === "deselected") break;
      const { name } = await event("selected");
      await page.getByRole("heading", { name }).waitFor();
      await settle();
      const { lit, colour } = await look(name.toLowerCase().replaceAll(" ", "-"));
      console.log(`  ${name}: ${(lit * 100).toFixed(0)}% lit, colour ${colour.map(Math.round)}`);
      assert.ok(lit > 0.3, `${name} cannot be seen`);
      for (const other of seen) {
        const difference = Math.hypot(...colour.map((value, at) => value - other.colour[at]));
        assert.ok(difference > 5, `${name} looks the same as ${other.name}`);
      }
      seen.push({ name, colour });
    }
    assert.ok(seen.length > 1, "there should be several planets");
  });

  await step("a tap selects a planet, and the button goes back", async () => {
    await settle();
    const panel = page.locator("#planet");
    await panel.waitFor({ state: "hidden" });
    // Looks for a planet, as its place on the screen depends on the view.
    search: for (let y = 200; y <= 700; y += 40) {
      for (let x = 40; x < SCREEN.width; x += 40) {
        await page.touchscreen.tap(x, y);
        if (await panel.isVisible()) break search;
      }
    }
    assert.ok(await panel.isVisible(), "no tap selected a planet");
    await page.getByRole("button", { name: "System" }).tap();
    await panel.waitFor({ state: "hidden" });
  });

  await step("the galaxy shows its stars, and a tap flies to one", async () => {
    await page.getByRole("button", { name: "Galaxy" }).tap();
    await event("entered");
    await settle();
    const { lit } = await look("galaxy");
    assert.ok(lit > 0.02, "the galaxy cannot be seen");
    const galaxy = page.getByRole("button", { name: "Galaxy" });
    search: for (let y = 200; y <= 700; y += 40) {
      for (let x = 40; x < SCREEN.width; x += 40) {
        await page.touchscreen.tap(x, y);
        if (await galaxy.isEnabled()) break search;
      }
    }
    const { index } = await event("entered");
    assert.ok(index >= 0, "no tap reached a star");
    await event("complete");
    await settle();
    await look("other-system");
  });

  await step("the map can rest, and show another campaign elsewhere", async () => {
    await page.evaluate(async () => {
      const map = await import("./pkg/map3d.js");
      map.pause();
      const place = document.getElementById("stage");
      const other = place.cloneNode();
      const sample = await (await fetch("sample.json")).json();
      sample.systems.length = 2;
      place.replaceWith(other);
      window.mapEvents.length = 0;
      map.open(other, JSON.stringify(sample), true);
    });
    await event("ready");
    await look("two-stars");
    await page.evaluate(async () => (await import("./pkg/map3d.js")).enterSystem(0));
    await event("complete");
  });

  await step("the map comes back after the graphics chip was taken away", async () => {
    await page.evaluate(async () => {
      window.mapEvents.length = 0;
      const gl = document.querySelector("canvas").getContext("webgl2");
      const chip = gl.getExtension("WEBGL_lose_context");
      const lost = new Promise((next) => {
        gl.canvas.addEventListener("webglcontextlost", next, { once: true });
      });
      chip.loseContext();
      await lost;
      // The browser only allows this once the event is over.
      setTimeout(() => chip.restoreContext());
    });
    await event("complete");
    await page.evaluate(async () => (await import("./pkg/map3d.js")).selectPlanet(0));
    await settle();
    const { lit } = await look("restored");
    assert.ok(lit > 0.3, "the planet cannot be seen");
  });

  assert.deepEqual(problems, []);
} catch (error) {
  await look("failure").catch(() => {});
  for (const problem of problems) console.error(problem);
  console.error(error);
  process.exitCode = 1;
} finally {
  await browser.close();
  server.close();
}
