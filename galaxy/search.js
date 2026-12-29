// Finds systems without holding up the page. In a worker, this file runs the search. On the page,
// it starts that worker, or runs the search itself in small pieces if there can be none.
import { load } from './load.js';

const COUNT = 30;
// Milliseconds after which it rests, until someone asks for more.
const PATIENCE = 2500;
const inWorker = typeof document === 'undefined';
// How long it works before it looks for a newer wish. The page also has to draw.
const PIECE = inWorker ? 40 : 6;

let current;

function begin(wish, setting, hear) {
  stop();
  const mine = { hear, time: 0 };
  current = mine;
  load().then((galaxy) => {
    if (current !== mine) return;
    mine.search = new galaxy.Search(setting, wish, COUNT);
    go(mine);
  }).catch(() => hear({ failed: true }));
}

function stop() {
  current?.search?.free();
  current = undefined;
}

function go(mine) {
  mine.until = mine.time + PATIENCE;
  piece(mine);
}

function piece(mine) {
  if (current !== mine) return;
  const start = performance.now();
  let done;
  do done = mine.search.step(20_000); while (!done && performance.now() - start < PIECE);
  mine.time += performance.now() - start;
  const rests = done || mine.time >= mine.until;
  mine.hear({ found: mine.search.found(), reached: mine.search.reached(), seen: mine.search.seen(), time: mine.time, done, rests });
  if (!rests) setTimeout(piece, 0, mine);
}

if (inWorker) {
  onmessage = ({ data }) => {
    if (data.wish !== undefined) begin(data.wish, data.setting, (news) => postMessage({ ...news, number: data.number }));
    else if (data.more) current && go(current);
    else stop();
  };
}

let worker;
let number = 0;
let listen;

/** The worker, or nothing if this page cannot have one. */
function helper() {
  if (worker !== undefined) return worker;
  try {
    worker = new Worker(new URL(import.meta.url), { type: 'module' });
    worker.onmessage = ({ data }) => { if (data.number === number) listen?.(data); };
    worker.onerror = () => {
      worker = null;
      again?.();
    };
  } catch {
    worker = null;
  }
  return worker;
}

let again;

/** Looks for something, and tells `hear` what it has found so far. A new search ends the last. */
export function find(wish, setting, hear) {
  number += 1;
  listen = hear;
  // In case the worker turns out not to start.
  again = () => begin(wish, setting, hear);
  if (helper()) worker.postMessage({ wish, setting, number });
  else again();
}

/** Goes on after it has rested. */
export function more() {
  if (worker) worker.postMessage({ more: true });
  else if (current) go(current);
}

export function end() {
  number += 1;
  again = undefined;
  if (worker) worker.postMessage({});
  else stop();
}
