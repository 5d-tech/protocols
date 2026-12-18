# Platform facts for builders

The facts the sub-guides rely on, in one place. When a fact here and a spec
disagree, the spec wins (`portal/specs/Portal.md`, `axe/specs/`): fix this
file.

## Shapes of agent

Every agent brings its own program: `agent.json` names an `entrypoint`. There
is no host harness that runs an agent from prompts alone. [SKILL.md](SKILL.md)
section 1 says how to choose.

| Shape | You write | Pick it when |
|---|---|---|
| **Pi agent** (`createAxeAgent` from `@5d-tech/agent-core/pi`) | `src/server.ts`, `SOUL.md`, `SYSTEM.md`, skills | Talking is the whole experience |
| **Pi agent + scene** | the above + `scene/` | The person must pick, fill in, arrange or play, and a model turn per input is acceptable |
| **Code-driven scene** (a Pi module with `ownInput`, `sceneApp()`, `@5d-tech/scene-loop`, or your own Portal server) | code that handles scene input + scene | Scene input must be handled without a model turn, the opening must play with no model call, the agent streams to the scene, or it needs several model lanes |

- A Pi agent has Pi's `read`, `write`, `edit` and `bash`, the server's
  `show_html`, `show_scene`, `update_scene` and `scene_view`, the runtime's
  tools and MCP connectors (`runtimeTools()`), and `ask_user`, `decline` and
  `attach_file` (`interaction()`). Add your own tools as a module.

## Guest tools and packages

The axe Linux profile provides POSIX `sh`, coreutils and CA certificates.
Agency's standard guest image also includes Bun, curl, Node.js 24 with npm
and npx, Python 3.13 (`python` and `python3`), uv, uvx and the agrt daemon.
The hosted image also explicitly installs bash and git.

