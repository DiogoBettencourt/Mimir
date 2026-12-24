// Generates planets away from the page, so that the map keeps moving.
import init, { WorkerBake } from './pkg/map3d.js';

/** Milliseconds of work between looking for new messages. */
const SLICE = 50;

let ready;
let work = Promise.resolve();
let latest;
let paused = false;
let resume;

self.addEventListener('message', async ({ data }) => {
  // The first message holds the compiled map.
  if (data instanceof WebAssembly.Module) {
    ready = init({ module_or_path: data });
    await ready;
    self.postMessage('ready');
  } else if ('paused' in data) {
    paused = data.paused;
    resume?.();
  } else {
    latest = data.number;
    work = work.then(() => generate(data));
  }
});

/** Generates one planet, unless a newer one is wanted instead. */
async function generate({ number, kind, seed, fine }) {
  await ready;
  const bake = new WorkerBake(kind, seed, fine);
  let until = performance.now() + SLICE;
  while (number === latest && !bake.isDone()) {
    const part = bake.step();
    if (part) {
      const buffers = part.slice(1).map((array) => array.buffer);
      self.postMessage([number, bake.isDone(), part], buffers);
    }
    if (performance.now() >= until) {
      await new Promise((next) => { setTimeout(next); });
      while (paused) await new Promise((next) => { resume = next; });
      until = performance.now() + SLICE;
    }
  }
  bake.free();
}
