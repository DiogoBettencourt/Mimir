// Makes the pictures of planets that the first page shows before the real ones are drawn, and the
// first page that comes with the prototype. Run it when planets, ships or that page look different,
// after building the prototype for /mimir. Uses Chrome, or the browser in BROWSER, such as msedge.

import { readFile, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname } from "node:path";
import { chromium } from "playwright-core";

const SITE = new URL("../prototype/dist/", import.meta.url);
const PICTURES = new URL("../pictures/", import.meta.url);
const PROTOTYPE = new URL("../prototype/", import.meta.url);
const BASE = "/mimir/";
const TYPES = { ".css": "text/css", ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".webp": "image/webp" };
// The one for "sign-in" is the same as in src/front.rs.
const PLANETS = [
  { file: "sign-in", kind: "hive", seed: 117, colours: ["#ffc04d", "#ff4f6d"] },
  { file: "hive", kind: "hive", seed: 4 },
  { file: "death", kind: "death", seed: 45412 },
  { file: "ice", kind: "ice", seed: 4 },
  { file: "desert", kind: "desert", seed: 4 },
  { file: "forge", kind: "forge", seed: 4 },
];

const server = createServer(async (request, response) => {
  const name = new URL(request.url, "http://localhost").pathname.slice(BASE.length) || "index.html";
  try {
    const file = await readFile(new URL(name, SITE));
    response.writeHead(200, { "content-type": TYPES[extname(name)] ?? "text/plain" }).end(file);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
const address = `http://127.0.0.1:${server.address().port}${BASE}`;
const args = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];
const browser = await chromium.launch({ channel: process.env.BROWSER ?? "chrome", args });

/** A page that has the map, with the sharpness of a computer. */
async function open(path) {
  const page = await browser.newPage({ viewport: { width: 1600, height: 900 }, reducedMotion: "reduce" });
  page.setDefaultTimeout(120_000);
  await page.goto(address + path);
  return page;
}
const save = (where, picture) => writeFile(where, Buffer.from(picture.split(",")[1], "base64"));

const only = process.argv.slice(2);
for (const { file, colours, ...planet } of PLANETS.filter(({ file }) => !only.length || only.includes(file))) {
  const page = await open("404.html");
  const picture = await page.evaluate(async ([planet, colours]) => {
    document.body.replaceChildren();
    const place = document.body.appendChild(document.createElement("div"));
    place.style = "position: fixed; top: 0; left: 0; width: 1600px; height: 1600px;";
    const map = await loadMap();
    const complete = new Promise((done, stop) => {
      addEventListener("map3d", ({ detail: { type, message } }) => {
        if (type === "complete") done();
        if (type === "failed") stop(new Error(message));
      });
    });
    map.open(place, JSON.stringify([{ name: "", x: 12, y: 0, z: 0, radius: 1, ...planet }]), true);
    if (colours) map.setWars([{ planet: 0, colours }]);
    map.startAt(0);
    place.querySelector("canvas").style = "display: block; width: 100%; height: 100%;";
    await complete;
    map.resume();
    return (await copyMap(place.querySelector("canvas"))).toDataURL("image/webp", 0.8);
  }, [planet, colours]);
  await save(new URL(`${file}.webp`, PICTURES), picture);
  await page.close();
}

if (!only.length || only.includes("prototype")) {
  const page = await open("");
  await page.locator(".backdrop.ready").waitFor();
  const [html, planet, picture] = await page.evaluate(async () => {
    (await loadMap()).resume();
    const picture = (await copyMap(document.querySelector(".backdrop canvas"))).toDataURL("image/webp", 0.8);
    return [localStorage.getItem("first-page"), document.querySelector(".backdrop img").dataset.planet, picture];
  });
  await save(new URL("first-planet.webp", PROTOTYPE), picture);
  const first = JSON.stringify({ page: html.replaceAll(BASE, "{base}/"), planet }, null, 2);
  await writeFile(new URL("first-page.js", PROTOTYPE), `// Made by web/browser-test/pictures.mjs: the first page of the sample player.\nwindow.firstOfAll = ${first};\n`);
}
await browser.close();
server.closeAllConnections();
server.close();
