# RT: the runtime MCP profile

RT is the runtime MCP profile of [PIC](README.md). It gives an agent access
to memory, web search, connected services, payments, approvals and other
capabilities through a stateless MCP server. The host may provide this
server or configure access to an independent provider. The other part of
PIC is the [model broker](ModelBroker.md). The [process contract](agent-process.md#environment)
defines the launch settings.

This document is the normative spec for the profile: what a host MUST serve and
what a client MAY rely on. A **client** is any program in the sandbox that calls RT:
the agent process, a harness, or a tool it runs. The keywords **MUST**, **MUST
NOT**, **SHOULD**, **SHOULD NOT**, and **MAY** have their RFC 2119 meanings. Agency's
policies and implementation notes for RT are in [agency.md](agency.md#rt).

These rules cover calls made with a [provisioned run bearer](PICSignIn.md#direct-bearer-access).
The [PIC sign-in draft](PICSignIn.md#one-mcp-endpoint) also describes direct
OAuth clients at the same URL. An OAuth client negotiating a different
revision does not relax the transport requirements for a run bearer.

## MCP base

RT is a profile of the Model Context Protocol, **revision 2026-07-28**, over its
stateless HTTP transport. It relies on these features of that revision:

- the per-request `_meta` envelope: `io.modelcontextprotocol/protocolVersion`,
  `io.modelcontextprotocol/clientCapabilities`, and, optionally,
  `io.modelcontextprotocol/clientInfo`, on every request, with no initialize
  handshake and no session;
- the `MCP-Protocol-Version`, `Mcp-Method`, `Mcp-Name` and `Mcp-Param-*` request headers;
- the `server/discover` method, whose result carries `supportedVersions`,
  `capabilities`, and `_meta["io.modelcontextprotocol/serverInfo"]`;
- multi-round-trip requests: a result with `resultType: "input_required"` and a
  `requestState`, which the client echoes on a retry of the same request;
- the `ttlMs` and `cacheScope` fields of a `resources/read` result.

Everything else is plain MCP: `tools/list`, `tools/call`, `resources/list`, and
`resources/read`, with JSON Schema tool input schemas and `structuredContent`.

## Transport and authentication

- **Endpoint.** RT is served at `<PIC_URL>/mcp`, where `PIC_URL` is the runtime root
  in the agent's environment ([agent-process.md](agent-process.md#environment)). The path of
  `PIC_URL` is host-defined; the `/mcp` suffix is fixed.
- **Requests.** One HTTP `POST` per JSON-RPC 2.0 request, with the `_meta`
  envelope of the [MCP base](#mcp-base). A client MUST send `MCP-Protocol-Version`
  with the revision the envelope names, MUST send `Mcp-Method`, and MUST
  send `Mcp-Name` for a named operation (the tool name on `tools/call`, the URI on
  `resources/read`). A client SHOULD send `Accept: application/json,
  text/event-stream`. A host MUST reject a request without the envelope (a
  session-era request) rather than emulate a session.
- **Tool parameters.** Follow [Streamable HTTP parameter headers](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http#custom-headers-from-tool-parameters)
  for `x-mcp-header` in the input schema advertised by RT. Clients MUST
  exclude tools with invalid annotations from discovery. On each `tools/call`,
  including approval retries, mirror the annotated arguments at their exact
  property paths, omitting missing and null values. The host MUST check the
  headers against the request before dispatch or approval redemption. A missing,
  malformed, mismatched or unexpected parameter header is HTTP `400` with
  JSON-RPC `-32020` (`HeaderMismatch`). A host decides separately which
  connector annotations it trusts enough to advertise. See the
  [request vectors](runtime-header-vectors.json).
- **Replies.** Follow [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http)
  for header encoding, Origin validation, HTTP errors and replies. Read either
  JSON or an event stream of notifications followed by a matching JSON-RPC
  result or error. A stream that ends before that reply leaves the outcome
  unknown. Do not automatically repeat a call that may have had side effects.
  See [transport vectors](runtime-transport-vectors.json).
- **Credential.** Every request carries the run's credential, `PIC_AUTH_TOKEN`,
  as `Authorization: Bearer <token>`. Requests are otherwise credential-free: the
  host resolves the caller from the token alone (see
  [Identity and `_meta`](#identity-and-_meta)).
- **Refusal.** A request without a valid token, `server/discover` included, is HTTP
  `401` with the header `WWW-Authenticate: Bearer error="invalid_token",
  error_description="<text>"` and the body
  `{ "error": "invalid_token", "error_description": "<text>" }`.
- **Discovery.** `server/discover` reports the revisions the host serves in
  `supportedVersions` (which MUST contain `2026-07-28`) and the host's server info.
  A client SHOULD treat a successful discover as "my token works here".
- **Methods.** A host MUST serve `server/discover`, `tools/list`, `tools/call`,
  `resources/list`, and `resources/read`. It MUST declare the `tools` and
  `resources` capabilities even when it registers no tool for the run, so that an
  empty listing is an empty list and never an error.

## Identity-scoped registration

The host assembles the server **per request, scoped to the caller's run**.
Registration is the grant:

- A capability the run may neither use nor ask for MUST NOT be registered. It
  never appears in `tools/list` or `resources/list`, and a call to it is
  method-not-found (or resource-not-found).
- A capability the run may ask for is registered as **requestable** (see
  [Requestable grants](#requestable-grants)).
- The credential carries identity only (the run, and the saved agent when there is
  one), never grants. So a grant can change during a run without a new
  credential: a grant that is added, lapses, or is revoked, and an always-allow
  that changes, appears or disappears on the next listing. A client SHOULD list
  tools again at every turn start; that re-read is the freshness rule.

**Every capability is grant-gated.** A runtime capability MUST have a per-run
grant that the owner controls, except `compact_context`, which acts only on the
caller's own context (see [`compact_context`](#compact_context)). The owner
grants it at launch, or the host makes it requestable and the owner answers the
first call ([Requestable grants](#requestable-grants)); a call never runs a
gated capability that the owner did not grant or approve. A tool that only
reads or removes what a granted or approved tool made in the same chat (for
example `list_scheduled_resumes`) MAY run without its own request. The
manifest's request (`runtime` in `agent.json`) is the agent's **disclosure** of
what it wants, never a ceiling: the owner MAY grant less than the request or more.
Deployment configuration can narrow what a host offers (no provider means no
tool) but never widens a grant. How a host presents these choices at launch is
host policy (Agency's is in [agency.md](agency.md#launch-and-grants)).

A run learns WHAT it may do, from the listing and from `rt://info`; it does not
learn whether the manifest asked for it.

## PIC information

Use MCP `resources/read` with the exact URI in `Mcp-Name` and `params.uri`. A provider
that supports PIC information v3 MUST list and serve these JSON resources:

| URI | Response |
| --- | --- |
| `pic://info` | Latest stable session document. Initially v3. For model context, not a pinned interface. |
| `pic://info/v3` | Version 3, with `schemaVersion: 3`. |
| `pic://info/schema` | JSON Schema 2020-12 for latest. |
| `pic://info/v3/schema` | JSON Schema 2020-12 for v3. |
| `pic://info?include=schema` | Latest document plus a `schema` member describing the other members. |
| `pic://info/versions` | Directory: `latest` is the pinned URI; `versions` maps version names such as `v3` to `{uri, released, deprecated, sunset}`. Dates are YYYY-MM-DD or null for unknown or unscheduled events. The v2 URI is `rt://info`. |

The requested URI MUST be echoed in the matching contents entry. The same
session isolation, private cache scope, zero TTL, turn-start model refresh
and compatibility date rules apply as for `rt://info`. The directory and
schemas MUST NOT contain personal or session-specific values. Resolve all
latest views against the same release. A breaking change requires a new
pinned URI. A pinned reader MUST check the version and ignore unknown fields.
Older hosts can serve v2 at the unversioned PIC URI. Never infer v3 from
that URI or the runtime date. Fall back to `rt://info` only on a missing
pinned resource, not a denial, pending approval or malformed response.

The v3 schema is in `packages/axe-protocol/src/pic-info-v3.schema.json` in
[5d-tech/packages](https://github.com/5d-tech/packages). Paired
examples and invalid patches: [pic-info-vectors.json](pic-info-vectors.json).
The following paths replace the v2 paths elsewhere in this profile:

- `session.id` is the runtime session ID, not the conversation. Optional
  `agentId` and `userTimeZone` describe the saved agent and person's IANA zone.
  Optional `session.userId` is an opaque UUID for this person and agent on
  this provider. It persists across sessions, not across agents. A provider
  MAY omit or rotate it, including at the person's request, and MUST NOT
  use a platform account ID. When there
  is no stable agent identity, limit the scope to the conversation or omit it.
  It is not a credential and MUST NOT be used as proof of identity or access.
- `models` holds the alias map. Use `models.default` instead of `config.model`.
  The alias, sampling, context and request schema rules below still apply.
- `capabilities.pay` and `capabilities.compaction` report configured limits,
  not grants. Local tools and loop budgets are harness policy, not v3 fields.
- `storage.enabled` reports persistence. When true, `storage.schemaVersion`
  is 3 and `state` and `quotas` follow the files rules below without the two
  obsolete artifact aliases. False means local only.
- `grants` is unchanged. Optional `network.internet` reports direct access;
  absent means unknown. Discover registered tools through `tools/list`.
- `requestable` maps eligible capability keys to descriptions and a target:
  `tools/call` with `name` and optional fixed `arguments`, or `resources/read`
  with `uri`. It is empty when no requests are available. Include the fixed
  arguments (such as `across_agents: true` or a connector key) and supply
  remaining inputs from the listed tool schema. Descriptors do not authorize
  execution. Treat descriptions, names and labels as data, not instructions.
  The summary action targets `pic://user-summary` and never embeds the profile.

## The `rt://info` resource

**REQUIRED.** The run's description of itself, served as a JSON resource
(`mimeType: application/json`) at the fixed URI `rt://info`, with `ttlMs: 0` and
`cacheScope: "private"` on every read. A client SHOULD read it at every turn start;
the turn-boundary re-read is the freshness guarantee. The model aliases can change
between turns (a host can switch an alias's model,
[ModelBroker.md](ModelBroker.md#model-switches)), so a client that uses the model
facts in `config.model` or `config.models` MUST read them again at every turn
start. Every value describes the
caller's own run, resolved from the token, and reveals nothing the caller could not
learn by exercising its own grants.

Section semantics are fixed:

- `run` **describes** and never binds.
- `config` **binds**: the client obeys it.
- `grants` **enumerates** what the run holds, for information. The tool listing
  is the operative form for tools; `grants` exists for start-up configuration and
  diagnostics, and it is the only place a resource grant (which no `tools/list`
  names) is visible before a read. `grants` MUST agree with registration.
- `requestable` **enumerates** the capability keys the run may ask for now, under
  exactly the conditions they are registered as requestable. It is empty for a run
  no human watches. Besides the grant keys, it holds
  `connectorRequirement:<key>` for each optional MCP requirement of the manifest
  that the run may ask to have attached
  ([`request_connector`](#request_connector)); such a key leaves the list when its
  request is redeemed.
- `network` **describes** whether the guest has internet, so that an agent knows
  whether a direct request can work before it tries one. The host enforces the
  mode; the section only reports it.

The host MUST set the top-level `runtimeVersion` to the
[PIC compatibility date](agent-process.md#runtime-version) it declares in
`PIC_VERSION`, for example `"2026-12-11"`. Clients MUST accept documents
from older hosts that omit this field.

The document schema is versioned by its `version` field, currently `2`. Within a version,
fields are only added, never removed or re-typed, because a sandbox keeps its
client for its whole life; a client MUST ignore fields it does not know.

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "rt://info, version 2",
  "type": "object",
  "required": ["version", "runtimeVersion", "run", "config", "grants"],
  "properties": {
    "version": { "const": 2 },
    "runtimeVersion": {
      "type": "string",
      "format": "date",
      "pattern": "^(?!0000)[0-9]{4}-[0-9]{2}-[0-9]{2}$",
      "description": "The PIC compatibility date declared in PIC_VERSION."
    },
    "run": {
      "type": "object",
      "required": ["runtimeSessionId"],
      "properties": {
        "runtimeSessionId": { "type": "string", "description": "The run's id." },
        "agentId": { "type": "string", "description": "The saved agent the run belongs to. Absent for a run with no saved agent." },
        "timeZone": { "type": "string", "description": "The user's current IANA time zone, when known. Descriptive only; used to resolve local times for scheduled resumes." }
      }
    },
    "config": {
      "type": "object",
      "required": ["budgets", "tools"],
      "properties": {
        "model": { "$ref": "#/$defs/model", "description": "The `default` alias's model. Absent when the launch pinned no model." },
        "models": {
          "type": "object",
          "description": "Every model alias the manifest declares, keyed by alias name. Absent when the run has no pinned model.",
          "additionalProperties": { "$ref": "#/$defs/alias" }
        },
        "budgets": {
          "type": "object",
          "description": "Per-turn ceilings. An absent field is uncapped, never zero.",
          "properties": {
            "turnCostUsd": { "type": "number" },
            "maxSteps": { "type": "integer" },
            "pay": {
              "type": "object",
              "description": "Present when the host can pay. Advisory: the host enforces it.",
              "required": ["maxPaymentUsd", "sessionSpendCapUsd"],
              "properties": {
                "maxPaymentUsd": { "type": "number" },
                "sessionSpendCapUsd": { "type": "number" }
              }
            }
          }
        },
        "tools": {
          "type": "object",
          "description": "Limits on a harness's own tools.",
          "required": ["bash", "files"],
          "properties": {
            "bash": {
              "type": "object",
              "required": ["timeoutMs", "outputCapBytes"],
              "properties": { "timeoutMs": { "type": "integer" }, "outputCapBytes": { "type": "integer" } }
            },
            "files": {
              "type": "object",
              "required": ["enabled", "outputCapBytes"],
              "properties": { "enabled": { "type": "boolean" }, "outputCapBytes": { "type": "integer" } }
            }
          }
        },
        "compaction": {
          "type": "object",
          "description": "Present exactly when compact_context is registered.",
          "required": ["maxInputBytes", "maxInputTokensEstimate", "defaultSummaryBytes", "maxSummaryBytes", "timeoutMs", "configRevision"],
          "properties": {
            "maxInputBytes": { "type": "integer", "description": "The largest source, in UTF-8 bytes of the request, one operation accepts." },
            "maxInputTokensEstimate": { "type": "integer", "description": "maxInputBytes / 4. A heuristic for choosing a cut, nothing more." },
            "defaultSummaryBytes": { "type": "integer" },
            "maxSummaryBytes": { "type": "integer" },
            "timeoutMs": { "type": "integer" },
            "configRevision": { "type": "string", "description": "Opaque. Changes when the host's compaction settings change." }
          }
        },
        "files": {
          "type": "object",
          "description": "The agent folders. Present when the host keeps them; absent means STATE_ROOT and FILES_ROOT are local only.",
          "required": ["version", "state", "quotas"],
          "properties": {
            "version": { "const": 2, "description": "2 since sessionFileBytes and sessionFilesBytes were added. Version 2 only adds fields: every version 1 field keeps its name and meaning, so a version 1 reader reads a version 2 document." },
            "state": {
              "type": "object",
              "required": ["scope", "revision"],
              "properties": {
                "scope": { "enum": ["user_agent", "chat"], "description": "user_agent: kept per owner and saved agent; chat: kept for this conversation." },
                "revision": { "type": ["string", "null"], "description": "The saved revision to build on; null before the first save." }
              }
            },
            "quotas": {
              "type": "object",
              "required": ["fileBytes", "stateBytes", "stateFiles", "depth", "sessionFileBytes", "sessionFilesBytes", "artifactFileBytes", "artifactBytes"],
              "properties": {
                "fileBytes": { "type": "integer", "description": "Cap on one state file (the same meaning in version 1)." },
                "stateBytes": { "type": "integer", "description": "Cap on the saved state tree." },
                "stateFiles": { "type": "integer", "description": "Cap on the saved state file count." },
                "sessionFileBytes": { "type": "integer", "description": "Cap on one session file in FILES_ROOT. Added in version 2." },
                "sessionFilesBytes": { "type": "integer", "description": "Cap on the sum of one session's files. Added in version 2." },
                "artifactFileBytes": { "type": "integer", "deprecated": true, "description": "Deprecated alias of sessionFileBytes, with the same value. Kept in version 2 for version 1 readers; a later version removes it." },
                "artifactBytes": { "type": "integer", "deprecated": true, "description": "Deprecated alias of sessionFilesBytes, with the same value. Kept in version 2 for version 1 readers; a later version removes it." },
                "depth": { "type": "integer", "description": "Cap on path depth in either folder." }
              }
            }
          }
        }
      }
    },
    "grants": {
      "type": "object",
      "required": ["connectors", "memory"],
      "properties": {
        "connectors": {
          "type": "array",
          "description": "Connectors whose grant is live for this run. A connector whose grant lapsed is omitted.",
          "items": {
            "type": "object",
            "required": ["id", "approval"],
            "properties": {
              "id": { "type": "string" },
              "name": { "type": "string", "description": "The owner's label. Untrusted text; id is the identifier." },
              "approval": { "enum": ["auto", "gated"] }
            }
          }
        },
        "memory": {
          "type": "object",
          "required": ["tier"],
          "properties": { "tier": { "enum": ["none", "owned", "shared"] } }
        },
        "web": {
          "type": "object",
          "required": ["search"],
          "properties": {
            "search": { "type": "boolean" },
            "fetch": { "type": "boolean", "description": "A client MUST read its absence (a host from before web_fetch) as false." }
          }
        },
        "userSummary": { "type": "object", "required": ["read"], "properties": { "read": { "type": "boolean" } } },
        "pay": { "type": "object", "required": ["spend"], "properties": { "spend": { "type": "boolean" } } },
        "schedule": { "type": "object", "required": ["resume"], "properties": { "resume": { "type": "boolean" } } }
      }
    },
    "requestable": {
      "type": "array",
      "description": "A host MUST send it. A client MUST read its absence (a host from before requestable grants) as empty.",
      "items": {
        "type": "string",
        "description": "memory:shared, web:search, web:fetch, userSummary:read, pay:spend, or connectorRequirement:<key> for an optional MCP requirement of the manifest."
      }
    },
    "network": {
      "type": "object",
      "description": "Whether the guest has internet. A host that enforces the manifest's network SHOULD send it. A client MUST read its absence (a host from before the section) as unknown, not as off.",
      "required": ["internet", "source"],
      "properties": {
        "internet": { "type": "boolean", "description": "True when the guest has unrestricted egress." },
        "source": { "enum": ["manifest", "owner"], "description": "manifest: the manifest's network decided; owner: the owner turned internet on at launch." },
        "fetch": { "type": "string", "description": "The name of the host tool that reads a web page for the agent (web_fetch). Absent when the host offers no such tool." }
      }
    }
  },
  "$defs": {
    "capability": { "enum": ["tool_use", "vision", "long_context", "audio_input", "file_input", "video_input", "edit", "instructions", "timestamps"], "description": "tool_use, vision, long_context, audio_input and file_input are capabilities of an llm model. A systemone model can have vision, audio_input, video_input and file_input. edit is the capability of an image model; instructions and timestamps are capabilities of a speech model." },
    "accounting": {
      "type": "object",
      "description": "Bounds a client may use to estimate a request's token count. Absent when unsupported.",
      "required": ["kind", "framingTokens"],
      "properties": {
        "kind": { "const": "utf8-bytes-v1" },
        "framingTokens": { "type": "integer", "minimum": 1 },
        "perImageTokens": { "type": "integer", "minimum": 1 }
      }
    },
    "model": {
      "type": "object",
      "required": ["id", "capabilities"],
      "properties": {
        "id": { "type": "string", "description": "The pinned model. The broker enforces it." },
        "capabilities": { "type": "array", "items": { "$ref": "#/$defs/capability" }, "description": "A client MUST NOT send image, audio or file parts to a model without vision, audio_input or file_input, respectively." },
        "maxTokens": { "type": "integer" },
        "temperature": { "type": "number" },
        "reasoning": { "type": "object", "description": "Reasoning parameters to pass to the broker as they are." },
        "contextWindow": { "type": "integer", "description": "The model's context window in tokens, when the host knows it." },
        "contextAccounting": { "$ref": "#/$defs/accounting" }
      }
    },
    "alias": {
      "type": "object",
      "required": ["type", "available", "capabilities"],
      "properties": {
        "type": { "enum": ["llm", "systemone", "image", "speech"] },
        "available": { "type": "boolean" },
        "id": { "type": "string", "description": "The pinned model. Absent when available is false." },
        "description": { "type": "string", "description": "The manifest's line about the alias. Guidance only." },
        "capabilities": { "type": "array", "items": { "$ref": "#/$defs/capability" } },
        "maxTokens": { "type": "integer" },
        "temperature": { "type": "number" },
        "contextWindow": { "type": "integer" },
        "contextAccounting": { "$ref": "#/$defs/accounting" },
        "languages": { "type": "array", "items": { "type": "string" }, "description": "A speech alias: the languages the pinned model speaks, as BCP 47 tags. Absent when the host does not know them." },
        "voices": {
          "type": "array",
          "maxItems": 256,
          "description": "A speech alias: facts about the voices that the alias's request schema lists. Absent when the client cannot choose a voice. See Speech aliases.",
          "items": {
            "type": "object",
            "required": ["id"],
            "properties": {
              "id": { "type": "string", "description": "A value of the request schema's voice field." },
              "name": { "type": "string", "description": "A name to show a person." },
              "languages": { "type": "array", "items": { "type": "string" }, "description": "The languages the voice speaks, as BCP 47 tags, when the host knows them." }
            }
          }
        },
        "requestSchemas": {
          "type": "object",
          "description": "The request body the broker accepts for this alias, as one JSON Schema for each broker route, keyed by the route's path under PIC_TOKENS_URL (for example chat/completions, images/generations or audio/speech). See Request schemas.",
          "additionalProperties": { "type": "object" }
        }
      }
    }
  }
}
```

Rules for the fields:

- `config.model` is always the `default` alias's entry, so a client that knows
  nothing of aliases keeps working. A manifest with no model block reads as one
  `default` alias.
- An available `llm` alias carries the same limit and sampling fields as
  `config.model`, with the same meaning, and `requestSchemas` with the key
  `chat/completions` when the host knows the pinned model
  ([ModelBroker.md](ModelBroker.md#the-chat-request-schema)). Its `maxTokens`,
  `temperature` and `reasoning` are the values that the host suggests, and the
  schema gives the values that the broker accepts. `contextWindow` and
  `contextAccounting` are not request fields, so the schema does not have them.
- An available `systemone` alias carries the pinned model's input capabilities
  and `requestSchemas.systemone` ([SystemOne](ModelBroker.md#the-systemone-route)).
  It MAY include `contextWindow` when known.
- An optional alias the launch could not pin has `available: false` and no
  `id`.
- An available `image` alias carries `capabilities` (`edit` or none) and
  `requestSchemas` ([Request schemas](#request-schemas)), and none of the limit
  and sampling fields. `config.model` is never an `image` alias, because the
  `default` alias is an `llm`.
- An available `speech` alias carries `capabilities` (`instructions`,
  `timestamps`, both or none), `requestSchemas`, and the facts of
  [Speech aliases](#speech-aliases). It has none of the limit and sampling
  fields.
- A client MUST ignore an alias whose `type` it does not know.
- `contextWindow` is independent of compaction limits. When it is absent, a client
  MUST NOT guess a window.
- `contextAccounting` with `kind: "utf8-bytes-v1"` means: the UTF-8 byte length of
  the rendered request's text structure, plus `framingTokens`, bounds its text and
  framing tokens, and each image costs at most `perImageTokens`. A request with
  images and no `perImageTokens` has no supported estimate. A client MUST count
  every other kind of content some other way or treat it as unsupported.
- `config.files.quotas` bounds both agent folders (agent-process.md, "The agent
  folders"): `fileBytes`, `stateBytes`, and `stateFiles` bound `STATE_ROOT`;
  `sessionFileBytes` and `sessionFilesBytes` bound the session files in
  `FILES_ROOT`; `depth` bounds both. A host MUST serve `artifactFileBytes` and
  `artifactBytes` with the values of `sessionFileBytes` and
  `sessionFilesBytes` while version 2 is current, because a version 1 reader
  requires them. A client SHOULD read the `session…` names and MAY fall back
  to the `artifact…` names when the `session…` names are absent (a version 1
  host). A later version of the section can only add fields or remove a
  deprecated one; it never gives an existing name a new meaning.
- `grants.web.search`, `grants.web.fetch` and `grants.pay.spend` are the grant
  AND the host's ability to serve it, so they are true exactly when the tools are
  registered as granted. `grants.userSummary.read` is the grant alone. A missing
  `web`, `userSummary`, or `pay` section, or a missing `web.fetch`, means not
  granted. `grants.web.fetch` says only that the run holds `web:fetch`: each
  fetch still needs a rule for its host ([`web_fetch`](#web_fetch)).

- `grants.schedule.resume` is true exactly when all three scheduled-resume tools
  are registered as granted. A missing `schedule` section means not granted or
  not supported. When `schedule_resume` is registered as requestable,
  `requestable` holds `schedule:resume` (see
  [Scheduled resumes](#scheduled-resumes)).
- `network.internet` is true when the guest has unrestricted egress, and false
  when the guest reaches only the host's own APIs (the URLs in its environment,
  [agent-process.md](agent-process.md#environment)). `source` is `owner` only when the
  manifest's `network` is `"none"` and the owner turned internet on at launch;
  otherwise it is `manifest` ([file-format.md](file-format.md) §5.1). The mode is
  fixed for the sandbox: it is a launch setting, not a grant, so it never
  appears in `grants` or `requestable` and never changes within a run.
- `network.fetch` names the host tool that reads a page, when the run has one:
  `web_fetch` ([`web_fetch`](#web_fetch)). A host that registers `web_fetch` for
  the run (granted or requestable) MUST send `fetch`, with internet on or off;
  a host that does not register it for the run MUST omit it.
- `run.timeZone` is descriptive and may change between turns. A client SHOULD
  read it before converting a local time to an absolute scheduled-resume time.
  When it is absent, the host's documented fallback applies. Updating it does
  not move an existing absolute resume.

### Speech aliases

The request schema of a `speech` alias says what a request can hold: the longest
`input`, the voice ids, the speed range. Two facts are not about a request
field, so the alias has them as data:

- `languages`: the languages the pinned model speaks, as BCP 47 tags. It is
  absent when the host does not know them.
- `voices`: one entry for each voice that the schema's `voice` field lists, at
  most 256, in the same order. `id` is the value a request sends. `name` is a
  name to show a person, and `languages` are the languages that voice speaks;
  each is present when the host knows it. `voices` is absent exactly when the
  schema has no `voice` field: the client cannot choose a voice then.

A client that will speak a language SHOULD choose a voice whose `languages`
have it, by the matching rule of [file-format.md](file-format.md) §5.1
(`languages`). A manifest requires capabilities and languages by name; the
alias's `capabilities` and its schema MUST agree: the schema has `instructions`
exactly when the alias has that capability, and `timestamp_granularities`
exactly when it has `timestamps`.

### Request schemas

An alias can carry `requestSchemas`: for each model broker route that serves the
alias, a JSON Schema of the request body that the broker accepts for it. The key
is the route's path under `PIC_TOKENS_URL`, without the first `/`
(`images/generations`). The schema states the values that are valid for the
pinned model, so an agent need not learn them from refusals. In this version a
host sends request schemas for `llm` aliases, under the key `chat/completions`
([ModelBroker.md](ModelBroker.md#the-chat-request-schema)), for `image` aliases
([ModelBroker.md](ModelBroker.md#image-routes)), for `speech` aliases, under
the key `audio/speech` ([ModelBroker.md](ModelBroker.md#the-speech-route)), and
for `systemone` aliases under `systemone`
([ModelBroker.md](ModelBroker.md#the-systemone-route)). ModelBroker.md says what their
fields mean and how the broker uses them.

A schema whose root has `additionalProperties: false` names every field that
the broker accepts. A schema whose root has `additionalProperties: true` (the
chat schema) names the fields that the broker checks, and a field that it does
not name is valid against it.

A request schema is in the **request schema profile**, a small part of JSON
Schema:

- The dialect is JSON Schema 2020-12. The root has `$schema` with the value
  `https://json-schema.org/draft/2020-12/schema`, and no other schema in the
  document has `$schema`.
- The root is an object schema: it has `type: "object"` and `properties`.
- The only other keywords are `type`, `properties`, `required`,
  `additionalProperties`, `items`, `enum`, `const`, `default`, `description`,
  `minimum`, `maximum`, `minLength`, `maxLength`, `pattern`, `minItems`,
  `maxItems`, `minProperties`, `maxProperties` and `anyOf`. They have their
  JSON Schema meaning. A host MUST NOT use another keyword (for example `$ref`,
  `$defs`, `oneOf`, `allOf`, `not`, `if`, `format`, `patternProperties`).
- `type` is one type name, not a list. `additionalProperties` is `true`,
  `false`, or a schema of the profile: the schema of each value of an object
  whose keys the client chooses (a map). `enum` and `anyOf` are not empty.
- Each name in `required` is a key of `properties` in the same schema, and
  `required` has each name once.

The profile is small for a reason. The model APIs that agents use accept only a
part of JSON Schema in a tool definition, and this part is safe there. So a
client can use a schema's `properties` as the parameters of a tool, with no
translation, and its model then sees the valid values.

Any JSON Schema 2020-12 validator checks a request against a request schema. The
schemas of a run do not change while its aliases keep their models. A
[switch](ModelBroker.md#model-switches) of an `llm` alias can change its chat
schema, so a client reads the schemas at every turn start, with the other model
facts. A client MUST ignore a key of `requestSchemas` that it does not know.

Conformance vectors: [request-schema-vectors.json](request-schema-vectors.json)
([README.md](README.md#conformance-vectors)). The reference check that a document
is in the profile is `requestSchemaProblems` in `@axe-protocol/core`.

## First-party tools

Host-authored capabilities register under bare names (no prefix), with
descriptions the host writes and adapts to the run's grants. The descriptions are
part of the host, not of this spec: a host can change their wording at any time,
and a client MUST NOT hard-code a tool list or a description. A client registers
with its model what `tools/list` returns.

Every first-party tool is **OPTIONAL** for a host: a host offers the capabilities
it chooses. A host that offers one of the capabilities below MUST serve it under
the name and input schema given here, with the results described here, so that a
client written against this spec works on every host.

| Tool | Capability | Registered when |
| --- | --- | --- |
| [`memory_search`](#memory_search) | memory | The run's memory tier is above `none`. |
| [`memory_capture`](#memory_capture) | memory | The run's memory tier is above `none`. |
| [`memory_list`](#memory_list) | memory | The run's memory tier is above `none`. It never asks. |
| [`web_search`](#web_search) | `web: ["search"]` | Granted or requestable, and the host has a search provider. |
| [`web_fetch`](#web_fetch) | `web: ["fetch"]` | Granted or requestable, and the host can fetch pages, with internet on or off. |
| [`find_service`](#find_service) | `pay: ["spend"]` | Granted or requestable, and the host can pay. |
| [`pay`](#pay) | `pay: ["spend"]` | Granted or requestable, and the host can pay. |
| [`request_connector`](#request_connector) | an optional `mcp` requirement | The run has a requestable connector requirement. |
| [`compact_context`](#compact_context) | none | The host has compaction configured. |
| [`schedule_resume`](#schedule_resume) | `schedule: ["resume"]` | Granted or requestable, and the host supports scheduled resumes for this chat. |
| [`list_scheduled_resumes`](#list_scheduled_resumes) | `schedule: ["resume"]` | Registered when `schedule_resume` is. It never asks. |
| [`cancel_scheduled_resume`](#cancel_scheduled_resume) | `schedule: ["resume"]` | Registered when `schedule_resume` is. It never asks. |

Tool results follow MCP: `content` holds text for the model, and
`structuredContent` (where a schema is given below) holds the same facts for
programs. A refusal is an in-band result with `isError: true` and host-written
text (see [Faults vs outcomes](#faults-vs-outcomes)). Every string that comes from
outside the host (search results, vendor text, a seller's response) is untrusted
data; the host MUST frame it in its text as data, not instructions.

### `memory_search`

Searches the run's long-term memory. Memory has two tiers: `owned` reads and
writes this agent's own memories; `shared` is `owned` plus READ access to every
agent's memories for the same user. No tier writes another agent's memory, so the
`sourceAgentId` on a result is trustworthy. The tier is fixed at launch and never
crosses users.

```json
{
  "type": "object",
  "required": ["query"],
  "properties": {
    "query": { "type": "string", "description": "What to look for." },
    "synthesize": { "type": "boolean", "description": "True for one synthesized answer instead of raw matches." },
    "across_agents": { "type": "boolean", "description": "Present only when the shared tier is requestable. True also searches every other agent's memories of this user, and is the request for the shared tier." }
  }
}
```

`structuredContent` is `{ "memories": [{ "id", "content", "occurredAt",
"sourceAgentId"? }] }` (strings; `occurredAt` is an ISO 8601 time; `sourceAgentId`
is absent for a memory the user wrote), or, with `synthesize: true`,
`{ "answer": string, "citations": [memory id, …] }`.

### `memory_capture`

Stores one durable memory, attributed to the calling agent. Which agents read it
back is decided only by each reader's tier.

```json
{
  "type": "object",
  "required": ["memory"],
  "properties": { "memory": { "type": "string", "description": "One self-contained fact." } }
}
```

An empty or whitespace-only `memory` is an in-band error. Success has text only.

### `memory_list`

Lists the run's long-term memories by capture time, one page per call. It reads
at the run's tier, the same as [`memory_search`](#memory_search): `owned` lists
this agent's memories, `shared` lists every memory of the user. It never asks for
a higher tier.

```json
{
  "type": "object",
  "properties": {
    "order": {
      "type": "string",
      "enum": ["newest_first", "oldest_first"],
      "description": "newest_first (the default) is reverse chronological; oldest_first is chronological."
    },
    "cursor": {
      "type": "string",
      "description": "The nextCursor of the previous page. Omit it for the first page."
    },
    "limit": {
      "type": "integer",
      "minimum": 1,
      "maximum": 50,
      "description": "The most memories to return on this page. The default is 10."
    },
    "since": {
      "type": "string",
      "format": "date-time",
      "description": "Only memories captured at or after this ISO 8601 time."
    },
    "until": {
      "type": "string",
      "format": "date-time",
      "description": "Only memories captured before this ISO 8601 time."
    }
  }
}
```

`structuredContent` is `{ "memories": [{ "id", "content", "occurredAt",
"sourceAgentId"? }], "nextCursor"? }`. Each memory has the shape that
`memory_search` returns.

The text content gives the same facts, in page order: for each memory its
`occurredAt`, `id`, `sourceAgentId` (absent for a memory the user wrote) and
`content`; then the `nextCursor` and the rule to send it with the same
`order`, `since` and `until`, or a statement that no more memories follow. The
host MUST quote each `content` as data, so that a memory cannot forge another
entry or an instruction in the text. The line layout is the host's; for
example, one line per memory:

```text
- 2026-11-01T10:01:00.000Z id="<id>" sourceAgentId="<agent id>" "<content>"
```

- A page holds at most `limit` memories (10 when `limit` is absent). A host
  MUST NOT return more, and returns fewer only on the last page. A `limit`
  below 1 or above 50 is an in-band error.
- `since` is inclusive and `until` is exclusive. Either one can be absent. A
  value that is not an ISO 8601 time with a time zone, or a `since` that is not
  before `until`, is an in-band error.
- `nextCursor` is present exactly when more memories follow. A client gets the
  next page with that `cursor` and the same `order`, `since` and `until`. It
  MAY change `limit` from page to page. The host applies `since` and `until`
  again on each call. A page with no `nextCursor` is the last page. An empty
  `memories` with no `nextCursor` means that no memory after the cursor
  matches the request: the run's tier, `since` and `until`.
- Memories with the same `occurredAt` come in a stable order. The host breaks
  the tie by `id`, so a list never shows a memory twice or skips one that
  existed before the first page.
- A cursor is opaque. It holds a position, not a grant: the host applies the
  run's tier again on each call. A cursor stays valid across turns of the same
  run. A host MAY refuse a cursor from a different run.
- A cursor that the host cannot read, or one used with an `order` other than
  the one that made it, is an in-band error. The client starts again without a
  cursor.
- A memory captured or deleted while a client pages through the list does not
  move the other pages. With `oldest_first`, a new memory appears on a later
  page. With `newest_first`, it appears only when the client starts again.

### `web_search`

Searches the web and returns ranked links.

```json
{
  "type": "object",
  "required": ["query"],
  "properties": {
    "query": { "type": "string" },
    "max_results": { "type": "integer" },
    "include_domains": { "type": "array", "items": { "type": "string" } },
    "exclude_domains": { "type": "array", "items": { "type": "string" } },
    "published_after": { "type": "string", "pattern": "^\\d{4}-\\d{2}-\\d{2}$" },
    "published_before": { "type": "string", "pattern": "^\\d{4}-\\d{2}-\\d{2}$" }
  }
}
```

- `include_domains` and `exclude_domains` are **guaranteed** filters: the host
  MUST enforce them. The date filters are best-effort.
- Results are links, titles, dates, and excerpts, **never page content**. To read
  one in full, the client calls [`web_fetch`](#web_fetch) when `tools/list` has
  it, or uses its own fetch when the guest has internet. A host's description of
  `web_search` MAY point at `web_fetch` only when it registers `web_fetch`.
- The result is text only (a numbered list of title, URL, date, and excerpts),
  with no `structuredContent`.

### `web_fetch`

Reads one web page, or one image, PDF or audio file, for the agent. The **host**
makes the request, so an agent whose guest has no internet can still read the
web, under the owner's approval.

```json
{
  "type": "object",
  "required": ["url"],
  "properties": {
    "url": { "type": "string", "description": "An absolute http or https URL." },
    "raw": { "type": "boolean", "description": "True returns a text body as served, instead of Markdown. No effect on an image, PDF or audio file." }
  }
}
```

- **Result for text.** For a text body (HTML, plain text, Markdown, JSON, XML
  and the like): one text block, the page converted to Markdown, or with
  `raw: true` the body as the server sent it, framed as untrusted data
  ([First-party tools](#first-party-tools)). A host MAY cut a long text result
  and MUST say in the text that it did. An HTTP error status from the site is an
  outcome (`isError: true`) that names the status.
- **The kind of body.** A host MUST decide whether a body is an image, a PDF or
  audio from its bytes (the file's magic number), and use the response's
  `Content-Type` only as a hint. A body whose bytes are one allowed type and
  whose `Content-Type` names another allowed type is an outcome
  (`isError: true`) that names both. Any other binary type (an archive, video,
  `application/octet-stream`, and so on) is an outcome (`isError: true`) that
  names the type. The allowed types:

  | Kind | Types | Block |
  | --- | --- | --- |
  | Image | `image/png`, `image/jpeg`, `image/gif`, `image/webp` | `{ "type": "image", "data": <base64>, "mimeType": <type> }` |
  | Audio | `audio/mpeg`, `audio/wav`, `audio/ogg`, `audio/mp4` (M4A), `audio/webm`, `audio/flac` | `{ "type": "audio", "data": <base64>, "mimeType": <type> }` |
  | PDF | `application/pdf` | `{ "type": "resource", "resource": { "uri": <final URL>, "mimeType": "application/pdf", "blob": <base64> } }` |

- **Result for a binary body.** Two content blocks, in this order:
  1. A short text block, framed as untrusted data, that names the final URL
     (after redirects), the type, and the size in bytes.
  2. One block for the body, from the table above: an MCP image block, an MCP
     audio block, or an embedded resource with a `blob`.

  `raw` has no effect on a binary body.
- **Size of a binary body.** A host MUST NOT return a binary body larger than
  30 MiB (30 × 1024 × 1024 bytes). A larger body is an outcome
  (`isError: true`) that names its size and the limit; a host SHOULD stop
  reading at the limit. A host MAY make an image smaller (fewer pixels or
  another encoding) before it returns it, and MUST then say so in the text
  block, with the original size. Text results keep their own cut rule above.
- **Capability.** `web:fetch` (manifest `runtime.web: ["fetch"]`). It is
  requestable: a host that offers the tool lists `web:fetch` in `rt://info`
  `requestable` for every run a human watches, whatever the manifest requests,
  and registers the tool as requestable until the capability is granted
  ([Requestable grants](#requestable-grants)). Once it is granted,
  `rt://info` `grants.web.fetch` is true and `requestable` no longer lists
  `web:fetch`.
- **Every eligible run.** A host that offers `web_fetch` registers it in every
  run that holds `web:fetch` or may request it, with internet on or off
  ([`rt://info`](#the-rtinfo-resource) `network.fetch`). A run that may do
  neither (for example a run no human watches, without the grant) does not
  have the tool ([Identity-scoped registration](#identity-scoped-registration)).
- **Approval per host name.** The grant alone does not let a fetch run. A fetch
  whose URL host has no rule in this conversation returns `input_required`
  ([Approvals](#approvals-mrtr)) and parks for the owner, who may:
  - **allow this host**: a rule for the URL's exact host name
    (`docs.example.com` does not cover `api.example.com`);
  - **allow every domain**: a rule that covers every host;
  - **deny**.

  Both rules last for the conversation ([Always-allow](#always-allow)). When the
  run does not hold `web:fetch`, the first fetch asks ONE approval that grants
  `web:fetch` for this run AND decides the fetch, as the first payment does
  ([Requestable grants](#requestable-grants), "Web fetch"). A fetch to a host
  that a rule covers runs with no approval. A launch pre-grant of `web:fetch`
  grants the capability only: the first fetch to each host still asks.
- **Redirects.** The host follows a redirect only to a host that a rule covers. A
  redirect to a host with no rule stops the fetch with an outcome
  (`isError: true`) that names the host and the target URL; the agent may call
  `web_fetch` with that URL, which asks.
- **Address check.** A host MUST refuse to connect to a refused address (the
  table below). It MUST check the address it actually connects to, not only the
  DNS answer: it resolves the name, checks every address, and pins the checked
  address for the connection, so a second DNS answer (DNS rebinding) cannot
  reach a refused address. It MUST check again at every redirect hop. A URL
  with a literal IP address is checked the same way.

  | Refused | IPv4 | IPv6 |
  | --- | --- | --- |
  | Unspecified | `0.0.0.0/8` | `::/128` |
  | Loopback | `127.0.0.0/8` | `::1/128` |
  | Private | `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16` | `fc00::/7` (unique local) |
  | Link-local | `169.254.0.0/16` | `fe80::/10` |
  | Shared (CGNAT) | `100.64.0.0/10` | |
  | Multicast | `224.0.0.0/4` | `ff00::/8` |
  | Cloud metadata | `169.254.169.254`, `100.100.100.200` | `fd00:ec2::254` |
  | Embedded IPv4 | | IPv4-mapped (`::ffff:0:0/96`), NAT64 (`64:ff9b::/96`, `64:ff9b:1::/48`) and 6to4 (`2002::/16`) addresses whose embedded IPv4 address is refused |

  An owner's host rule never allows a refused address: the rule names a host,
  and the address check applies to every host. There is no exception for
  private hosts.
- **Limits.** A host SHOULD:
  - fetch only `http` and `https` URLs;
  - follow at most 5 redirects;
  - stop when the first byte of the final response has not arrived 10 seconds
    after the fetch began;
  - stop when the whole fetch, body included, has not finished after 60
    seconds, enough for a 30 MiB body.

  A refused URL is an outcome (`isError: true`), never a fault.
- **No identity.** The request carries no credential of the run, the owner or the
  agent. A host SHOULD log the run, the host name, the status and the size, and
  never the URL's query or the content.

### `find_service`

Searches the catalog of paid services that `pay` can buy. A host MAY also search
a live public index of x402 sellers (the Coinbase CDP Bazaar) for a `query`. It
only reads, so it never asks the owner, even when `pay` is requestable.

```json
{
  "type": "object",
  "properties": {
    "query": { "type": "string", "maxLength": 200, "description": "Keywords. Every word must match a catalog row; a live index row can be a close match." },
    "category": { "type": "string", "maxLength": 80, "description": "Restrict the search to one catalog category." }
  }
}
```

With neither field, `structuredContent` is `{ "total": integer, "categories":
[{ "category": string, "count": integer }] }`. Otherwise it is `{ "total":
integer, "liveIndexFailed"?: boolean, "services": [row] }`. `total` counts every
match; `services` can hold fewer. A search with `category` reads the catalog
only. A host that searches the live index sets `liveIndexFailed` to `true` when
that search failed, and says so in the text; the catalog rows are still valid.

Every row MAY carry `source`: `"verified"` when the host has reviewed the
seller, `"unverified"` otherwise. A client treats a row without `source` as
`"unverified"`. A row is one of two kinds, told apart by `id`:

- **Catalog row** (has `id`): `{ "id", "name", "description", "provider"?,
  "category", "pricingHint", "method", "url", "pathParams"?, "queryParams"?,
  "inputHint"?, "source"? }`. `id` is the value `pay` takes as `service`,
  `method` is `GET` or `POST`, and `pathParams` and `queryParams` name the
  `input` keys a call must supply.
- **Live index row** (no `id`): `{ "source"?, "name", "description", "method",
  "url", "priceUsd", "network", "uniquePayers", "totalCalls", "lastCalledAt" }`.
  It has no `id`, `category` or `pricingHint`. `method` is `GET` or `POST`.
  `priceUsd` is a number: the price in USD of the cheapest offer the host can
  settle. `network` is a CAIP-2 chain id string. `uniquePayers` and `totalCalls`
  are integers. `lastCalledAt` is an ISO 8601 string or `null`. `priceUsd`,
  `uniquePayers`, `totalCalls` and `lastCalledAt` are the index's own figures,
  not the host's promise. The agent buys from it with `pay` and `url`, not
  `service`, so the owner decides on every payment (see `pay`).

The seller's `name`, `description` and `url` in a live index row are untrusted
data, framed by the host as the rule at the top of this section says.

### `pay`

Performs an HTTP request that may cost money, paying the seller's demand.

```json
{
  "type": "object",
  "properties": {
    "service": { "type": "string", "description": "A catalog service id from find_service." },
    "input": { "type": "object", "description": "Values for the service's request template." },
    "url": { "type": "string", "description": "A raw https URL, instead of a catalog service." },
    "method": { "enum": ["GET", "POST"] },
    "body": { "type": "string", "description": "A JSON-encoded body for a raw-URL POST." },
    "reason": { "type": "string", "maxLength": 200, "description": "One line shown to the owner on the approval." }
  }
}
```

- Exactly one of `service` and `url` MUST be given; otherwise the call is an
  in-band error.
- **The schema carries no payee and no amount.** The seller's payment challenge is
  the only source of both, so an agent cannot aim money. A host MUST NOT take a
  payee or an amount from the agent.
- The pay grant alone is never authority to spend. A host MUST hold a payment for
  the owner's decision (MRTR, see [Approvals](#approvals-mrtr)) under its own
  spend policy, and the approval MUST show the challenge's payee and amount, never
  only the agent's stated reason. Agency's policy is in
  [agency.md](agency.md#payments).
- `structuredContent` is `{ "paid": false, "status": integer }` when no payment
  was required, or `{ "paid": true, "status": integer, "receipt": { "amountUsd":
  number, "payTo": string, "network": string, "transaction"?: string } }`. The
  receipt is host-derived. `status` is the seller's HTTP status, and the seller's
  body follows in the text as untrusted content.

### `request_connector`

Asks the owner to attach a connector for one of the manifest's optional HTTP MCP
requirements that the launch did not attach.

```json
{
  "type": "object",
  "required": ["key"],
  "properties": { "key": { "enum": ["<each requestable requirement key>"], "description": "Which declared MCP server to connect." } }
}
```

- The enum holds exactly the run's requestable requirement keys (the `<key>` of
  each `connectorRequirement:<key>` in `rt://info` `requestable`). The tool is the
  same whether or not the owner already has a matching connector, so the listing
  reveals nothing about the owner's account, and it never names a server the
  manifest did not declare.
- A call is a grant request ([Requestable grants](#requestable-grants)). The owner
  resolves it by choosing one of their own connectors that serves the
  requirement's URL. Nothing is attached before the owner decides.
- **Durations.** As for every grant request
  ([Requestable grants](#requestable-grants), "Durations"), except that a host
  MUST NOT offer "once": an attached connector serves many calls, so its
  narrowest choice is this run.
- **Result.** The retry that redeems an approved request succeeds with a text
  result and no `structuredContent`. The text tells the model that the owner
  connected the server and that its tools are listed from the next `tools/list`.
  The key leaves `rt://info` `requestable` when the request is redeemed, not when
  it is approved, so the redeeming retry still finds the tool. From the next
  listing the connector's own tools are listed (with the third-party name
  prefix, [Third-party aggregation](#third-party-aggregation)), and the tool no
  longer offers that key; with no key left, the tool is not listed.
- **Denial.** A retry after the owner denied the request returns the host's fixed
  denial text as a tool error (`isError: true`), as for every grant request
  ([Authorization vs denial](#authorization-vs-denial)).
- **Expiry.** A choice wider than this run lasts only while it is live
  ([Requestable grants](#requestable-grants), "Connectors"). When it ends
  during a run, the connector's tools leave the listing on the next request,
  and a host SHOULD NOT offer the requirement as requestable again in that run:
  the owner can attach it again when the run is resumed.

### `compact_context`

Summarizes a transcript, or a projected Portal event prefix, into a continuation
checkpoint for the caller's own context. It is a maintenance tool for a harness,
not a model verb, and it needs no owner grant: compacting one's own context uses no
new authority. So there is no compaction grant, no launch consent, and no
`grants.compaction` in `rt://info`. The tool carries
`_meta: { "pic/invocation": "harness" }`; the marker grants nothing. A client
that serves a model SHOULD NOT offer this tool to the model. A harness MAY compact
its context its own way instead.

The host registers it, for every run, exactly when `rt://info`
`config.compaction` is present. Its description states the host's capacity in
plain words (the same numbers as `config.compaction`) and never names a provider,
a model, or a credential. The tool's advertised `inputSchema` and `outputSchema`
are authoritative for the nested shapes; the top level is:

```json
{
  "type": "object",
  "required": ["version", "operationId", "source"],
  "additionalProperties": false,
  "properties": {
    "version": { "const": 1 },
    "operationId": { "type": "string", "minLength": 1, "maxLength": 128 },
    "source": {
      "oneOf": [
        {
          "type": "object", "additionalProperties": false, "required": ["kind", "entries"],
          "properties": {
            "kind": { "const": "transcript" },
            "entries": { "type": "array", "minItems": 1, "maxItems": 10000, "items": { "$ref": "#/$defs/entry" } }
          }
        },
        {
          "type": "object", "additionalProperties": false, "required": ["kind", "events"],
          "properties": {
            "kind": { "const": "portal" },
            "events": { "type": "array", "minItems": 1, "maxItems": 10000, "description": "Projected Portal event records with their sequence numbers; see the advertised inputSchema." }
          }
        }
      ]
    },
    "previousCheckpoint": {
      "type": "object",
      "description": "The previous summary and its coverage: coveredThroughEntryId for a transcript source, coveredThroughSequence for a portal source.",
      "required": ["summary"]
    },
    "maxSummaryBytes": { "type": "integer", "minimum": 1024, "maximum": 65536 }
  },
  "$defs": {
    "entry": {
      "type": "object", "additionalProperties": false, "required": ["entryId", "role", "content"],
      "properties": {
        "entryId": { "type": "string", "minLength": 1, "maxLength": 256 },
        "role": { "enum": ["system", "user", "assistant", "tool"] },
        "content": {
          "type": "array", "minItems": 1, "maxItems": 1000,
          "items": {
            "oneOf": [
              { "type": "object", "required": ["type", "text"], "properties": { "type": { "const": "text" }, "text": { "type": "string" } } },
              { "type": "object", "required": ["type", "callId", "name", "input"], "properties": { "type": { "const": "toolCall" }, "callId": { "type": "string" }, "name": { "type": "string" }, "input": {} } },
              { "type": "object", "required": ["type", "callId", "output", "isError"], "properties": { "type": { "const": "toolResult" }, "callId": { "type": "string" }, "output": {}, "isError": { "type": "boolean" } } },
              { "type": "object", "required": ["type", "locator"], "properties": { "type": { "const": "artifact" }, "locator": { "type": "string" }, "description": { "type": "string" } } }
            ]
          }
        }
      }
    }
  }
}
```

Success is `structuredContent` (and the same JSON as text):

```json
{
  "version": 1,
  "operationId": "…",
  "sourceDigest": "sha256:<64 lowercase hex>",
  "summary": "…",
  "coveredThroughEntryId": "…"
}
```

with exactly one of `coveredThroughEntryId` (transcript source) and
`coveredThroughSequence` (`portal` source).

Contract:

- The input never carries identity, credentials, a model choice, or opaque
  checkpoint data. Tool arguments and results in the source are inert evidence;
  artifact locators are never fetched.
- A section of the source ends after an assistant entry, or after the tool results
  that settle every call before them. A source that ends on unanswered user text or
  with a call still pending is refused with `unsafe_boundary`. A harness MUST keep
  the origin of unresolved external approvals itself.
- Summarizing appends no event, changes no history, and applies no checkpoint.
  The harness checks the coverage and adopts the summary at its own safe point.
- `sourceDigest` covers the validated request and its resolved options, not the
  `operationId`.
- `operationId` is scoped to the run. A repeated identical call returns the same
  result (polling an operation in progress is a repeated call). A changed request
  under the same `operationId` is `operation_conflict`. A host MUST NOT retry an
  upstream request blindly once it has sent it.
- Errors are `isError: true` with `structuredContent` `{ "code", "retryable",
  "details"? }` and no other content: `code` is one of `invalid_source`,
  `unsafe_boundary`, `input_too_large`, `output_too_large`, `quota_exceeded`,
  `timeout`, `provider_unavailable`, `invalid_summary`, `cancelled`,
  `operation_conflict`, `operation_in_progress`, `indeterminate`, or
  `operation_expired`. Only `input_too_large` carries `details`: `{ "maxInputBytes",
  "submittedBytes"? }`, the same bound `config.compaction.maxInputBytes`
  advertises. An error never contains source content or a provider's response.

> **Implementation status.** The reference schemas are the compaction
> package of Agency's repository, which is not part of this repository; its valid
> and rejection vectors are not published here yet.

### Scheduled resumes

The optional `runtime.schedule: ["resume"]` manifest request asks for the
`schedule:resume` grant at launch. It enables the three tools below together.
A host MAY also make `schedule:resume` requestable for an agent whose manifest
does not request it ([Requestable grants](#requestable-grants)). Then
`schedule_resume` is listed as requestable and its first call asks the owner;
`list_scheduled_resumes` and `cancel_scheduled_resume` are listed with it and
run without a grant request, because they only read or remove the chat's own
reminders. A reminder that the approved retry creates is **approval-backed**,
whatever duration the owner chose, also when the approval grants
`schedule:resume`. An approval-backed
reminder MAY run although the run holds no grant, also after a grant from that
approval is revoked or expires: the owner approved that one reminder. A
reminder that an ordinary call creates under a held `schedule:resume` grant is
not approval-backed; the host MUST refuse it at fire time when that grant is
revoked or expired. The host MUST let the owner cancel any pending reminder. Identity
comes from the runtime token, never tool arguments. All reads and writes MUST
stay within that token's user and chat; possession of a reminder id grants
nothing. The ids are opaque strings. A host MAY constrain them to its own id
format in the advertised schemas.

A resume is an absolute instant. A client resolves a local phrase such as
"tomorrow at 09:00" using `rt://info.run.timeZone`, then sends `at` with an
explicit offset. An existing resume MUST NOT move when the user's zone changes.
The host MUST state its minimum delay, maximum horizon and pending count limit
in the tool description. Those are host policy, not universal profile limits.
Policy refusals MUST be in-band results with `isError: true` and host-written
text. A malformed argument remains a protocol fault.

#### `schedule_resume`

Stores one future turn in the caller's current chat. The prompt MUST be non-empty,
at most 4,000 characters, and contain no NUL. The caller MUST supply exactly one
of `at` (RFC 3339 with an explicit offset, including `Z`) and integer
`in_minutes`. `in_minutes` is relative to the host's receipt time. A missing or
double time choice, a past time, or a time outside host policy returns `isError`.

When the call asks the owner first (`schedule_resume` is requestable), the host
stores the arguments of the first call and the approved retry runs those
arguments. The host checks the time when the retry runs, not when the first call
arrived: `in_minutes` counts from the retry's receipt, and an `at` that is past
or outside host policy by then returns `isError`, with no resume stored.

Input schema (the exclusive time choice is checked as an outcome):

```json
{
  "type": "object",
  "required": ["prompt"],
  "properties": {
    "prompt": { "type": "string", "minLength": 1, "maxLength": 4000 },
    "at": { "type": "string", "description": "RFC 3339 with an offset; exactly one of at and in_minutes." },
    "in_minutes": { "type": "integer", "description": "Minutes after the host receives the call (for an approved retry, the retry); exactly one of at and in_minutes." }
  },
  "additionalProperties": false
}
```

On success, `structuredContent` has this shape:

```json
{
  "type": "object",
  "required": ["id", "at"],
  "properties": {
    "id": { "type": "string" },
    "at": { "type": "string", "format": "date-time" }
  }
}
```

`at` is the resolved absolute time. The text content MUST state that time in the
user's zone, with the zone identified. A success means the reminder is stored;
a busy chat or host outage can delay the actual turn. The call does not create
another chat. Its eventual Portal prompt uses sender
`{ kind: "trigger", handle: "resume" }`.

#### `list_scheduled_resumes`

Lists pending self-scheduled resumes in the caller's chat. It MUST NOT include
manifest cron schedules, another chat's reminders, or consumed or cancelled
reminders. It takes an empty object:

```json
{ "type": "object", "properties": {}, "additionalProperties": false }
```

The result's `structuredContent` is an object, not a bare array:

```json
{
  "type": "object",
  "required": ["resumes"],
  "properties": {
    "resumes": {
      "type": "array",
      "items": {
        "type": "object",
        "required": ["id", "at", "prompt"],
        "properties": {
          "id": { "type": "string" },
          "at": { "type": "string", "format": "date-time" },
          "prompt": { "type": "string" }
        }
      }
    }
  }
}
```

An empty list is `{ "resumes": [] }`. Text content conveys the same records for
the model.

#### `cancel_scheduled_resume`

Cancels one pending self-scheduled resume in the caller's chat:

```json
{
  "type": "object",
  "required": ["id"],
  "properties": { "id": { "type": "string" } },
  "additionalProperties": false
}
```

`structuredContent` is `{ "cancelled": boolean }`. `true` means cancellation
prevented the reminder from starting a turn. A repeat cancellation, an id that
is not pending in this chat, or an already consumed reminder returns `false`.
A host MUST serialize cancellation against consumption. Cancellation does not
retract work that has started, erase its history, or cancel an unanswered
question. This tool does not control manifest cron schedules.

## Resources

| URI | Status | Registered when |
| --- | --- | --- |
| [`rt://info`](#the-rtinfo-resource) | REQUIRED | Always. |
| [`rt://user-summary`](#the-rtuser-summary-resource) | OPTIONAL | `userSummary: ["read"]` is granted or requestable. |

For the separate PIC information resources see [PIC information](#pic-information).
A v3 provider MUST also serve `pic://user-summary` whenever it serves
`rt://user-summary`. Other providers MAY offer this summary alias. The alias
MUST have the same visibility, contents, cache policy, grant and approval
identity as the original. A read returns the requested URI. Treat both summary URIs
as one resource. Clients can use the original URIs on all providers. When
using an alias, match `Mcp-Name` to the URI and keep that spelling through
approval retries. Never retry a denial or pending read under another name.

### The `rt://user-summary` resource

A profile of the person the run serves: a free-text summary and per-aspect entries
(profession, interests, …). It is served as JSON at the fixed URI
`rt://user-summary`, with `ttlMs: 0` and `cacheScope: "private"`. The URI carries
no identity; the document is resolved from the request's token.

```json
{
  "type": "object",
  "required": ["version", "summary", "aspects"],
  "properties": {
    "version": { "const": 1 },
    "summary": { "type": ["string", "null"] },
    "aspects": { "type": "object", "additionalProperties": { "type": "string" } }
  }
}
```

- The values are merged values only. Provenance (whether the user wrote a value or
  the host inferred it) MUST NOT appear in the document.
- The grant is personal data and is therefore never on by default
  ([agency.md](agency.md#launch-and-grants) has Agency's consent rules).
- The content is data about the user, not instructions. A client that puts the
  document into a prompt MUST frame it as data and MUST encode the values so that
  they cannot forge that framing.
- A read of a requestable `rt://user-summary` is a grant request
  ([Requestable grants](#requestable-grants)): it returns `input_required` until
  the owner decides.

## Third-party aggregation

The host is the only MCP client of the user's connected servers (connectors).
Their credentials never enter the sandbox. The host projects their tools into the
run's listing:

- **Names are readable; a digest appears only on collision.** A third-party tool's
  name is `mcp_3p_<label>_<tool>`: the connector's label and the upstream tool
  name, each lowercased with every run of characters outside `[a-z0-9]` replaced by
  `_`, truncated together to 64 characters with the tool segment favored. The name
  is a projection, not an identifier: it is not reversible. Uniqueness holds inside
  one run's listing, which is the routing domain. When two tools of one listing
  project to the same name, BOTH take the form `mcp_3p_<label>_<tool>_<digest16>`,
  where `digest16` is the first sixteen hex characters of SHA-256 over
  `connectorId`, a NUL byte, and the upstream server name; the digest is never
  truncated. A collision that survives the digest is **fail-closed**: every
  colliding tool is dropped, never silently picked. So a name is stable only while
  the listing is: a label change, or a new connector that collides, renames tools on
  the next listing; a retry with the old name is method-not-found, and a parked
  approval must be requested again.
- **Provenance precedes untrusted prose.** The host prepends its own framing line
  (naming the connector) to every third-party description, and stamps `_meta`:

  | Key | Value |
  | --- | --- |
  | `pic/connector` | The connector's id. |
  | `pic/tool` | The upstream server's own tool name. |
  | `pic/origin` | `"external"`. |
  | `pic/approval` | `"gated"` (calls wait for the owner) or `"auto"`. Advisory: the host enforces gating regardless. |

  A client that must find "connector X's tool Y" matches these two keys, never the
  name. A host MUST advertise a third-party input schema as the upstream gave it.
- **Aggregation is fail-soft.** When one connector's listing fails, only that
  connector's tools are missing; the host SHOULD record the listing as degraded.

## Approvals (MRTR)

A call that needs the owner's decision uses MCP's multi-round-trip requests:

1. The gated `tools/call` (or `resources/read`) returns `resultType:
   "input_required"` with a `requestState` that carries the approval id. Nothing
   has run. The owner decides out of band on the host's control plane. The
   result can direct the owner there (see "URL elicitation" below).
2. The client parks (ends its turn, or waits) and retries the ORIGINAL
   request, with the same name and the same arguments, echoing
   `requestState` unchanged with a fresh JSON-RPC id. The client retries
   slowly until the owner decides and at once when told to check again.
   It MUST NOT rely on being told because a host only SHOULD tell it
   (see "Waiting and Portal" below). A client that gives up after a time
   of its own ends the call as expired. A client MUST keep at most one
   retry of a `requestState` in flight. A poll and a "check again" that come together
   are one retry, and a "check again" that comes during a retry waits for it to
   end. Two retries at once can race the redemption (step 4), and the loser's
   in-band error must not end a call that the winner completed.
3. While the owner has not decided, a retry returns `input_required` with
   the same `requestState`. If a provider rotates this opaque value, echo the
   latest value exactly on the next retry. Keep the original approval id for
   the Portal block. Retries in this phase are safe.
4. The retry after approval REDEEMS it: the host runs the **approved request as it
   stored it**, never the retry's own arguments, **at most once**, and returns the
   result. A consumed, expired, denied, or foreign state is an in-band error that
   is indistinguishable from a nonexistent one.

The approval binds to the call's immutable origin (connector, upstream tool name,
tool definition hash, canonical argument hash), so a changed upstream definition
invalidates it. `requestState` is correlation only: redemption resolves the
approval within the caller's run from that binding, so an echoed state grants
nothing, and a retry with swapped arguments still runs only the approved request.
Authority is checked again at execution: a lapsed or revoked grant blocks
redemption.

- **The card.** The `input_required` result of an approval MAY carry
  `_meta["pic/card"]`: the approval's card, in the shape that
  Portal.md, "Blocks", defines (`{ title, text?, ... }`). It is what the
  host shows the owner about the decision, so a client can show the wait
  at once. The result goes to the sandbox, so the card holds only what the
  sandbox may read: the call and what the host shows for it, never other
  data of the owner. A retry that returns the same `input_required` MAY
  carry it again. The card grants nothing and binds nothing: the approval
  is still the host's record, and a client never sends the card back.

A gated call waiting for approval can return this result.

```json
{
  "jsonrpc": "2.0",
  "id": 7,
  "result": {
    "resultType": "input_required",
    "requestState": "ap_01JFZ8Q2M3",
    "_meta": {
      "pic/card": { "title": "Run list_issues on Linear", "text": "team: 5d" }
    }
  }
}
```

A client that serves Portal shows it as this block (see "Waiting and Portal" below):

```json
{
  "type": "blocked",
  "blockId": "ap_01JFZ8Q2M3",
  "kind": "approval",
  "toolCallId": "call_1",
  "toolName": "mcp_3p_linear_list_issues",
  "payload": {
    "approvalId": "ap_01JFZ8Q2M3",
    "card": { "title": "Run list_issues on Linear", "text": "team: 5d" }
  }
}
```

[`approval-result-vectors.json`](approval-result-vectors.json) pins this
reading: each case is a `tools/call` result and the block payload that a
client makes from it (`block`), or `null` when the result is not a wait that
a block can show.

### URL elicitation

When a host has an approval page for the owner and the current request
includes `{"elicitation":{"url":{}}}` in
`_meta["io.modelcontextprotocol/clientCapabilities"]`,
the host SHOULD include an [MCP URL elicitation](https://modelcontextprotocol.io/specification/2026-07-28/client/elicitation)
in the first `input_required` result for that approval. This applies to
both `tools/call` and `resources/read`. The host MUST preserve the approval
id in `requestState` and any card it would otherwise send.
The following example shows the additional member of the result.

```json
{
  "inputRequests": {
    "approval": {
      "method": "elicitation/create",
      "params": {
        "mode": "url",
        "message": "Review the request to list issues.",
        "url": "https://pic.example/pic/approvals/ap_01JFZ8Q2M3"
      }
    }
  }
}
```

Without URL support or an owner page, the host MUST omit the URL request.
An empty `elicitation` object declares only form support. A host MUST NOT use form
elicitation for an approval. Clients MUST handle a wait with only
`requestState`, including when talking to an earlier host.

The host MUST authenticate the owner and check ownership before showing
the stored request or accepting a decision. The URL MUST NOT contain
credentials or tool arguments. Opening it MUST NOT authorize the call.
The client MUST display the destination host and obtain consent before
opening the URL. It MUST NOT derive the URL from the opaque `requestState`.

On retry, follow [MCP multi-round-trip requests](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/mrtr).
The client returns the interaction response under the matching key in
`inputResponses`. For example, `{"approval":{"action":"accept"}}` records
consent to open the link. No client response authorizes execution. The host MUST
use the stored owner decision for redemption. While the decision is pending,
the host SHOULD omit the answered URL request on subsequent waits to avoid
repeated prompts. The Portal block and recheck flow stay the same.

### Waiting and Portal

- A parked client MUST NOT retry in a tight loop.
- **Portal.** A client that serves Portal SHOULD show the park as a
  block (Portal.md, "Blocks"): a `blocked` event with `kind: "approval"`,
  `blockId` equal to `requestState`, and `payload.approvalId` equal to the
  approval id, which names the call, in place of an ordinary tool result
  that says the call waits. When the `input_required` result carries a
  card, the client copies it unchanged into `payload.card`; it does
  not make a card of its own, and it does not change the card. It closes
  the block with `unblocked`
  after the retry that returns a final result. A host that resolves the
  approval SHOULD then send `recheck { blockId: <requestState> }` to that
  session, so the client retries at once and not at its next slow retry.

## Requestable grants

A launch may grant less than the manifest requests. The rest is **requestable**:
the host lists it, and the first use asks the owner. A host MAY also make a
capability requestable that the manifest did not request. Listing a capability
grants nothing: its first call still asks the owner.

- **Launch default.** By default a launch SHOULD grant only the capabilities that
  the host gives every run (for example the run's own memory). The manifest's
  request is the agent's disclosure, not a list to pre-grant: each other
  capability is requestable, so the owner sees its first call, with its
  arguments, before it runs. A host MAY let the owner pre-grant a capability
  before the run starts, as an explicit choice that the owner makes (for example
  in a section of its launch screen that the owner must open, or a command-line
  flag). A grant that the host keeps beyond one run (see "Durations") applies to
  the run by itself; a host does not need to copy it into the launch.
- **Listing.** A requestable tool or resource is registered with its real name,
  schema, and description, plus `_meta["pic/grant"] = "requestable"` and a
  host-written note at the start of its description. A granted entry carries
  `"granted"` or no key. A client MAY show requestable entries to its model, hide
  them, or present them its own way.
- **Asking.** A call to a requestable entry stores the call in a grant approval and
  returns `input_required` with its id as `requestState`: the MRTR flow above, on
  `tools/call` and `resources/read` alike. Nothing runs until the owner decides.
- **Redeeming.** The retry that echoes an approved grant approval runs the STORED
  call, never the retry's own arguments, at most once, even when the capability is
  granted by then. An approval for another capability or call redeems nothing.
- **Durations.** A host MUST let the owner resolve a grant approval for this run
  (the run and its resumes). A host MAY offer narrower durations (for example
  this call only) or wider ones (for example a time limit, or later runs of the
  same agent). The approval lists the durations it offers, and a host MUST
  refuse a resolution with a duration it did not offer. A grant appears on the
  next listing; a revoke removes it on the next request.
- **Pending limit.** A host MAY refuse a new grant request while the run already
  has a number of pending requests (requests the owner has not answered and that
  have not expired). The limit is host policy. A refused request stores nothing
  and returns a fixed text as a tool error (`isError: true`, or an MCP error for
  `resources/read`); the client may ask again after a pending request is
  answered or expires. A retry that echoes the `requestState` of an existing request is not a
  new request, and a host MUST NOT refuse it under this limit.
- **Headless runs.** A run that no human watches (for example one started by a
  webhook) lists nothing as requestable, so such a call fails fast. Such a run
  holds only what its launch grants.
- **Shared memory.** When the shared tier is requestable, `memory_search` takes
  `across_agents`; a call that sets it is the request.
- **Pay.** A first payment without the pay grant asks ONE approval that carries
  both the grant and the payment facts.
- **Web fetch.** A first fetch without the `web:fetch` grant asks ONE approval
  that carries both the grant and the fetch's host name. Approving it grants
  `web:fetch` for this run and writes the chosen rule (this host, or every
  domain); the stored fetch then runs once
  ([`web_fetch`](#web_fetch)).
- **Internet access is not a capability.** Whether the guest has internet is a
  launch setting ([file-format.md](file-format.md) §5.1), reported in `rt://info`
  `network`. It is never requestable and never granted or revoked in a run.
- **Connectors.** See [`request_connector`](#request_connector). A connector
  attached for this run stays attached for the run and its resumes, while the
  owner's connector grant is live. When a host offers a wider duration, the
  attachment lasts only while that choice is live: at its end, or on a revoke,
  the connector's tools leave the listing and a resume does not restore them.

## Always-allow

An owner may resolve an approval of a third-party call with **always-allow**. The
allowance MUST be bound to the conversation, the released version of the agent,
the connector id, the upstream tool name, and the tool definition's version, and
never to anything wider: never user-wide, never carried to another conversation
or another release. It holds for every run of the same conversation that runs
the same release (a resume starts a new run). While it holds, later calls to
that tool run without `input_required`. A changed upstream definition
invalidates it.

A host MAY also offer a **connector-wide** allowance: every tool of one
connector, with the same bindings except the tool name. It is bound to the
version of the connector's whole tool list, so a new or changed tool asks
again.

A tool whose definition carries a destructive hint MUST ask the owner whatever
the allowance, connector-wide included: an untrusted hint can only ever ADD
friction.

A host that offers [`web_fetch`](#web_fetch) keeps two more rule kinds, bound to
the conversation and never wider:

- a **host rule**: every fetch whose URL host is exactly one host name;
- an **every-domain rule**: every fetch.

Each redirect hop is checked against the same rules. A host SHOULD let the owner
remove a rule; the next fetch it covered asks again. Revoking `web:fetch` ends
all fetching, whatever the rules.

## Authorization vs denial

`authorization_required` (the owner must reconnect a lapsed or insufficient
connector grant) is distinct from a denial, and a host MUST NOT collapse the two: a
denial means the call may never work, while `authorization_required` means a human
must act before a retry can work. A lapsed grant drops the connector's tools from
the listing; when a call still reaches the connector (a lapse during the call), the
result is an in-band error that names the reconnect condition, never a bare
failure.

## Identity and `_meta`

Identity comes from the bearer token alone. Tool arguments MUST NOT carry user,
run, or agent identifiers, and nothing in `_meta`, `clientInfo` included,
authorizes anything or overrides the token's identity. A host MUST treat
identity-shaped values in arguments or `_meta` as inert data. A first-party tool's
input schema MUST NOT have identity-shaped properties.

The `_meta` keys of this profile are identifiers. They carry the `pic/`
prefix, the name of the profile, and are fixed:

| Key | Where | Meaning |
| --- | --- | --- |
| `pic/connector`, `pic/tool`, `pic/origin`, `pic/approval` | third-party tools | See [Third-party aggregation](#third-party-aggregation). |
| `pic/grant` | tools and resources | `"granted"` or `"requestable"`. |
| `pic/invocation` | `compact_context` | `"harness"`: for the harness, not the model. |
| `pic/card` | an approval's `input_required` result | The approval's card. See [Approvals (MRTR)](#approvals-mrtr). |

For deployed clients, see [compatibility with existing agents](agent-process.md#compatibility-with-existing-agents).

## Card requirements

An agent on this profile can say on its Portal card what it asks for before
it runs (Portal.md, "The `agent` block", `requires`). The card names this
profile as `pic/v1`.

```json
"requires": {
  "profile": "pic/v1",
  "connectors": [
    { "key": "linear", "url": "https://mcp.linear.app/mcp", "required": true },
    { "key": "calendar", "url": "https://calendar.example/mcp", "required": false }
  ],
  "grants": ["memory:owned", "web:search"]
}
```

- `connectors` has one entry for each `runtime.mcp` entry of the manifest
  that has a `url` (axe file-format.md §5.1): its key, its `url` and its
  `required`, as the manifest gives them. An entry with no URL (a `stdio`
  server) is not listed.
- `grants` lists the runtime grants that the manifest asks for, each as
  `<key>:<verb>` from the manifest's `runtime`: `memory:owned`,
  `memory:shared`, `web:search`, `web:fetch`, `userSummary:read`,
  `pay:spend` and `schedule:resume`. A manifest in the legacy shape is
  first normalized (file-format.md §5.5), so its `runtime.capabilities`
  gives the same entries, and its legacy memory words are read as
  file-format.md §5.1 says (`read` is `memory:owned`).
- The values come from the manifest, so the engine writes them, and an
  intermediary copies them unchanged with the rest of the `agent` block.
- `requires` is informative. It grants nothing, and it is a request and
  never a ceiling. A host gives and asks for each grant by the rules of
  [Requestable grants](#requestable-grants) ("Launch default", "Asking"),
  as it does for an agent without a card. The rules of this document do not
  change at run time.

## Tool names in a client

RT names its tools plainly (`memory_search`, `web_search`, `mcp_3p_<label>_<tool>`).
A client that shows the model several MCP servers at once MAY qualify each name by
its server, and the convention is `mcp__<server>__<tool>`. A client that does so
MUST name RT's server `rt`, so RT's tools read `mcp__rt__memory_search` and a
connector's tool reads `mcp__rt__mcp_3p_linear_list_issues`.

- **`rt` names RT, and only RT.** It is the server whose URL is `<PIC_URL>/mcp`.
  Other MCP servers a client connects to (an agent's own, or a host's separate
  MCP such as one that creates agents) are not part of RT and MUST use another
  server name. A client MUST NOT name a non-RT server `rt`, and MUST NOT name RT
  after a host (such as `agency`), because that name then collides with a
  server of the same name that is not RT.
- **Brokered connectors are RT's.** This holds only for MCP servers that the host
  brokers through RT. The host is then the only MCP client of the connector
  ([Third-party aggregation](#third-party-aggregation)), and its tools arrive in
  the RT listing and take the `rt` qualifier with the rest of it. A client MAY
  also connect to an MCP server outside RT (an agent's own stdio server, or an
  HTTP server it holds credentials for). Those tools are not RT's: they take
  their own server name, never `rt`.
- **Qualifying is the client's choice.** The profile does not require it, and the
  qualifier is not part of the name RT knows: a client strips it before it sends
  `tools/call`. `@5d-tech/agent-core`'s Pi integration qualifies, and also defers
  `mcp_3p_*` tools behind tool search so a large connector does not fill the
  context. A client that does not qualify shows the model the plain names.

## Host tools vs harness tools

"New capabilities without harness releases" applies to HOST tools: verbs that are
entirely a server-side effect (search, memory, connectors). Verbs that need the
client's own behavior (a local shell, file editing, fetching a page from the
guest, attaching an artifact, putting memories into a prompt at turn start) stay
client tools and ship with the client. [`web_fetch`](#web_fetch) is the host's
own fetch, a server-side effect, so it is a host tool; a client's own page fetch
from the guest is a different tool, and a client MAY offer both
([agent-process.md](agent-process.md#internet-access)). A new runtime verb SHOULD be designed as a host tool first; RT is
not a place for verbs that secretly need client cooperation.

A third kind is plumbing that a client calls on its own behalf, never the model.
A host MAY serve such routes beside `/mcp` under `PIC_URL`, with the same bearer and
identity rule. They MUST NOT appear in `tools/list`, because a listing is an
invitation to the model. Agency's agent-folder file routes are of this kind
([agency.md](agency.md#agent-folders)).

## Faults vs outcomes

A **fault** (a bad token is `401`, a malformed envelope, an unknown tool) is a
transport or protocol refusal. An **outcome** (a tool that ran and failed, a denied
connector, a rate-limited approval queue) is an in-band result with `isError: true`
and host-written text. A client gives outcomes to its model and treats faults as its
own problem.

## Profile identification and versioning

The [PIC compatibility date](agent-process.md#runtime-version) identifies
the runtime contract that includes this profile. In `server/discover`, the
reference host reports the name `agency-runtime` and the build identifier
`mcp:2` for the PIC information revision (`mcp:1` previously). The profile is versioned independently
of the MCP revision it uses. A host adds capabilities by registering more tools and
resources, which is compatible by default; the profile version changes only when
the profile's semantics (naming, MRTR, `rt://info` sections) change incompatibly.
