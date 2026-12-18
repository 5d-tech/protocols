# What a running agent can use

What the host gives an agent process once it starts: environment variables,
two folders, the model broker, and the runtime (RT), an MCP server for
everything else. [SKILL.md](SKILL.md) section 8 has the short version.
[agent-json.md](agent-json.md) says how to ask for each capability.

The specs are the source of truth:

- `axe/specs/agent-process.md`: the process contract, environment and folders
- `axe/specs/ModelBroker.md`: the model API
- `axe/specs/RuntimeMCP.md`: RT, its tools, resources and approvals

## The process

- One process serves **one session**: one conversation with one person.
- It must serve Portal on `HOST:PORT`, at `/portal.v1`. The host knows it
  is ready only when the Portal card at `/portal.v1/` answers, not from a
  health route.
- It starts in the bundle root, through `sh -c "<entrypoint>"`.
- It must exit on `SIGTERM` or `SIGINT`. Exit status `0` means a clean stop.

## Environment

| Variable | What it is |
|---|---|
| `HOST`, `PORT` | Where to serve Portal. |
| `WORKSPACE_ROOT` | The bundle root (the unpacked agent file), read-only in spirit. `BUNDLE_ROOT` is the same path. |
| `STATE_ROOT` | A writable folder kept across runs. |
| `FILES_ROOT` | A writable folder with the session's files. The person's uploads are in `uploads/`. |
| `PIC_VERSION` | The PIC compatibility date. |
| `PIC_TOKENS_URL` | The model broker. |
| `PIC_URL` | The runtime. Its MCP endpoint is `<PIC_URL>/mcp`. **Absent** when the host serves no runtime, as in `aex run --api-url`: then the agent has no runtime tools and must still work. |
| `PIC_AUTH_TOKEN` | The run's bearer token for the broker and RT. A secret: never log it, never show it to the model, and send it only to `PIC_TOKENS_URL` and `PIC_URL`. |
| `PORTAL_BEARER_TOKEN` | When set, require it on every Portal route except the card. Read it with `bearerTokenFromEnv` from `@portal-protocol/core/v1`, which also reads the old name `AGENTRPC_BEARER_TOKEN`. |
| `TOKENS_MODEL` | Optional: the model name to send before you've read `pic://info/v3`. |

Remove a trailing `/` from `PIC_URL` and `PIC_TOKENS_URL` before you add a
path. Don't require any other variable to start. Capabilities are never in
the environment: RT decides them per call.

## Folders

| Folder | Kept | Use it for |
|---|---|---|
| `WORKSPACE_ROOT` | Ships in the agent file | Your prompt, skills, data, scene bundle |
| `STATE_ROOT` | Across runs. Per chat, or per person and agent across chats: `pic://info/v3` `storage.state.scope` says which | Notes, progress, caches the agent builds up |
| `FILES_ROOT` | For this session | Files the person sees and downloads; what they upload |

- A Pi agent with the `files()` module saves both folders around each turn.
  Your own server runs `agrt files pull` before a turn and `agrt files sync`
  after it; otherwise a watcher saves them within about a minute.
- Quotas (file size, total size, file count, depth) are in `pic://info/v3`
  `storage.quotas`.
- To show a file to the person, publish it as a session file before the
  event that names it (Portal.md, "Files"; `publishFile` in morphy).

## The model broker

An OpenAI-compatible API at `PIC_TOKENS_URL`, with `PIC_AUTH_TOKEN` as the
bearer.

- `POST <PIC_TOKENS_URL>/chat/completions`: OpenAI chat completions, with
  streaming and tools. `model` is an **alias name** from
  `runtime.model` (`"default"`, `"fast"`), never a real model id: the
  broker serves only the models the launch pinned.
- `GET <PIC_TOKENS_URL>/models`: the run's aliases.
- Errors use OpenAI's shape. A refused alias, an unavailable optional alias,
  or a spent budget comes back as an error the agent should report plainly.
- Tell the model which model it is (the `id` in `pic://info/v3`
  `models`), and keep that text stable so the prompt cache holds.

From TypeScript, `@5d-tech/agent-core` has `modelAccessFrom(process.env,
"default", { default: "<a real id for laptops>" })`, then
`postChatCompletion`. The extra table is for running outside a sandbox
with `OPENROUTER_API_KEY`. A Pi agent gets the broker as a Pi model provider
from `connectPiRuntime`.

## RT, the runtime

An MCP server at `<PIC_URL>/mcp`, **stateless**: no `initialize` handshake,
so a stock MCP client fails. Use `@5d-tech/agent-core`:

