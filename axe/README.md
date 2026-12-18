# axe — Agent eXecution Environment

axe defines how an agent is packaged and what it gets when it runs:

- **The bundle.** An agent is a directory with an `agent.json` manifest, the
  program that serves the agent, and its assets. `aex pack` turns it into one `.axe` file: a
  deterministic zip with a lockfile, so the same source always gives the same
  bytes.
- **The process contract.** The host unpacks the bundle and starts its
  `entrypoint`. The agent serves [Portal](../portal) to clients.
- **Personal Intelligence and Context (PIC).** The model broker supplies
  inference. The runtime MCP profile (RT) supplies memory, connectors,
  approvals and other capabilities available to the run. A host can supply
  these services or connect the agent to another provider.

Agency's in-guest daemon is called `agrt`.

Start with [specs/README.md](specs/README.md), the index of the specs and the
definition of PIC. Complete agents are in
[5d-tech/agents](https://github.com/5d-tech/agents).

## Specs

| File | What it is |
|---|---|
| [specs/file-format.md](specs/file-format.md) | `agent.json` and the `.axe` bundle format. |
| [specs/RuntimeMCP.md](specs/RuntimeMCP.md) | RT, the runtime MCP profile: host capabilities an agent calls. |
| [specs/agent-process.md](specs/agent-process.md) | The agent process contract: how a host starts any agent process, its environment, readiness and folders. |
| [specs/ModelBroker.md](specs/ModelBroker.md) | The inference endpoint (`PIC_TOKENS_URL`) and model aliases. |
| [specs/reference-agent.json](specs/reference-agent.json) | A reference manifest in the current format. |
| `specs/*.json`, [specs/reference-encoder.py](specs/reference-encoder.py) | Conformance vectors, and an independent encoder that reproduces the archive vectors. |

## Implementations

| Package | Language | Contents |
|---|---|---|
| [`@axe-protocol/core`](https://github.com/5d-tech/packages/tree/main/packages/axe-protocol) | TypeScript | Manifest parsing and validation, pack, unpack and check, and the agent ref rules (`@handle/name@version`). |
| [`@5d-tech/agent-core`](https://github.com/5d-tech/packages/tree/main/packages/agent-core) | TypeScript | For an agent that runs its own entrypoint: model access through the broker, an RT client, a tool loop, and Portal helpers. `@5d-tech/agent-core/pi` connects a Pi agent. |
| [packages/rust/mcp-client](packages/rust/mcp-client) | Rust | An RT client. |

The TypeScript packages are in
[5d-tech/packages](https://github.com/5d-tech/packages) and on npm, with
`@5d-tech/scene-loop` and `@pic-protocol/core`. The
[`aex` CLI](https://github.com/5d-tech/packages/tree/main/cli), also in
5d-tech/packages, is built on `@axe-protocol/core`.
[`packages/rust/agent-telemetry`](packages/rust/agent-telemetry) is test
support for the Rust RT client and Agency's former harness, not an SDK.

Only the TypeScript package runs the axe conformance vectors in
[specs](specs) (`model-block-vectors.json`, `skill-frontmatter-vectors.json`, and
the archive vectors of `file-format.md`, which
[specs/reference-encoder.py](specs/reference-encoder.py) reproduces on its
own).
