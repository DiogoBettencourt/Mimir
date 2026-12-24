// Starts the local server with the debug sign-in, which the normal server does not contain.

import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const wrangler = fileURLToPath(new URL("node_modules/wrangler/bin/wrangler.js", import.meta.url));
const server = spawn(process.execPath, [wrangler, "dev"], {
  cwd: fileURLToPath(new URL(".", import.meta.url)),
  env: { ...process.env, MIMIR_DEBUG_LOGIN: "1" },
  stdio: "inherit",
});
server.on("exit", (code) => process.exit(code ?? 1));
