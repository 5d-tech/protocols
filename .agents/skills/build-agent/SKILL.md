---
name: build-agent
description: Build an axe agent that speaks Portal (agent.json, the .axe agent file, aex), from a rough idea to a packed, published agent, to run locally or on an index. Use when someone wants to plan, design, mock up, scaffold, write, run, test, check, pack or publish an agent; choose between the aex init chat agent, a Pi agent, a Pi agent with a scene, a scene app (@5d-tech/scene-loop) and a custom Portal server; turn an idea, artwork or a video into a brief or a clickable mockup; start a React or Bevy (wasm) scene; wire a scene to its agent; hand a scaffold to a coding agent; check an agent before shipping, or find out why a scene does not appear; or connect an agent to the model broker and the runtime tools.
---

# Build an agent with Portal and axe

An axe agent is a folder with an `agent.json` whose `entrypoint` starts the
agent's own program. `aex` packs the folder into an `.axe` bundle, runs it
in a local microVM, and publishes it. In the sandbox, the agent serves
Portal on `HOST:PORT` at `/portal.v1`. It
reaches models through the model broker and the platform's tools through the
runtime's MCP endpoint.

**Where everything is.** Three places:

- **The specs and guides** are in
  [5d-tech/protocols](https://github.com/5d-tech/protocols), with
  `.agents/bundle-skills/`. Clone it
  (`git clone https://github.com/5d-tech/protocols`) to read them.
  `aex skills install` links this skill from the aex npm package.
- **The examples** are in [5d-tech/agents](https://github.com/5d-tech/agents),
  one folder each at its root. In this skill, an example path such as
  `morphy` or `one-file/chat.ts` is relative to the root of a clone of that
  repository. Clone it (`git clone https://github.com/5d-tech/agents`) when
  you want to read or copy one.
- **The SDK** is on npm: `@portal-protocol/core`, `@5d-tech/agent-core`, `@axe-protocol/core` and
  `@5d-tech/scene-loop`. Its source is in
  [5d-tech/packages](https://github.com/5d-tech/packages).

Read these before you guess:

| Path | Read it for |
|---|---|
| `README.md`, `AGENTS.md` in the clone | What's in it, and its rules |
| [5d-tech/agents](https://github.com/5d-tech/agents) | Complete agents to copy from: `one-file` (four small agents, one of them a bare Portal server), the scene-loop apps `tally`, `cube`, `assistant`, `triage` and `croaker` (a 3D character), `morphy` (Pi agent with a scene), `the-repercussion-machine` (Pi agent with a React scene), `mayday` and `desktop` (scene-first), `chalk` (a streaming scene), `bank-auth` (a remote Portal server) |
| `tools/scene-host/` in [5d-tech/agents](https://github.com/5d-tech/agents) | A local page that hosts a scene, for trying an agent without a sandbox (each scene-loop example's `bun run dev`) |
| `docs/content/pages/` | The guides, in Markdown. Start with `index.mdx` |
| `portal/specs/Portal.md` | The wire protocol: sessions, turns, events, cards, scenes, files |
| `axe/specs/` | `agent.json` and the agent file (`file-format.md`), the runtime (`RuntimeMCP.md`), the model broker (`ModelBroker.md`), the process contract (`agent-process.md`) |
| `node_modules/<name>/` in an agent | The installed SDK package's types, to check a function's real name and options. Each package's README and source are in [5d-tech/packages](https://github.com/5d-tech/packages) |
| `.agents/bundle-skills/` | Skills to copy into an agent for its own model |

Treat the protocols clone as read-only and keep it outside the agent's folder.
Copy what you need into the agent's own folder.

**Set up.** The SDK packages come from npm at exact versions. `aex init`
names the versions this `aex` pins. Where the agent lives decides how it
builds.

- **Outside a clone of 5d-tech/agents**: create the agent in any folder
  outside the protocols clone. `aex init <name>` writes a `package.json` with
  the SDK versions; then `npm install`. When you copy an example or a template
  into its own folder, run `aex sdk update` in the copy: it points every SDK
  dependency it names at the versions this `aex` pins. Then `npm install`.
- **In a clone of 5d-tech/agents**: create the agent at the root of the
  clone, beside the examples. It is one more Bun workspace; run
  `bun install` at the root of the clone.

`aex` and the `aex init` chat agent need only Node 22 and npm (esbuild
bundles it). The other shapes build with **Bun**: their `scripts/build.ts`
uses `bundlePiAgent` from `@5d-tech/agent-core/build`, which runs Bun's bundler.
Check `bun --version` (1.3 or later) before you choose one, and ask the person
before you install it (`curl -fsSL https://bun.sh/install | bash`). The examples use
Bun in the guest. Your entrypoint can use another runtime in the
[guest image](platform-facts.md#guest-tools-and-packages).

This file is the map. Sections 1 and 2 say what to build and in which
order; the folders beside this file are the guides for each stage; sections
3 to 11 are the reference for the code. [platform-facts.md](platform-facts.md)
holds the limits and rules every stage relies on. Two references hold the
details: [agent-json.md](agent-json.md), every `agent.json` field, and
[runtime.md](runtime.md), everything a running agent can use (environment,
folders, models, runtime tools, approvals). [mcp.md](mcp.md) covers MCP
servers: the person's connected services, a server the agent runs, and the
runtime itself.

## 1. Choose the shape

Ask what the agent must do, then pick the first shape that fits.

| Shape | Use it when | You write | Example |
|---|---|---|---|
| Chat agent | The agent is a system prompt and one model call per turn. | `src/agent.ts` from `aex init` | `one-file/chat.ts` |
| Pi agent | You want a full coding agent (read, write, edit, bash, skills, compaction, MCP) with your own setup, without writing a loop. | A `createAxeAgent` call with the modules you need, and an entrypoint | `one-file/pi.ts`, `morphy` (a scene), `the-repercussion-machine` (a prebuilt React scene) |
| Scene app | The agent is an app in a scene (a board, a list, a tracker, an inbox): most input is code, and the model answers where judgment is needed. | A `sceneApp` from `@5d-tech/scene-loop`: state, views, events, turns. Read [scene-app.md](scene-app.md) | `scene-app-todo.ts` and `scene-app-focus.ts` beside this file; `tally`, `cube`, `triage`, `croaker` |
| Own Portal server | The agent needs its own state, rules or loop, for example a game or a fixed workflow. | The whole server, on `@portal-protocol/core` and `@5d-tech/agent-core` | `mayday`, `one-file/echo.ts` |

Every shape has code and an `entrypoint`: there is no host harness that
runs an agent from prompts alone. Start from `aex init` (section 3) when the
first shape fits.

### Start from one file

`one-file` in [5d-tech/agents](https://github.com/5d-tech/agents) has four
agents of one file each, to copy before a whole example:

| File | What it shows |
|---|---|
| `echo.ts` | The smallest Portal server: `createAgentServer` and one message a turn, no model. |
| `chat.ts` | The model broker (`modelAccessFrom`, `postChatCompletion`), with the conversation rebuilt from the log each turn. |
| `pi.ts` | A Pi coding agent from `createAxeAgent` and five modules (section 4). |
| `scene.ts` | A scene app: a to-do list whose edits code answers at once, with a model for questions (section 9). |

The smallest is all of this:

```ts
import { contentText, createAgentServer } from "@portal-protocol/core/v1";

export const agent = createAgentServer({
  name: "echo",
  runTurn: async (ctx) => {
    const message = ctx.message();
    message.text(`You said: ${contentText(ctx.prompt)}`);
    message.end();
    return { usage: { inputTokens: 0, outputTokens: 0 } };
  },
});

Bun.serve({ hostname: process.env.HOST, port: Number(process.env.PORT), fetch: agent.fetch, idleTimeout: 255 });
```

`bun run build:<name>` in that folder builds one of them to `dist/agent.js`,
which its `agent.json` runs. `tests/one-file.test.ts` and
`tests/scene.test.ts` run them over HTTP against a fake model broker: copy
the test with the agent.

### A scene the model drives, or one that code drives

A Pi agent can show a scene and drive it with `update_scene`: every input
the person sends from the scene is then a model turn (3 to 60 seconds).
Decide before you build whether that is enough, because moving to code
later means rewriting the scene's wiring. Any "yes" to questions 1 to 3
means code must answer the scene (a scene app, `ownInput` in a Pi module,
or your own server):

1. **Must some scene input be handled without a model turn?** Games,
   instant commands ("faster", "stop"), drag and drop, anything per
   keystroke.
2. **Must the opening play with no model call?** `openingPrompt` runs the
   model. An intro that must start at once, every time, needs code.
3. **Does the agent stream into the scene, or need several model lanes?**
   Scenes do not receive text deltas. Streaming visuals, a fast lane beside
   a slow one, or a vision check after drawing need code.
4. **How many scene inputs in a typical session?** Under about ten
   decisions, each with a wait, is fine for a model-driven scene. Dozens
   means code, or fewer and bigger inputs.
5. **Is the logic exact?** Rules, scoring, money, dates: put them in code,
   or in scripts the agent runs with `bash`.

Every shape must also work in chat alone: the person can decline a scene,
and some clients show none.

## 2. The stages

Skip the stages that do not apply: a chat agent goes straight to section
3. An agent with a scene usually goes through them in this order.

| Stage | Do it when | Guide |
|---|---|---|
| Brief | The idea is rough, or several people need one plan. Writes the vision, the journeys and the shape decision into `docs/`. | [brief/guide.md](brief/guide.md) |
| Visual brief | The creator has images, a video or slides of the look. Turns them into a design brief, tokens and a beat sheet. | [visual/guide.md](visual/guide.md) |
| Mockup | The experience is unclear, or two or three directions need comparing. A single-file clickable mockup with a fake agent. | [mockup/guide.md](mockup/guide.md) |
| Scene scaffold | The scene is a site, app or form flow (React), or a game or 3D world (Bevy to wasm). A Pi agent with a working scene from the first build. | [react-scene/guide.md](react-scene/guide.md), [bevy-scene/guide.md](bevy-scene/guide.md) |
| Scene bridge | Any scene that a model drives: the scene side of the contract, a dev stub, and the SYSTEM.md section. The scaffolds already include it. | [scene-bridge/guide.md](scene-bridge/guide.md) |
| Scene app | Code answers most of the scene's input (section 1). | [scene-app.md](scene-app.md) |
| Hand-off | Another coding agent will build the scaffold out. | [handoff/guide.md](handoff/guide.md) |
| Check | Before every pack, publish or demo, and when a scene does not appear. | [check/guide.md](check/guide.md) |

Each guide's `templates/` folder holds files to copy into the agent; nothing
in it runs from here.

## 3. Chat agent from `aex init`

`aex init my-agent` creates `agent.json` (with
`entrypoint: "bun dist/agent.js"` and `files: ["dist/**"]`), `package.json`,
`tsconfig.json` and `src/agent.ts`: a Portal server that sends the
conversation to the model broker each turn, the shape of
`one-file/chat.ts`. Its README says how to install and build it.
Change `SYSTEM` in `src/agent.ts` for the work, and request capabilities in
`agent.json` under `runtime` (section 6). For tools, skills or scenes, move
to a Pi agent (section 4). Then go to section 7.

Read `docs/content/pages/tutorials/first-agent.mdx` and
`docs/content/pages/protocols/axe/manifest.mdx` for every field.

## 4. Pi agent

Pi (`@earendil-works/pi-coding-agent`) owns the agent. Two packages connect
it:

- `@portal-protocol/core/pi` serves Pi over Portal:
  one Pi session per Portal session, steering, cancel, events, usage, and
  sessions rebuilt from the Portal log.
- `@5d-tech/agent-core/pi` connects Pi to the
  runtime: the broker as a Pi model provider, with limits from `rt://info`,
  and the runtime's tools as a Pi MCP server. Its `createAxeAgent` assembles
  the agent from modules and serves it with `@portal-protocol/core/pi`.

Start from `one-file/pi.ts`, `morphy` for an agent built
around one scene, or `the-repercussion-machine` for one with a
prebuilt React scene. The core of an agent is one call:

```ts
const runtime = await connectPiRuntime(process.env, manifest);
const agent = createAxeAgent({
  name: "my-agent", runtime, cwd,
  systemPrompt: await promptFiles(bundleDir),      // SOUL.md, then AGENTS.md or SYSTEM.md
  agentDir,                                        // a private temp dir
  skillPaths: [skillsDir],
  modules: [modelFacts(), runtimeTools(), streamRetry(), context(), files()],
});
Bun.serve({ hostname: process.env.HOST, port: Number(process.env.PORT), fetch: agent.fetch });
```

Pick the modules the agent needs. Each one that needs the runtime turns
itself off when the run has none (`aex run --api-url`, or a laptop).

| Module | What it gives the agent |
|---|---|
| `modelFacts()` | The pinned model's limits and sampling, read from `rt://info` before every turn. |
| `runtimeTools()` | The runtime's tools (memory, web search, connectors behind `tool_search`), and approvals (below). |
| `streamRetry()` | Pi retries a model stream that the broker cut off. |
| `interaction()` | `ask_user`, `decline`, and with a files folder `attach_file`. |
| `triggers()` | Tells the model who sent a prompt that was not the person's; `skip_turn` for a scheduled turn with nothing new. |
| `context()` | A Workspace section for `STATE_ROOT` and `FILES_ROOT`, the person's summary (with the `userSummary` grant), and memory recall before each of the person's turns. |
| `models()` | `decide` (typed questions answered with probabilities), when `rt://info` names an available `systemone` alias. `generate_image` (images saved as session files; one tool for each alias when there are several), when it names an available `image` alias. The tool's parameters are the alias's request schema from `rt://info`. |
| `files()` | Pulls the agent folders before a turn and syncs them before it ends; publishes the session files a message names. |
| `webFetch()` | `web_fetch` from the guest: a public page as Markdown. Needs `network: "*"` in `agent.json`. With internet off, the host's RT `web_fetch` can read pages instead, but only when the host offers `web_fetch` and the run holds `web:fetch` or may request it; each new host name asks the owner. |
| `redaction()` | Keeps `PIC_AUTH_TOKEN` and `PORTAL_BEARER_TOKEN` out of tool results. |
| `budgets()` | Ends a turn past `maxSteps` rounds or `turnTokens` tokens. |
| `compaction()` | Keeps Pi's compaction summary in the log as a checkpoint, so a rebuilt session starts from it. |

A tool call that needs the owner's approval ends its turn as pending, and
the outcome reaches the model in a new turn that the agent starts itself
(sender `agent`). Write the system prompt for that: the model should say it
asked, not that it did the thing.

Each module's options and what they do are in the installed package's
types: `node_modules/@5d-tech/agent-core/dist/pi/modules.d.ts`. The
[`@5d-tech/agent-core` README](https://www.npmjs.com/package/@5d-tech/agent-core)
shows how they fit together.

A module (`AxeModule`) has a `name` and gives some of: `session(request)`
returning `{ tools, extensions }` for each Pi session, `beforeTurn(ctx,
runtime)`, `htmlInputTools`, and one of the server hooks `opening`,
`customInput`, `ownInput`, `checkpoint` (each at most once per assembly).
Extensions and tools follow module order. The assembly turns off Pi's own
discovery (skills, settings and context files from the developer's home
folder and the working directory); keep it that way.

## 5. Own Portal server

Build on `@portal-protocol/core/v1` and `@5d-tech/agent-core`:

```ts
import { createAgentServer } from "@portal-protocol/core/v1";

const server = createAgentServer({
  name: "my-agent",
  hydration: "events",               // rebuild from ctx.history, not memory
  runTurn: async (ctx) => {
    const message = ctx.message();
    message.text("Hello.");
    message.end();
    return { usage: { inputTokens: 0, outputTokens: 0 } };
  },
});
Bun.serve({ hostname: process.env.HOST, port: Number(process.env.PORT), fetch: server.fetch });
```

From `@5d-tech/agent-core`:

- `modelAccessFrom(env, defaultModel)` and `postChatCompletion` call the
  broker, or OpenRouter on a laptop.
- `createRuntimeTools` lists and calls the runtime's tools, approvals
  included.
- `createRuntimeRound` and `completeWithToolRounds` give the model those
  tools in a per-turn tool loop. A call that waits for the owner's approval
  blocks in its turn (an `approval` block that the host's `recheck` wakes)
  and gets its outcome in the same turn, so list `blocks` in the card's
  capabilities.
- `readRuntimeInfo` reads `rt://info`: the model aliases and their limits.

Read the `@5d-tech/agent-core` README (`node_modules/@5d-tech/agent-core/README.md`, or
[on npm](https://www.npmjs.com/package/@5d-tech/agent-core)),
`docs/content/pages/protocols/portal/client-server.mdx` and
`mayday/src/agent.ts`.

The model sees a turn's events again only if you rebuild them. With
`hydration: "events"`, use `transcriptFromEvents(eventsBeforeTurn(ctx.history,
ctx.turnId), ctx.fileBase)` from the SDK to get the conversation so far
(`ctx.fileBase` keeps files from before a cut seed's checkpoint).

## 6. agent.json

Every bundle needs `name`, `version`, `manifestVersion: 1` and
`entrypoint`. A typical agent has:

```json
{
  "files": ["SYSTEM.md", "dist/**", "skills/**"],
  "runtime": {
    "model": { "capabilities": ["tool_use"] },
    "memory": ["owned"],
    "mcp": {}
  },
  "entrypoint": "bun dist/agent.js",
  "env": { "requires": ["bun"] }
}
```

- `files` is an allowlist: list the built file and everything the agent
  reads at run time. `agent.json` always ships. `node_modules/` never does.
- For a quick start, ship a prebuilt entrypoint such as `dist/agent.js`.
  You can also install dependencies and build in the guest with `setup`.
  Set `"network": "*"` if installation needs a public registry. With
  `"network": "none"`, startup must work offline.
- `runtime` entries are requests the user consents to at launch. Ask only
  for what the agent uses: `memory`, `web: ["search"]`, `userSummary`,
  `pay`, and `mcp` servers. See `axe/specs/file-format.md`.
- `runtime.model` sets required capabilities (`tool_use`, `vision`,
  `long_context`) and named aliases (`default`, `fast`, ...). The agent
  sends the alias name as the model, and the broker serves what the launch
  pinned.
- Leave `env.target` out unless the bundle ships x86-64 Linux binaries,
  such as frame-foundry's bundled Blender. With it set, the host must run
  an x86-64 guest, so an ARM machine (an Apple silicon Mac) emulates it.

[agent-json.md](agent-json.md) lists every field: presentation, `files`,
each `runtime` grant and what it gives the agent, `network`, `schedule`,
`setup` and `env`, with a checklist to run before you pack.

## 7. Run, check and publish

```sh
npm run build                       # an aex init agent; the other shapes: bun run build
aex pic list --json                 # inspect the default and saved profiles
aex run my-agent                    # terminal chat on a TTY, headless otherwise
aex run my-agent --pic personal     # local profile created with aex setup
aex run my-agent --pic agency       # Agency profile after aex login
aex run my-agent --web              # use a web client
aex run my-agent --api-url <openai-compatible-url> --api-token <key> --model <model>
aex chat http://localhost:<port>    # talk to a running agent
aex pack my-agent && aex check my-agent.axe
aex publish my-agent                # private; add --public to list it
```

If the agent runs in the terminal (`--tui`) or a scene does not render, run
`aex scenes install` and retry; `--web` does not need it. See
[check/guide.md](check/guide.md).

Ask the user before you run `aex publish`, and again before `--public`.
A local PIC profile can use paid models even when signed out of Agency.
`aex pic use personal` changes the default. `--pic` applies to one run and
conflicts with `--api-url` and `TOKENS_URL`. A model URL on `localhost`
does not work with `--api-url`: inside the VM, `localhost` is the VM.

## 8. What the sandbox gives an agent

[runtime.md](runtime.md) has all of it: the environment, the folders, the
model broker, `rt://info`, every runtime tool and the grant it needs,
connector tools, approvals, and what `aex run` provides locally. The
summary:

| Name | Meaning |
|---|---|
| `HOST`, `PORT` | Where to serve Portal (`/portal.v1`). |
| `PIC_VERSION` | PIC compatibility date. |
| `PIC_TOKENS_URL` | The OpenAI-compatible model broker. |
| `PIC_AUTH_TOKEN` | Bearer for the broker and the runtime. Secret: never log it. |
| `PIC_URL` | The runtime root. Its MCP endpoint is `<PIC_URL>/mcp`. Absent with `--api-url`. |
| `STATE_ROOT` | Files kept across runs: for this chat, or for this user and agent across chats (`rt://info` `config.files.state.scope`). |
| `FILES_ROOT` | The chat's session files, by path. The user's uploads are under `uploads/`. |

- The runtime serves stateless MCP: use `@5d-tech/agent-core`, not a stock MCP
  client. A stock client opens with `initialize`, which the runtime refuses.
- Memory tools answer "memory requires a saved agent" for a local folder.
  They work once the agent is published.
- A Pi agent with `files()` pulls and syncs the agent folders around each
  turn. Your own Portal server runs `agrt files pull` before a turn and
  `agrt files sync` after it to save them at once; otherwise a watcher saves
  them within about a minute. See `axe/specs/agent-process.md`, "The agent
  folders".

## 9. Show more than text

A Pi agent on `@portal-protocol/core/pi` has this already: the server gives Pi the
`show_html`, `show_scene`, `update_scene` and `scene_view` tools and handles
scene input. Copy `.agents/bundle-skills/scenes` into the agent's
`.agents/skills/` so its model knows how to use them and how to refer to
files. Copy it in the agent's build script, or commit the copy.
`.agents/bundle-skills/README.md` lists the other skills an agent can ship.

For a scene the model drives, start from a scaffold (section 2):
[react-scene/guide.md](react-scene/guide.md) or
[bevy-scene/guide.md](bevy-scene/guide.md), with the contract rules in
[scene-bridge/guide.md](scene-bridge/guide.md).

For an agent that shows a scene most of the time, use one scene for the
whole session instead of a new scene per answer. Each new scene needs the
person's approval and a whole app from the model. Install it once in the
opening turn (`opening` in `@portal-protocol/core/pi`), then change it with
small `custom` updates that the scene applies, and let the scene handle
whatever needs no model (sorting, tabs, selection). To keep what the person
types or ticks, have the scene send it as input and handle that input
without the model (`ownInput`); the echo in the log brings it back on
replay. `morphy` does this with a canvas and typed tools.

#### A scene app

For a scene the person works in, where most input needs code and only some
needs the model, use `@5d-tech/scene-loop` and read
[scene-app.md](scene-app.md), beside this file. It is an event loop: the
scene, the model's tools, timers and tasks raise events that code handles
at once, views derive what the scene shows, and the model is a turn a
handler schedules, never waits for. It needs its own entry point; it does
not run on Pi.

The rest of this section is the layer under it, the scene kit, for a Pi
agent or for wiring a server by hand.

#### The scene kit (proof of concept)

For a Pi agent with such a scene, use `sceneApp()` from `@5d-tech/agent-core/pi`
(`one-file/scene.ts`). You give the scene's HTML and its
contract:

- `calls`: code the scene calls with `kit.call(name, args)`, answered at
  once, even while the model works. The model never sees them. Declare each
  with `defineCall({ args, result, run })` and TypeBox schemas: both sides
  check them. With `tool: true`, the model also gets the call as a tool, for
  when the scene is not shown.
- `asks`: the scene's input for the model (`kit.ask(name, data)`), a turn
  after the current one.
- `slots`: keyed state (`kit.set(slot, value)` in a call). The scene
  re-renders a slot with `kit.slot(name, fn)`, and a reload replays it
  without asking the agent. A name ending in `*` declares every slot it
  starts.
- In a call: `kit.note(text)` leaves the model a line before its next input,
  `kit.background(label, work)` starts a job the scene sees with
  `kit.onJob`, and `kit.cue(name)` plays an effect once, never on replay.

Everything the kit sends is a logged event, so a session loaded from its
log rebuilds it: notes, slots, jobs that a restart stopped (reported as
interrupted), and calls never answered (run again, so make them idempotent
by `kit.commandId`). The kit installs the scene again when its HTML
changes. `sceneKitTypes()` writes the scene's TypeScript types from the
contract; a bundled scene imports `createKit` from `@5d-tech/agent-core/scene`
(and `kitHooks` from `@5d-tech/agent-core/scene/react`).

An agent with its own Portal server uses the same kit without Pi:
`createSceneKit` from `@5d-tech/agent-core`, wired into `createAgentServer`. It
can also ask the scene to do something and wait for the answer
(`kit.request`, answered by `kit.handle`), publish files the scene reads,
and reach every open session. `desktop` is built this way.

For your own Portal server:

- An HTML card is an `html` content block in a message:
  `message.end([htmlBlock(html, { title, height })])`. No scripts, at most
  500×500, at most 64 KiB inline. See `portal/specs/HTML_SNIPPETS.md`.
- A scene is an interactive app the user approves. Build it to a folder,
  then `ctx.setScene({ sceneId: ctx.newSceneId(), entry: "index.html",
  files: await sceneFilesFromDirectory(dir, { publishFile: ctx.publishFile
  }) })` with `@portal-protocol/core/v1/node`. Small text files go inline as
  `{ text }`. Binary files (images, fonts, media, wasm) and text files over
  64 KiB are published as session files of that session and sent as
  `{ file: "files:…" }` entries, so the server needs files (below), and a
  folder is read once per session, not once at startup. Input from the scene arrives in `runCustomTurn`. Add
  `scene.v1` to the card's `capabilities`. See
  `docs/content/pages/protocols/portal/scenes.mdx`.
- A scene reaches only its own files unless `setScene` declares more origins
  in `csp: { connectDomains, resourceDomains }` (https origins of public
  names). The user sees them in the approval question, so declare only what
  the scene calls. Links need no declaration: a plain `<a href>` or
  `scene.openLink(url)` asks the user each time and opens a new tab. The
  "Links" section of `.agents/bundle-skills/scenes` has the rules.
- A scene reads session files by folder when `setScene` declares
  `fileAccess: ["renders/"]`: the document loads `files/renders/clip.mp4`
  by relative URL, and `scene.onFileAdded((file, replay) => …)` tells it of
  each file in those folders, also one added later. The approval question
  lists each folder; `uploads/` is readable only when named exactly.

### Files

Every binary thing that the agent and the user exchange is a session file:
a path in the chat, named by the reference `files:<path>`. There is no image
content block, and base64 does not go into events, `custom` data included.

- Turn files on with the server's `files` option, for example
  `createAgentServer({ …, files: { store: new DiskFileStore(dir) } })` with
  `DiskFileStore` from `@portal-protocol/core/v1/node` (`MemoryFileStore` for
  tests). The card then has `files`, and the server serves the file routes
  and the `addFile` and `removeFile` commands. `createPiAgentServer` takes
  the same option.
- Publish a file with `await ctx.publishFile("renders/chart.png", bytes)`
  in a turn, or `server.publishFile(sessionId, path, bytes)` outside one.
  It stores the bytes, then emits `fileAdded`. Never publish under
  `uploads/`: that folder is for the user's uploads.
- Show it in a message as Markdown, `![Chart](files:renders/chart.png)` or
  `[Report](files:reports/q3.pdf)` (`formatFileReference(path)` encodes
  the path), or as a block, `fileResource(path, { mimeType })`. A reference
  names the version from the last `fileAdded` before it, so publish first.
- Read a file with `await ctx.readFile(path)`. A user's prompt refers to an
  upload with a `resource` block or with `files:uploads/<name>` in its text.
- Tell the model how to write references. A system prompt line such as "To
  show or refer to a file, write `files:<path>`." is enough; the scenes
  skill has the details.

The rules are in `portal/specs/Portal.md`, "Files", and
`docs/content/pages/protocols/portal/events.mdx`. `morphy`
publishes the images on its canvas as files (`src/images.ts`).

## 10. Test

Test over real HTTP with fakes, not mocks: start the agent with `Bun.serve`
and talk to it with `AgentClient` from `@portal-protocol/core/v1`. Fake the
broker with a small server that streams OpenAI chat completion chunks.
`@5d-tech/agent-core/testing` has both for a Pi agent: `fakeModelBroker`,
`serveFetch`, and `openScene`, which drives a scene app's calls, asks,
slots and jobs as the scene would.
`packages/portal-protocol/tests/pi` in
[5d-tech/packages](https://github.com/5d-tech/packages) and `morphy/tests`
in 5d-tech/agents have a fake broker and a fake runtime to copy.

For an agent inside a clone of 5d-tech/agents, also run `bun run format`,
`bun run typecheck` and `bun run test` from the root. Product code must pass
the anti-slop gate: read untrusted JSON with `parseJsonText` and the
`@5d-tech/agent-core` readers instead of casting it.
