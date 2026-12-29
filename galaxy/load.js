// Loads the galaxy once for a page.
const WASM = new URL('./pkg/galaxy_bg.wasm', import.meta.url);

let loading;

export function load() {
  loading ??= start().catch((error) => {
    // The next try starts over.
    loading = undefined;
    throw error;
  });
  return loading;
}

async function start() {
  const [galaxy, compiled] = await Promise.all([
    import('./pkg/galaxy.js'),
    WebAssembly.compileStreaming(fetch(WASM)),
  ]);
  await galaxy.default({ module_or_path: compiled });
  return galaxy;
}
