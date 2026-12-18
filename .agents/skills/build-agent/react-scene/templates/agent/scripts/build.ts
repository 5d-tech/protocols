// Builds the agent's entrypoint into dist/agent.js, with Pi's image resizer
// (Photon) wasm beside it. Build the scene first; this builds only the agent.

import { join } from "node:path";
import { bundlePiAgent } from "@5d-tech/agent-core/build";

const root = join(import.meta.dir, "..");

await bundlePiAgent({
  entrypoint: join(root, "src", "server.ts"),
  outdir: join(root, "dist"),
});
console.log(`built ${join(root, "dist", "agent.js")}`);
