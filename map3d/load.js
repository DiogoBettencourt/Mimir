// Loads the map once for a page, and gives it helpers. `fetched` can replace the download, to show
// its progress.
const WASM = new URL('./pkg/map3d_bg.wasm', import.meta.url);

let loading;

export function load(fetched = () => fetch(WASM)) {
  loading ??= start(fetched(WASM)).catch((error) => {
    // The next try starts over.
    loading = undefined;
    throw error;
  });
  return loading;
}

async function start(file) {
  const [map, compiled] = await Promise.all([
    import('./pkg/map3d.js'),
    WebAssembly.compileStreaming(file),
  ]);
  await map.default({ module_or_path: compiled });
  // Without helpers, the map generates its planets itself, only slower. The answers of a helper
  // are missed until the map is open, so they start then.
  let helped = false;
  return {
    ...map,
    open(...values) {
      map.open(...values);
      if (helped) return;
      helped = true;
      for (const worker of startWorkers()) {
        map.addWorker(worker);
        worker.postMessage(compiled);
      }
    },
  };
}

function startWorkers() {
  const count = Math.min(Math.max((navigator.hardwareConcurrency ?? 2) - 2, 1), 3);
  try {
    return Array.from({ length: count }, () =>
      new Worker(new URL('./worker.js', import.meta.url), { type: 'module' }));
  } catch {
    return [];
  }
}