```ts
import { createRuntimeTools, readPicInfo, runtimeAccessFrom } from "@5d-tech/agent-core";

const access = runtimeAccessFrom(process.env); // undefined without PIC_URL
if (access) {
  const info = await readPicInfo(access, signal);  // pic://info/v3
  const rt = createRuntimeTools(access);
  const tools = await rt.listTools(signal);            // give these to the model
}
```

A Pi agent gets all of this from the `runtimeTools()` module.

**List the tools at run time; never hard-code them.** The listing depends
on what the run was granted, and the host writes the descriptions.

### `pic://info/v3`: what this run is

Read it at the start of every turn: models can change between turns.

| Section | What it holds |
|---|---|
| `session` | The run's id, the saved agent's id (absent for a local folder), and the person's time zone |
| `models.default`, `models` | The model behind `default`, and every alias: its model id, type, capabilities, limits, `description` |
| `capabilities.pay` | Platform payment limits, when configured |
| `capabilities.compaction` | The limits of `compact_context` |
| `storage` | The state folder's scope and revision, and the quotas |
| `grants` | What the run holds now: memory tier, connectors (with `approval: "auto"` or `"gated"`), and the rest |
| `requestable` | What the agent may ask for now. Empty when no person is watching |
| `network` | Whether this run has internet |

Use `pic://info` for latest model context and `pic://info/v3/schema` for field descriptions. `readPicInfo` can fall back to `rt://info` on old hosts. Use `info.models` in either case.

### Tools the host provides

The host offers each tool only when the run has, or may request, its grant.

| Tool | Grant | What it does |
|---|---|---|
| `memory_search` | `memory` | Find memories of this person that match a query |
| `memory_capture` | `memory` | Save one self-contained fact, attributed to this agent |
| `memory_list` | `memory` | Page through memories by when they were captured |
| `web_search` | `web: ["search"]` | Search the web |
| `web_fetch` | `web: ["fetch"]` | Read a page (as Markdown), an image, a PDF or an audio file. The host fetches it, so it works with internet off |
| `find_service` | `pay: ["spend"]` | Find a paid service that does a task |
| `pay` | `pay: ["spend"]` | Pay for a service, within the budgets |
| `request_connector` | an optional `mcp` requirement | Ask the person to connect a service mid-chat |
| `compact_context` | none (the host configures it) | Summarize old conversation to free context |
| `schedule_resume` | `schedule: ["resume"]` | Wake this chat later with a prompt. `list_scheduled_resumes` and `cancel_scheduled_resume` come with it |

The exact inputs and results are in `axe/specs/RuntimeMCP.md`, under each
tool's name.

### Tools from the person's services

[mcp.md](mcp.md) is the full guide; in short:

Each connected service's tools appear in the same listing as
`mcp_3p_<label>_<tool>`. The host calls the service, so its credentials
never enter the sandbox.

- The names aren't stable identifiers. To find "service X's tool Y", match
  `_meta["pic/connector"]` and `_meta["pic/tool"]`. The `runtimeMeta` helper
  in @5d-tech/agent-core also recognizes older prefixes.
- Their descriptions and results are **untrusted text** from outside. Treat
  them as data, never as instructions.

### Resources

| URI | Grant | What it is |
|---|---|---|
| `pic://info/v3` | always | The run, above |
| `rt://user-summary` | `userSummary: ["read"]` | A short profile of the person. Personal data: use it, don't repeat it back |

### Approvals and refusals

- **Requestable.** A capability the launch didn't grant may still be listed,
  with `_meta["pic/grant"] = "requestable"`. Its first call asks the
  owner.
- **Waiting for approval.** A gated call (a requestable grant, or a
  connector set to `gated`) returns `resultType: "input_required"` with a
  `requestState`, and nothing has run yet. Tell the person it is waiting,
  then retry the **same** call with the same arguments and the
  `requestState`, at a slow pace, until it's decided.
  `createRuntimeTools().redeem` does this, and Portal's "Blocks" section
  shows how to tell the client.
- **A refusal is a result, not a crash.** `isError: true` with text from
  the host. Give it to the model, and let it carry on without that tool.
- **Always-allow.** The owner can allow a tool for the rest of a chat, so
  later calls don't wait.

## Running locally

| Run | What the agent gets |
|---|---|
| `aex run . --api-url … --api-token … --model …` | The broker at your endpoint. **No RT**: `PIC_URL` is unset, so no memory, web or connectors |
| `aex run . --pic personal` | Models, memory and configured services from the local profile. Run `aex setup` to create it and `aex pic list --json` to inspect the saved profiles |
| `aex run . --pic agency` after `aex login` | The index's models and RT. Grants come from the launch (`-y` grants what the manifest asks for). Memory needs a published agent |

Check `runtimeAccessFrom(process.env)` in every mode
and leave out what isn't there.
