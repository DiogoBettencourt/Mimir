// Loads the map once for a page.
const WASM = new URL('./pkg/map3d_bg.wasm', import.meta.url);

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
  const [map, compiled] = await Promise.all([
    import('./pkg/map3d.js'),
    WebAssembly.compileStreaming(fetch(WASM)),
  ]);
  await map.default({ module_or_path: compiled });
  return map;
}