List tools you expect on the image in `env.requires`. Agency records the list
without checking availability or installing missing tools. Use `setup` to
install dependencies or build in the bundle root before the first start.
For example, ship `package.json` and `package-lock.json` and use
`"setup": "npm ci"`. To download packages from a public registry, set
`"network": "*"` in `agent.json`. With `"network": "none"` (the default),
the agent must start with internet off, so supply any dependencies it
would otherwise download. See the [manifest specification](../../../axe/specs/file-format.md#51-field-reference).

For the TypeScript examples, we recommend building `dist/agent.js` before
packing so startup needs no install or build.

## Files

- `agent.json`: `name`, `version` (semver), `manifestVersion: 1` and
  `entrypoint` (`bun dist/agent.js`) are required. Unknown top-level fields
  are rejected.
- `files` is an allowlist of globs. The last match wins; `!` negates.
  `agent.json` always ships. **Without a correct `files` list, `aex pack`
  ships source, `docs/`, `target/` and `node_modules/`.** List `dist/**` and
  everything the agent reads at run time.
- `runtime` is a request, not a ceiling. The owner grants at launch.
  `userSummary` and `pay` are never on by default. An MCP with
  `required: true` blocks launch until connected: default to optional.
- `promptFiles(bundleRoot)` from `@5d-tech/agent-core/pi` loads `SOUL.md`, then
  `AGENTS.md` **in place of** `SYSTEM.md` if it exists. Never put a
  contributor `AGENTS.md` in the agent folder. Use `CLAUDE.md` for
  coding-agent notes.
- Skills live in `.agents/skills/<name>/SKILL.md` (or `skills/`). Pass the
  folders as `skillPaths`; Pi lists each skill's name and description, and
  the model reads a skill's body when it needs it. Skills for the agent's own
  model to copy in are in `.agents/bundle-skills/`.
- `openingPrompt` (the templates read `OPENING.md`) runs a model turn when a
  chat opens. Use it to install the scene and send the first state. It still
  costs a turn; an opening with no model call needs code (`opening`).
- A version is immutable once published. Bump `version` for every publish.

## Scenes

**Wire.** Agent → client: `setScene`, `custom {sceneId, name, data}`,
`setSceneView`, `removeScene`. Client → agent: `custom` (starts a turn),
`sceneRejected`.

**Pi scene tools** (`@portal-protocol/core/pi`).
- `show_scene` with exactly one of `html` (a document) or `path` (a
  **folder** with an `index.html`, relative to the agent's `cwd`), plus
  `title`, optional `view` and `fileAccess`.
- With session files on, `show_scene` publishes each binary file (wasm,
  images, fonts, audio) and each text file above 64 KiB as a session file,
  and the bundle names it with a `{ file }` entry. The scene still loads it
  by its relative path. A host refuses inline `{ base64 }` entries with
  `sceneRejected` `bundle-unsupported`, without asking the person.
- `update_scene {name, data}`: sends one `custom` event.
- `scene_view {view: "scene" | "chat"}`.
- By default, scene input reaches the model as a message that starts
  "Scene input". **Every such input costs one model turn.** Input that code
  answers (`ownInput`, `sceneApp()` calls) costs none.

**`window.scene`** (injected by the host):

| Call | Notes |
|---|---|
| `onInit(fn)` | `fn(initialState)`, once, before replay |
| `onEvent(fn)` | `fn(event, replay)`: the log first (`replay` true), then live. Render `payload.type === "custom"` without `event.commandId` (own sends echo with one) |
| `onStatus(fn)` | `{mode: "replay" \| "readOnly" \| "live", busy, visible}` |
| `hostContext` | `{ui: {safeAreaInsets: {top, right, bottom, left}}}` in CSS px: how far a host bar covers each edge. Zeros before `init`; undefined on an older host |
| `onHostContextChanged(fn)` | `fn(hostContext)` after each change, not for `init` |
| `send(name, data)` | Resolves `{sequence}` on acceptance. Rejects (message = code) while busy, in replay, or hidden |
| `saveFile(name, bytes)` | PNG, JPEG, MP4, MP3, PDF. User confirms each time |
| `onFileAdded(fn)` / `onFileRemoved(fn)` | Session files under the scene's `fileAccess` prefixes. Read one with a relative `files/<path>` URL |
| `openLink(url)` | https and mailto only. User confirms each time |
| `minimize()` | Shows the chat |

Register **every handler in the first script, before anything async.** A
handler added later (a React effect, after wasm loads) misses the replay.

**Safe area.** A host may draw a bar over an edge of the scene (an input
box, a prompt). The bootstrap sets `--scene-safe-area-inset-top`,
`--scene-safe-area-inset-right`, `--scene-safe-area-inset-bottom` and
`--scene-safe-area-inset-left` on `<html>`, as `<n>px`. Keep controls out of
the inset and let backgrounds run under it:
`padding-bottom: var(--scene-safe-area-inset-bottom, 0px)` on the layout
root. Always give the `0px` fallback: an older host sets nothing. A canvas
reads `scene.hostContext?.ui.safeAreaInsets` and listens with
`onHostContextChanged` (`portal/specs/Portal.md`, "Safe area").

**Sandbox.**
- Opaque-origin iframe. No network except the scene's own files, unless
  `setScene` declares `csp` origins (Pi's `show_scene` declares none).
- No `localStorage`, IndexedDB, cookies. No `<form>` submit. No
  `eval` / `new Function`. Wasm is allowed. Start dedicated workers from
  scene-created `blob:` URLs. Use single-threaded Wasm builds.
- Hash routing only. Relative asset URLs (Vite `base: "./"`).
- The host puts the entry HTML inside the **body** of its own document, after
  its bootstrap script. A fragment (styles, markup, scripts) is the clean
  form. A full document (Vite output) also works: the parser moves its
  `<head>` contents into the body.
- Dot-files such as `.DS_Store` in a scene folder can invalidate the bundle.
- File types come from the extension: html (entry only), js, mjs, css, json,
  map, txt, csv, svg, png, jpg, jpeg, gif, webp, avif, ico, woff, woff2, ttf,
  otf, mp3, wav, ogg, mp4, webm, wasm. Nothing else (`.glb`, `.riv`, `.gz` are
  refused). A bundle has **one** `.html` file: its entry.
- Bundle paths use only `A-Z a-z 0-9 . _ -` and `/`, at most 256 bytes.

**Limits.** `html` 1 MiB. Bundle 512 files; its inline `text` entries 1 MiB
in all (`{ file }` entries count against the session's file quota instead).
An entry HTML published as a file, at most 32 MiB. `initialState` and each
`custom` data 64 KiB. `title` 128 bytes. Never send bytes as base64 in
`custom` data: publish a session file and send its path.

**Behaviour.**
- The person approves every install. Every new `setScene` asks again and loses
  state, so install **once** per conversation and update with `update_scene`.
- The person can decline, and some clients render no scenes. Keep chat usable.
  In `aex chat`, Ctrl+] switches between chat and a scene on supported terminals.
- Clients need not forward `textDelta` to scenes: show progress as state, not
  streamed text.
- A client may hide the chat while a scene is open.

## Cards

`show_html`: no scripts, no remote assets, 500×500 CSS px, 64 KiB. Use inline
SVG and `data:` URLs. Prefer a card when the person only needs to see
something.

## Agent folders and session files

- `STATE_ROOT`: kept across runs. Its scope is in `rt://info`
  `config.files.state.scope`: `chat` (this chat only) or `user_agent` (per
  user and saved agent, across chats).
- `FILES_ROOT`: the chat's session files. A file at `FILES_ROOT/<path>` is the
  session file `<path>`. Uploads arrive under `uploads/` (never write
  there). Anything the agent writes elsewhere becomes a session file once it
  is published. `ARTIFACTS_ROOT` is a deprecated alias of the same folder.
- A Pi agent with `files()` pulls and syncs both folders every turn. Your
  own server runs `agrt files pull` / `sync` / `publish <path>`, and emits a
  `fileAdded` for each publish (`@5d-tech/agent-core`'s `FilesRootStore` and
  `followPublishSpool` do this).
- Show or link a file with a `files:<path>` reference, each segment
  percent-encoded: `![chart](files:renders/chart.png)` or
  `[plan](files:artifacts/plan.md)`. A reference resolves only to a file
  published **before** the event that names it.
- `attach_file` (`interaction()` with a files folder) attaches a session
  file to the turn.
- Discover `memory_search`, `memory_capture` and `memory_list` with `tools/list`.
  A local PIC profile can supply memory before publication. Direct model endpoints supply no RT tools.

## Local loop

```sh
bun run build                              # dist/agent.js; build the scene first
aex run . --web                            # test the scene in a browser
curl -s localhost:<port>/portal.v1/ | grep scene.v1  # the card must list scene.v1
aex pack . && aex check <name>.axe         # pack --verbose lists include/exclude decisions
aex publish .                              # ask the creator first; --public too
```

- `aex run` uses the default PIC profile (initially `agency`). Choose a saved
  profile with `--pic <name>`. Use `aex setup` for local providers or
  `aex login` for Agency. Inspect the choices with `aex pic list --json`.
- `aex run` checks the registry for a newer guest image on every run. If
  the scene is rejected with `bundle-unsupported`, look for inline
  `{ base64 }` entries in the bundle (a hand-written server can still send
  them) and replace them with `{ file }` entries; if there are none, the
  image is stale: update `aex`, or pass `--image` with a newer tag.
- `aex pack` does not build. Build the scene and the agent first, or a stale
  `dist/` ships.
- `aex run` with `--api-url` defaults the model to a small one: pass `--model`.
- Never print files in `~/.config/aex/credentials/`.
