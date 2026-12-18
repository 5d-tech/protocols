# Protocols

This repository holds two open protocols for AI agents and the
documentation for both.

Open protocols allow agents to be written once, and run anywhere.

These protocols were authored by 5D, with the intention to donate them to
a governing body in the near future.
The goal is not to re-invent the wheel, but to add tread where it currently lacks.

## The protocols

### [Portal](portal)

Portal is a client <-> agent communication protocol.
It is designed for safe, auditable, rich interactions between humans and agents.

Portal supports multiple forms of generative UI, including cards and scenes: an experimental post-chat agentic interaction paradigm.

With Portal, the chat interface and agent harness no longer need to be coupled, or co-designed.
You can speak to the same agent through a TUI, a mobile app, or a web app. Any Portal-compatible
client can talk to any agent that speaks Portal.

### [axe](axe) (Agent eXecution Environment)

axe is a packaging and execution specification for agents. It lets agents be written in any
language, use any harness, and have full code execution within a sandboxed environment.

axe consists of 3 parts:

- `agent.json`: a declarative manifest that describes metadata about the agent, how to run the agent, and what an agent needs in order to operate.
- `.axe`: reproducible files that contain all code needed to run an agent
- The process contract defines how the host starts the agent and connects it to [**PIC** (Personal Intelligence and Context)](docs/content/pages/concepts/pic.mdx), the model broker and runtime MCP profile.

**Life cycle of an axe agent:**

1. `agent.json` declares requirements
2. A tool (like the provided `aex` CLI) creates an `.axe` file based on `agent.json` and code
3. An orchestrator takes in an `.axe` file, configures PIC for that agent, and runs the agent according to `agent.json`

## How they fit together

A running axe agent can speak Portal. That is the only place the two protocols
meet: a client does not need to know how an agent is packaged or hosted, and
an axe agent works with any Portal client.

```
  client ── Portal ──▶ agent (an .axe file running in a sandbox)
                           │
                           └── PIC ──▶ model inference and personal context
```

Each protocol has its own folder, with its specs (normative documents, a
schema, conformance vectors) in `specs/`. The TypeScript SDKs are in
[5d-tech/packages](https://github.com/5d-tech/packages) and on npm. Start
with [portal/README.md](portal/README.md) and [axe/README.md](axe/README.md).

[PIC](axe/specs/README.md) lets an agent call models and use the person's
context, memory and connected services within the permissions of a run.
The host can provide PIC itself or connect an independent provider.
Agency's guest daemon, `agrt`, installs and starts the agent.

## Tools

- **[aex](https://github.com/5d-tech/packages/tree/main/cli)**: the command line for agent authors. It creates an agent,
  packs and checks `.axe` files, runs an agent in a local microVM, opens a
  terminal chat with it, and publishes it to an index. It is developed in
  [5d-tech/packages](https://github.com/5d-tech/packages) and released on
  npm as `@5d-tech/aex-cli`. The [AEX architecture overview](docs/content/pages/cli/architecture.mdx)
  shows how a run uses Agency, configured providers or a custom PIC.
  Run `aex setup` to
  [connect your own providers](https://github.com/5d-tech/packages/blob/main/cli/README.md#local-pic-providers), then
  `aex pic list --json` to [inspect profiles from a script](https://github.com/5d-tech/packages/blob/main/cli/README.md#json-output-for-scripts).
- **[@pic-protocol/core](https://github.com/5d-tech/packages/tree/main/packages/pic-protocol)** supplies the model broker and runtime MCP
  service for hosts, including `aex` with a local PIC profile.
- **[docs](docs)**: the developer documentation site, with guides for aex,
  agent packaging and Portal.
- **[5d-tech/agents](https://github.com/5d-tech/agents)**: complete example
  agents. `chess` is a custom Portal server, `one-file` has four small agents
  to start from, `morphy` is a Pi coding agent, and `bank-auth` is a remote
  Portal server with user sign-in.

## Repository layout

```
portal/
  specs/         Portal.md, main.tsp (TypeSpec), HTML snippets, vectors
axe/
  specs/         file-format.md (agent.json and the packaged file),
                 RuntimeMCP.md, ModelBroker.md, agent-process.md (PIC and process contract),
                 vectors, a reference manifest
  packages/rust/ Rust RT client (mcp-client) and its test support
docs/            the documentation site
```

The TypeScript SDKs (`@portal-protocol/core`, `@axe-protocol/core`, `@5d-tech/agent-core`,
`@5d-tech/scene-loop`, `@pic-protocol/core`) and `aex` are in
[5d-tech/packages](https://github.com/5d-tech/packages). Example agents are in
[5d-tech/agents](https://github.com/5d-tech/agents).

## Status

The protocols are in preview. They can still change, but changes are additive
where possible, and every wire change updates its spec and its vectors in the
same change. See [INSTALL.md](INSTALL.md) to work from a clone.
`@5d-tech/aex-cli` and the SDKs are released from
[5d-tech/packages](https://github.com/5d-tech/packages).

## Getting started

- Read the [Portal](portal/README.md) and [axe](axe/README.md) overviews,
  then the specs they link.
- To build and run a first agent, follow the
  [quickstart](docs/content/pages/tutorials/first-agent.mdx) on the docs site.
- To install the tools, follow [INSTALL.md](INSTALL.md), or give it to your
  coding agent. [AGENTS.md](AGENTS.md) gives a coding agent the context of
  this repository.
- To contribute, see [CONTRIBUTING.md](CONTRIBUTING.md).

## FAQ

### Why isn't Portal built on JSON-RPC, like MCP and A2A?

Because Portal is not request/response. A command returns only an
acknowledgement. Its results are durable events in a session log that every
client of the session sees and any client can replay. That log needs things
JSON-RPC does not define:

- **Resumable delivery.** Each durable event's SSE `id:` is its sequence, so
  a client resumes a dropped stream with `Last-Event-ID` and never silently
  loses history ([Subscription and replay](portal/specs/Portal.md#subscription-and-replay)).
- **Idempotency that survives restarts.** A command's `commandId` and the
  digest of its payload make a retry safe even after the agent is rebuilt
  from its log. A JSON-RPC `id` only pairs a response with a request on one
  connection ([Idempotency](portal/specs/Portal.md#idempotency)).
- **Errors and auth that intermediaries can act on.** Refusals are HTTP
  statuses with stable codes, and a `401` challenge tells a streaming client
  whether to sign in or refresh. Proxies, gateways and logs can route by
  path and status without parsing bodies
  ([Errors](portal/specs/Portal.md#errors)).

Plain HTTP and server-sent events give all of this, and browsers support them
natively. Where an interaction really is a remote call, these protocols do
use JSON-RPC: an agent's calls to its host's runtime tools are MCP
([RuntimeMCP.md](axe/specs/RuntimeMCP.md)).

A JSON-RPC binding (for example over stdio or WebSocket) would be a
mechanical mapping: each command type becomes a method, and `commandId` and
`sequence` keep their meaning. It can be added later without changing the
protocol's semantics.

## License

[Apache-2.0](LICENSE).
