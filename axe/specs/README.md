# axe specifications

axe (Agent eXecution Environment) is an open protocol for packaging an agent and
running it. The [agent file](file-format.md) packages the manifest, entrypoint
and assets in a reproducible `.axe` archive. The [process contract](agent-process.md)
defines how a host starts the agent and configures access to its services.

**PIC (Personal Intelligence and Context)** is the interface a running agent
uses to access intelligence and personal context. It has two parts.

- The [model broker](ModelBroker.md) serves inference through model aliases.
- The [runtime MCP profile](RuntimeMCP.md) (RT) exposes capabilities such as
  memory, connectors, approvals and scheduling, subject to the run's grants.

[PIC sign-in](PICSignIn.md) describes direct access with a run bearer and
proposes how an app can [discover authentication methods, services and model
types](PICSignIn.md#provider-information) before it requests access.

The host declares the [PIC compatibility date](agent-process.md#runtime-version)
through `PIC_VERSION` and, when RT is available,
through `runtimeVersion` in `rt://info`.

The agent speaks [Portal](../../portal/specs/Portal.md) to its client. The
client, agent, host and PIC provider can be chosen independently.

Agency (by 5D) is one host of axe and its first implementation. The specs are
host-neutral. What is specific to Agency is in [agency.md](agency.md). Agency's
in-guest daemon is named `agrt`; the specs do not depend on that program, and
mention it only as "Agency's implementation".

The keywords **MUST**, **MUST NOT**, **SHOULD**, **SHOULD NOT**, and **MAY** in these
documents have their RFC 2119 meanings.

## Terms

| Term | Meaning |
| --- | --- |
| **agent file** | The packed agent: one `.axe` file ([file-format.md](file-format.md)). |
| **bundle** | The files an agent file contains, once extracted. The directory they are extracted into is the **bundle root**. |
| **host** | The system that provisions the sandbox, starts the agent process and configures its access to runtime services. |
| **PIC provider** (runtime provider) | The system that supplies model inference through the model broker and capabilities such as memory, personal context and third-party connectors through RT. The host can act as the PIC provider or use an independent one. |
| **index** | A place that stores and lists published agent files, from which a host fetches them. The publish and index API is out of scope for now. |
| **platform** | A host together with its index and user-facing product. These specs say "host" for the part they constrain. |
| **sandbox** (or **guest**) | The isolated machine or container a host runs one agent in. |
| **agent process** | The process inside the sandbox that serves the agent over Portal ([agent-process.md](agent-process.md)). |
| **entrypoint** | The command an agent file declares to start its own agent process (`entrypoint` in `agent.json`). Every agent file has one. |
| **harness** | The agent loop inside an agent process: what turns a prompt into model calls and tool calls (for example Pi, through `@5d-tech/agent-core/pi`). The agent file brings it; a host provides none. |
| **owner** | The person who launches an agent and decides its grants and approvals. |
| **user** | The person the agent serves in a conversation. Often the same person as the owner. |
| **launch** | One start of an agent for an owner. The host pins models, resolves grants and issues the run's credential, either directly or through a runtime provider. |
| **run** (or **runtime session**) | What one launch's credential identifies. RT and the model broker scope everything to it. |
| **grant** | A capability the owner allowed for a run. In RT, registration is the grant. |

Where these specifications say that the host serves RT or the model broker,
a runtime provider can serve it on the host's behalf. The same requirements
apply in either case.

## Reading order

1. [file-format.md](file-format.md): the agent file and `agent.json`.
2. [agent-process.md](agent-process.md): the agent process contract (how the process is
   started, its environment, readiness, signals, folders).
3. [RuntimeMCP.md](RuntimeMCP.md): RT, the runtime MCP profile, with its tools and
   resources.
4. [ModelBroker.md](ModelBroker.md): the model broker.
5. [PICSignIn.md](PICSignIn.md): access from a host, an app or an MCP client.
6. [agency.md](agency.md): how Agency implements all of the above (informative).

## Status of each document

| Document | Status |
| --- | --- |
| [file-format.md](file-format.md) | Normative, v1. Implemented by `packages/axe-protocol` (pack, unpack, check) and by Agency. |
| [agent-process.md](agent-process.md) | Normative, v1. Implemented by Agency (its agrt daemon starts the process) and by `aex run`. |
| [RuntimeMCP.md](RuntimeMCP.md) | Normative, profile v1. Implemented by Agency; partial local implementation in [@pic-protocol/core](https://github.com/5d-tech/packages/blob/main/packages/pic-protocol/README.md). Clients: `axe/packages/rust/mcp-client`, `packages/agent-core`. |
| [ModelBroker.md](ModelBroker.md) | Normative, v1. Implemented by Agency; chat, image, speech and SystemOne routes in [@pic-protocol/core](https://github.com/5d-tech/packages/blob/main/packages/pic-protocol/README.md). Client: `packages/agent-core`. |
| [PICSignIn.md](PICSignIn.md) | Draft extension. The provisioned bearer path is part of v1. Provider information, OAuth, pairing and session endpoints are proposed. |
| [agency.md](agency.md) | Informative. Agency's choices; not required of another host. |
| [reference-agent.json](reference-agent.json) | A reference manifest in the current shape; `packages/axe-protocol/src/manifest.test.ts` parses it. |

Every interface here should eventually have an implementation outside Agency too.
The local PIC provider's README records its implemented capabilities and remaining gaps.

## Conformance vectors

TypeScript paths under `packages/` are in
[5d-tech/packages](https://github.com/5d-tech/packages), which runs these
vectors from a protocols checkout beside it. Paths under
`axe/packages/rust/` are in this repository.

| Vector | What it fixes | Run by |
| --- | --- | --- |
| [pic-sign-in-vectors.json](pic-sign-in-vectors.json) | Direct bearer access and proposed sign-in cases. | HTTP tests in `packages/pic-protocol/tests/mcp-http.test.ts` exercise the bearer cases. The draft cases await implementation. |
| [runtime-header-vectors.json](runtime-header-vectors.json) | RT tool parameter headers and invalid annotations. | TypeScript and Rust clients, local PIC provider. |
| [runtime-transport-vectors.json](runtime-transport-vectors.json) | RT request headers, replies and error handling. | TypeScript in `packages/agent-core/tests/runtime-transport.test.ts` and Rust in `axe/packages/rust/mcp-client/tests/transport.rs`. |
| [pic-info-vectors.json](pic-info-vectors.json) | [PIC information](RuntimeMCP.md#pic-information), paired v2/v3 documents and invalid patches. | TypeScript provider and reader, Rust client. |
| [runtime-version-vectors.json](runtime-version-vectors.json) | Reading the [PIC compatibility date](agent-process.md#runtime-version) and checking a minimum. | TypeScript in `packages/agent-core/tests/runtime-version.test.ts` and Rust in `axe/packages/rust/mcp-client/src/runtime_version.rs`. |
| Deflate vectors, file-format.md §3.8 | The canonical deflate stream. | TypeScript: `packages/axe-protocol/src/bundle/deflate.test.ts`. |
| Archive vectors 1 and 2, file-format.md §3.8 | The container bytes (framing, and compression in the archive). | TypeScript: `packages/axe-protocol/src/bundle/pack.test.ts`. Python: [reference-encoder.py](reference-encoder.py). |
| Agent file vector, file-format.md §6.3 | The lockfile bytes, and a complete agent file a checker accepts. | TypeScript: `packages/axe-protocol/src/bundle/pack.test.ts`. Python: [reference-encoder.py](reference-encoder.py). |
| Duplicate path in lockfile `files`, file-format.md §8 step 2 | A checker rejects it with `LOCKFILE_INVALID`. | TypeScript: `packages/axe-protocol/src/bundle/validate.test.ts` (`duplicate lockfile paths`). It has no shared vector: the archive and agent file vectors are accepted byte sequences, and the Python reference encoder only writes archives, it has no checker. |
| [model-block-vectors.json](model-block-vectors.json) | Parsing and normalizing `runtime.model` (file-format.md §5.1). | TypeScript: `packages/axe-protocol/src/model-block-vectors.test.ts`. No Rust package in this repository runs it; Agency's Rust manifest parser runs a copy outside it. |
| [request-schema-vectors.json](request-schema-vectors.json) | The request schema profile (RuntimeMCP.md, "Request schemas"), and which chat, image, speech and SystemOne requests are valid against a schema (ModelBroker.md, "The chat request schema", "Image routes" and "The speech route"; agency.md, "The SystemOne route"). The rules a schema cannot express are not in it. | TypeScript: `packages/axe-protocol/src/request-schema-vectors.test.ts`, with a general JSON Schema validator. The local broker exercises the SystemOne subset in `packages/pic-protocol/tests/systemone.test.ts`. |
| [skill-frontmatter-vectors.json](skill-frontmatter-vectors.json) | The `SKILL.md` frontmatter subset (file-format.md §5.3.1). | TypeScript: `packages/axe-protocol/src/skill-frontmatter.test.ts`. No other implementation runs it yet. |
| [target-vectors.json](target-vectors.json) | Preserving omitted and explicit guest profiles and rejecting invalid `env.target` values (file-format.md §5.1). | TypeScript in `packages/axe-protocol/src/manifest.test.ts`. |
| [resource-vectors.json](resource-vectors.json) | Validating guest memory, vCPU, and disk requests in `env.resources` (file-format.md §5.1). | TypeScript in `packages/axe-protocol/src/manifest.test.ts`. |
| [schedule-vectors.json](schedule-vectors.json) | Parsing `schedule` and `runtime.schedule` (file-format.md §5.1). | TypeScript: `packages/axe-protocol/src/schedule-vectors.test.ts`. No other implementation runs it yet. |
| [approval-result-vectors.json](approval-result-vectors.json) | The approval wait of a `tools/call` result, and the Portal block payload made from it (RuntimeMCP.md, "Approvals (MRTR)"), including metadata precedence. | TypeScript: `packages/agent-core/tests/approval-result-vectors.test.ts`. No other implementation runs it yet. |

Run the Python encoder from the repository root with `python3
axe/specs/reference-encoder.py`. It prints the size and SHA-256 of each archive
vector and of the agent file vector's lockfile and archive.
