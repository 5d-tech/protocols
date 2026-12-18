# agent.json: every field

The manifest at the root of an agent's folder. [SKILL.md](SKILL.md) section 6
has the short version; this page lists every field. The spec is
`axe/specs/file-format.md` §5 (and "Scheduled turns" at its end); the schema
is `AgentManifestSchema` in `@axe-protocol/core` (`src/manifest.ts` in
[5d-tech/packages](https://github.com/5d-tech/packages/tree/main/packages/axe-protocol)); a complete
example is `axe/specs/reference-agent.json`. `aex pack` and `aex check` reject a
manifest the schema rejects.

`agent.json` describes the agent's **environment**: who it is, what the host
must provide, and how it starts. It does not configure the agent's own
program. The program reads its own files (`SYSTEM.md`, skills, data) from the
bundle.

## Required

```json
{
  "name": "my-agent",
  "version": "0.1.0",
  "manifestVersion": 1,
  "entrypoint": "bun dist/agent.js"
}
```

| Field | Rules |
|---|---|
| `name` | 1 to 100 characters: letters, digits, `.`, `_`, `-`; it doesn't start with `.`. Case-sensitive. It is the `name` in `@owner/name` and the default file name, `<name>.axe`. |
| `version` | SemVer 2.0.0 (`0.1.0`, `1.2.0-beta.1`). Raise it for every publish. |
| `manifestVersion` | Always `1`. |
| `entrypoint` | The command the host runs (with `sh -c`, in the bundle root) to start the agent. It must serve Portal on `HOST:PORT`. A prebuilt entrypoint avoids a build at startup. |

## Presentation

| Field | What it is |
|---|---|
| `displayName` | The title people see, 1 to 80 characters. `name` stays the slug. |
| `about.summary` | One line about the agent, at most 140 characters. Required when `about` is present. |
| `about.description` | Longer instructions for the person using it. No limit. |
| `visuals.icon` | An `https:` URL, or a path to a file the bundle ships (`icon.png`). `pack` refuses a local icon that `files` drops. |
| `visuals.creatorColor` | One color the author picked, as CSS hex or `rgb()`/`rgba()`; a host may derive any other colors from it. |
| `repo` | Optional. Leave it out when the source is not public; nothing requires it. Where the agent's source code is: an `https:` URL, at most 2,048 characters, with no credentials in it. It can name a folder (`https://github.com/me/agents/tree/main/my-agent`). A host may show it as a link; nothing checks it. |
| `documentation` | Optional. Where the agent's documentation is: an `https:` URL with the same rules as `repo`. A host may show it as a link. |
| `meta.tags` | Up to 10 catalog labels, 1 to 32 characters each. |
| `meta.harness` | The framework the program is built on, such as `"pi"`. A hint only: it never changes how the agent starts. |

A host may ignore any presentation field.

## What ships: `files`

An ordered allowlist of what `aex pack` puts in the agent file, at most 256
patterns. Leave it out and every file ships.

- Patterns are relative to the bundle root. `**` crosses folders. A pattern
  without a `/` matches only at the root (`*.md` doesn't match `docs/a.md`).
  A plain folder name means everything under it.
- `!` excludes. Patterns apply in order and the **last match wins**.
- `agent.json` always ships. `node_modules/` and `.git/` are never read.
- `pack` refuses a list that drops a file the manifest names (a local icon,
  `schedule.promptPath`), and prints what each pattern kept and dropped.

```json
{ "files": ["dist/**", "SYSTEM.md", ".agents/**", "icon.png"] }
```

List the files the agent needs from the bundle, such as its entrypoint,
prompts, skills and scene assets. If `setup` builds the entrypoint, include
the source, build script and dependency files it uses.

## What the host provides: `runtime`

Each entry is a **request** that the owner consents to when they launch the
agent, never a guarantee: the owner may grant less, or more. A capability
that isn't granted at launch is usually *requestable*: its tool is listed,
and its first call asks the owner. So the agent must cope with a refusal.
Ask only for what the agent uses. [runtime.md](runtime.md) says what each
grant gives the agent at run time.

### `runtime.model`

The models the agent needs. Leave it out to take the host's default model.

**One model:**

```json
{ "model": { "capabilities": ["tool_use"], "recommended": ["anthropic/claude-opus-4"] } }
```

**Named aliases**, for an agent that uses more than one model:

```json
{
  "model": {
    "default": { "capabilities": ["tool_use"], "description": "Talks with the person and runs the tools." },
    "fast": { "recommended": ["deepseek/deepseek-v4-flash"], "description": "Titles and summaries." },
    "vision": { "capabilities": ["vision"], "optional": true }
  }
}
```

- The agent sends the **alias name** as the `model` of a request to the model
  broker, and the broker serves the model the launch pinned to that alias.
  The agent never names a real model id.
- Alias names match `^[a-z][a-z0-9_-]{0,31}$`; at most 8 aliases. `default`
  is the model when a request names none, and it must be a text model.
- A slot's keys:
  - `type`: `"llm"` (a text model, the default), `"systemone"` (a
    typed-decision model), `"image"` (an image model) or `"speech"` (a
    text-to-speech model)
  - `capabilities`: what the model **must** have: `tool_use`, `vision`,
    `long_context` (`llm` only); `edit`, which means it also takes input
    images (`image` only); `instructions`, which means it takes a style
    prompt, and `timestamps`, which means it can return the time of each
    word (`speech` only)
  - `languages` (`speech` only): the languages the model **must** speak, as
    BCP 47 tags such as `en` or `pt-BR`, at most 16
  - `recommended`: up to 8 model ids the author prefers, best first. A
    suggestion only.
  - `optional`: `true` lets the launch go ahead without this alias, and
    requests that name it are refused. A required alias that no model
    satisfies fails the launch.
  - `description`: up to 200 characters, shown to the owner and in
    `rt://info`
- The two forms don't mix: an object with `capabilities` or `recommended`
  at the top is the one-model form.

### The other grants

| Field | Values | Gives the agent |
|---|---|---|
| `memory` | `["owned"]` or `["shared"]` | `owned`: read and write its own memories of this person. `shared`: that, plus reading every agent's memories of this person. Local PIC can supply memory to unpublished agents. Check the run’s grants. |
| `web` | `"search"`, `"fetch"` | The host's `web_search` and `web_fetch` tools. `fetch` is the only way to read a page when internet is off. |
| `mcp` | `{ "<key>": requirement }` | The person's connected services (connectors), whose tools the host serves through the runtime. See below. |
| `userSummary` | `["read"]` | The `rt://user-summary` resource: a short profile of the person. Personal data; never granted by default. |
| `pay` | `["spend"]` | The `find_service` and `pay` tools, within the run's budgets. |
| `schedule` | `["resume"]` | `schedule_resume` and its list and cancel tools, so the agent can wake itself up later in the same chat. |

An **`mcp` requirement** is keyed by a name of your choosing
(`^[A-Za-z0-9._-]+$`):

```json
{
  "mcp": {
    "linear": { "type": "http", "url": "https://mcp.linear.app/mcp", "required": true, "auth": "oauth" }
  }
}
```

- `http`: the server's URL, with no credentials in it. `auth` is `"oauth"`
  (the default), `"api_key"` or `"none"`.
- `stdio` entries are in the schema but **not supported yet**: no host
  starts the server or supplies its secrets, and `aex pack` warns. Don't
  write one.
- `required: true` means a chat can't start without it. An optional one can
  be connected mid-chat with `request_connector`.
- The agent never holds the service's credentials: the host calls the
  service and serves its tools to the agent as `mcp_3p_<label>_<tool>`.

[mcp.md](mcp.md) says how to use them from the agent, and how to test them.

## Internet: `network`

| Value | Meaning |
|---|---|
| `"none"` (default) | No outbound network beyond the host's own APIs (the runtime, the model broker). Read pages with `web_fetch`. The owner may still turn internet on at launch. |
| `"*"` | The agent needs open internet. A host never turns it off. |

Set `"network": "*"` if the agent needs to install packages from a public
registry. With `"network": "none"`, it must start and serve with internet
off, when the registry is unreachable. The `network` section of `rt://info`
reports the current run's internet access.

## Scheduled turns: `schedule`

A turn the host starts on a timer, in the person's time zone:

```json
{ "schedule": { "cron": "0 8 * * 1-5", "promptPath": "prompts/morning.md" } }
```

- `cron` has five fields (minute, hour, day of month, month, day of week),
  with no seconds.
- Exactly one of `prompt` (at most 4,000 characters) or `promptPath` (a
  text file the bundle ships, at most 16 KiB).
- The owner consents before scheduled turns start. A host without background
  runs ignores it.
- The prompt arrives as a Portal `trigger` with `handle: "cron"`.

This is a fixed schedule. For "remind me tomorrow", use
`runtime.schedule: ["resume"]` instead.

## Start-up and image

| Field | What it is |
|---|---|
| `setup` | A command run once, in the bundle root, before the first start. Use it to unpack a bundled archive, install dependencies or build the entrypoint. |
| `protocol` | `"portal.v1"` (the default). `"agentrpc.v1"` is the old name for the same protocol. Leave it out. |
| `env.requires` | Tools the guest must provide, by name with an optional version, e.g. `["bun", "node@24"]`. The host decides how to provide them. Agency validates and stores the list. It neither checks the guest image for those tools nor installs them. |
| `env.target` | Omit to let the host choose a guest. Set `"linux/amd64-glibc"` for an agent that needs x86-64 Linux with glibc 2.36 or newer. |

## Limits

The agent file is at most 2 GiB compressed, 8 GiB unpacked and 150,000
files, and `agent.json` is at most 1 MiB (`axe/specs/file-format.md` §10).

## Checks before you pack

- [ ] `entrypoint` can start the agent after `setup` completes.
- [ ] `files` includes the inputs that `setup` and the agent need from the bundle.
- [ ] `runtime` asks for nothing the agent doesn't use, and the agent still
      works when a grant is refused.
- [ ] `network` is `"none"` unless the agent really needs open internet.
- [ ] No secret anywhere in the folder: `mcp` `env` holds names only.
- [ ] `version` is higher than the last published one.
