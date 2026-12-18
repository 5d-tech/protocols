// {{TITLE}}: a Pi agent with a scene. Built to dist/agent.js, the agent
// file's entrypoint (`bun run build`); `bun src/server.ts` also runs it from
// source.
//
// The model gets Pi's tools, the runtime's tools, `ask_user` and `decline`,
// and the scene tools of `@portal-protocol/core/pi` (`show_scene`,
// `update_scene`, `scene_view`, `show_html`). SOUL.md and SYSTEM.md are its
// instructions. OPENING.md is the prompt it answers to open each new
// session: it installs the scene and sends the first state.

import { existsSync, mkdtempSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  agrtPublish,
  FilesRootStore,
  filesRootFrom,
  followPublishSpool,
} from "@5d-tech/agent-core";
import {
  connectPiRuntime,
  context,
  createAxeAgent,
  files,
  interaction,
  modelFacts,
  promptFiles,
  runtimeTools,
  streamRetry,
} from "@5d-tech/agent-core/pi";
import { bearerTokenFromEnv, parseJsonText } from "@portal-protocol/core/v1";
import { DiskFileStore } from "@portal-protocol/core/v1/node";

/** The agent folder: the parent of src/ or of dist/. */
const bundleRoot = join(dirname(fileURLToPath(import.meta.url)), "..");

/** The session files folder the host names; none for a local run. */
const filesRoot = filesRootFrom(process.env);

/** The session file options. With a files folder, each file the store
 * writes is published to the host (`agrt files publish`) before the server
 * announces it. Without one, files live in a temp folder. */
function sessionFiles() {
  if (filesRoot === undefined)
    return {
      files: { store: new DiskFileStore(join(tmpdir(), "{{NAME}}-files")) },
    };
  const store = new FilesRootStore(filesRoot, { publish: agrtPublish });
  return {
    files: { store },
    filesRoot,
    localFile: (path: string, sha256?: string) => store.localPath(path, sha256),
  };
}

const manifest = parseJsonText(
  await readFile(join(bundleRoot, "agent.json"), "utf8"),
);
const opening = (
  await readFile(join(bundleRoot, "OPENING.md"), "utf8").catch(() => "")
).trim();

const agent = createAxeAgent({
  name: "{{NAME}}",
  runtime: await connectPiRuntime(process.env, manifest),
  bearerToken: bearerTokenFromEnv(process.env),
  systemPrompt: await promptFiles(bundleRoot),
  openingPrompt: opening || undefined,
  // Pi's tools and `show_scene` paths resolve against the agent folder.
  cwd: bundleRoot,
  // Pi's own config folder: private, so ~/.pi stays out of the agent.
  agentDir: mkdtempSync(join(tmpdir(), "{{NAME}}-pi-")),
  skillPaths: [".agents/skills", "skills"]
    .map((folder) => join(bundleRoot, folder))
    .filter((folder) => existsSync(folder)),
  ...sessionFiles(),
  modules: [
    modelFacts(),
    runtimeTools(),
    streamRetry(),
    interaction(),
    context({ env: process.env }),
    files({ env: process.env }),
  ],
});

// Each file the host publishes from $FILES_ROOT gets its fileAdded
// (axe/specs/agency.md, "Session files"): the spool is beside $STATE_ROOT.
const stateRoot = process.env.STATE_ROOT?.trim();
if (filesRoot !== undefined && stateRoot)
  followPublishSpool({
    file: join(dirname(stateRoot), ".agency-files.published.jsonl"),
    server: agent,
  });

Bun.serve({
  hostname: process.env.HOST,
  port: Number(process.env.PORT ?? 8080),
  fetch: agent.fetch,
  // Above the SDK's 5-second heartbeat, so event streams stay open.
  idleTimeout: 255,
});
