# Portal v1 (`portal.v1`)

## Overview

Portal is the HTTP protocol that clients use to hold **resumable sessions**
with agents: create a session, send prompts and controls as **commands**,
and consume an ordered stream of typed **events** over Server-Sent Events.
It is designed for the human plane, which renders a live conversation, and
for agents that can be modeled as pure functions over their session's event
log.

The design rests on a few ideas:

- **Sessions are resources.** An agent lives at a base URL, and the protocol
  mounts at a fixed postfix under it.
- **Commands go in, events come out.** A command is a request that the agent
  can refuse; an accepted command is recorded in the log as exactly one input
  event, followed by the events it causes.
- **The log is the session.** Durable events form a contiguous, replayable
  log. An agent in `events` mode keeps no state that the log does not hold,
  so any holder of the log can restore, move, or fork the session.
- **Users sign in at the agent's own service.** An agent that acts on a
  user's account names its OAuth authorization server, and the client signs
  the user in there, also in the middle of a conversation (see
  [Authentication](#authentication)).
- **Bytes travel by reference.** Events and commands carry text and JSON.
  A file (an upload, an image, a video the agent made) is a path in the
  session's file store, and the log names it with a `files:` reference (see
  [Files](#files)).
- **Everything else is optional and advertised.** Files, scenes,
  checkpoints, cut seeds, and the ID floor are separate conformance levels
  (see [Conformance](#conformance)).

### Document conventions

This document is the normative specification. The key words **MUST**,
**MUST NOT**, **REQUIRED**, **SHOULD**, **SHOULD NOT**, **RECOMMENDED**,
**MAY**, and **OPTIONAL** are to be interpreted as described in BCP 14
(RFC 2119, RFC 8174) when, and only when, they appear in all capitals.

- The machine-readable schema is [`main.tsp`](main.tsp) (TypeSpec). This
  document and the schema are maintained together; a disagreement between
  them is a defect, and this document decides.
- Paragraphs marked **Note** are informative. Examples are informative.
- Where this document names Agency (by 5D), it names one host and the first
  implementation, as an example. No rule depends on it.
- The `@portal-protocol/core` SDK (in 5d-tech/packages) implements this document. It is not
  normative; where the SDK and this document disagree, the SDK has a defect.
- "Bytes" means UTF-8 bytes. 1 KiB is 1,024 bytes and 1 MiB is 1,048,576
  bytes. A size measured "on the JSON encoding" counts the bytes of the
  value as it is serialized, escapes included.

## Terminology

- **Agent** — the server. It serves the agent card and the session routes
  under one base URL.
- **Client** — anything that calls the agent's routes: a browser app, a
  command-line tool, or a host's backend. The protocol is symmetric between
  them. For hydration, "the client" is whoever holds the log.
- **Host** — a platform that runs agents or fronts them for users. A host can
  proxy commands, store the log on behalf of disposable agents, and render
  sessions. A host is a client of the agent and a server to its own users.
- **Scene host** — the part of a client that runs an approved scene document
  (see [Scene host requirements](#scene-host-requirements)).
- **Engine** — the part of an agent that keeps this protocol's invariants:
  sequencing, idempotency, one active turn, replay, and adoption.
- **Harness** — the agent-specific code that the engine calls to run a turn
  (for example, a model loop with tools).
- **Session** — a resource, named by `sessionId`, that holds one ordered log of
  durable events and at most one active turn.
- **Turn** — one unit of agent work. An accepted `prompt` or `custom` command
  starts it; `turnStart` and exactly one `turnEnd` with the same `turnId`
  bound it.
- **Command** — a client-to-agent request on `POST /sessions/{id}/commands`.
  It can be refused, and it is idempotent by its `commandId`.
- **Event** — an agent-to-client message on the session's stream.
- **Durable event** — an event that carries a `sequence`. Durable events are
  retained, replayed, and form the log.
- **Transient event** — an event that carries no `sequence`. It exists only on
  the live stream.
- **Log** — the ordered durable events of one session.
- **Input echo** — the `echoCommand` event that records one accepted command.
- **Hydration** — making a session exist in the agent in a given state, with
  `PUT /sessions/{id}` (see [Hydration](#hydration)).
- **Adoption** — an agent taking a supplied log as a session's history, on
  `PUT` (same identity) or on a seeded `POST` (a fork).
- **Checkpoint** — a durable restoration point in the log (see
  [Checkpoints](#checkpoints)).
- **User** — the person a session serves. A command with no `sender` is the
  user's.
- **Owner** — the principal that controls a session at its host: the identity
  that the host authenticated when it created the session, or to which it
  granted access. The protocol carries no owner field; authentication and
  authorization decide who may act as the user.
- **Protocol root** — `<base>/portal.v1`, with no trailing slash: the URL
  at which the protocol mounts. It is also the agent's OAuth resource
  identifier (see [Authentication](#authentication)).
- **Subject** — the user whom an access token identifies: the authorization
  server's `sub` for that user.
- **Session file** — a file that a session holds, named by a path. Each
  `fileAdded` event announces one **version** of a path, identified by the
  SHA-256 of its bytes (see [Files](#files)).
- **File reference** — a `files:` URI that names a session file (see
  [The `files:` reference](#the-files-reference)).

## Wire

### Transport and addressing

- Plain JSON over HTTPS; streaming via Server-Sent Events
  (`text/event-stream`). Bodies are UTF-8 JSON (RFC 8259). There is no
  protobuf and no envelope framing.
- JSON field names are camelCase. `sequence` is a JSON number; servers MUST
  keep it below 2^53. Timestamps are RFC 3339 strings. Commands and events
  carry no binary content: bytes travel through the file routes, and the
  log holds only references to them (see [Files](#files)).
#### Protocol root

Portal mounts at `<base>/portal.v1`. The base may include a path prefix.
Given an agent's base URL, a client fetches its card at
`GET <base>/portal.v1/`. If the URL already ends in the protocol root,
the client uses that root directly. Servers MUST treat `/portal.v1` and
`/portal.v1/` as equivalent for the card route.

### Routes

All routes are relative to `<base>/portal.v1`.

| Route | Semantics |
| --- | --- |
| `GET /` | The agent card. |
| `GET /icon` | The agent's icon, a PNG, JPEG or WebP image. Optional (see [The icon route](#the-icon-route)). |
| `POST /sessions` | Create a session → `201` + `SessionState`. Body `{ clientInfo?, events?, lastSequence? }`. A body with `events` is a seed log: a **fork** that adopts the history (see [Adoption](#adoption)). |
| `PUT /sessions/{id}` | Load or reconstitute a session → `200` + `SessionState`. Body `{ events?, lastSequence?, suppressOpening?, coveredPrefix? }` (see [Hydration](#hydration) and [Cut seeds](#cut-seeds)). |
| `DELETE /sessions/{id}` | Close a session → `204`. Idempotent. |
| `GET /sessions/{id}/events` | Subscribe to the session's event stream (SSE). |
| `POST /sessions/{id}/commands` | Submit one command → `200` + `CommandAck`, or a typed refusal. |
| `GET /sessions/{id}/commands/{commandId}` | Read one accepted command's `CommandAck`, or `404 command-not-found`. |
| `POST /sessions/{id}/files` | Upload the bytes of one file → `201` + `UploadedFile`. Only for an agent with files (see [File routes](#file-routes)). |
| `GET /sessions/{id}/files` | List the session's current files → `200` + `FileList` (see [File routes](#file-routes)). |
| `GET /sessions/{id}/files/{path}` | Read the bytes of one file version (see [File routes](#file-routes)). |

`clientInfo` is `{ platform?, uuid? }`: optional, free-form identification of
the creating client (for example `"web"` and a device ID). It has no protocol
effect, and an agent MUST NOT make authorization decisions from it.

### Agent card

The card says what the agent is and how this endpoint serves it. It has
two blocks with different owners:

- **`agent`**: what the agent is. The engine writes it, and the facts stay
  the same wherever the agent runs.
- **`endpoint`**: how this endpoint serves the agent. Whatever serves the
  protocol root writes it: the agent itself, or an intermediary (see
  [Rules for an intermediary](#rules-for-an-intermediary)).

`links` holds pointers. Each of its keys has one of the two owners.

```json
{
  "protocol": "portal.v1",
  "agent": {
    "name": "coder",
    "displayName": "Coder",
    "description": "Pairs on code.",
    "version": "1.4.0",
    "features": ["scene.v1", "blocks"]
  },
  "endpoint": {
    "identifier": "urn:air:example.com:coder",
    "publisher": { "name": "Example", "url": "https://example.com" },
    "sessions": { "hydration": "events", "timeOrderedIds": true },
    "files": { "maxFileBytes": 1073741824 },
    "auth": {
      "required": false,
      "methods": [
        {
          "type": "oauth",
          "resourceMetadata": "https://example.com/.well-known/oauth-protected-resource/agents/coder/portal.v1"
        }
      ]
    }
  },
  "links": {
    "repo": "https://example.com/src/coder",
    "icon": "https://example.com/agents/coder/portal.v1/icon",
    "otherInterfaces": [
      { "protocol": "a2a", "version": "0.3", "url": "https://example.com/a2a/" }
    ]
  }
}
```

Top level:

- `protocol` is REQUIRED and MUST be `"portal.v1"`. A client checks it
  before it reads other members.
- `agent` and `endpoint` are REQUIRED objects. `links` is an optional
  object.
- Consumers MUST ignore unknown members at every level of the card.

#### The `agent` block

- `name` is REQUIRED: the agent's short machine name, as its author gives
  it (for example `coder`). It is not unique. `endpoint.identifier` is the
  identifier.
- `displayName` is optional: the title that people see. When it is absent,
  a client shows `name`.
- `description` is optional: one line about the agent, for people.
- `version` is optional: the agent's release version. It is the only
  version on the card.
- `features` is an optional array of strings. Its vocabulary is in
  [Card features](#card-features) below.
- `requires` is optional: what the agent asks for before it runs, in the
  terms of a runtime profile. It is `{ profile, connectors?, grants? }`.
  `profile` is a non-empty string that names the runtime profile, and the
  profile defines `connectors` and `grants`. A client that does not know the
  profile MUST ignore `requires`, and a client ignores a `requires` that is
  malformed: the card stays valid. `requires` is informative: it does not
  give the agent anything, and a host still asks for each grant at launch.
  The [PIC runtime MCP profile](../../axe/specs/RuntimeMCP.md#card-requirements)
  uses `pic/v1`.

#### Card features

`agent.features` is an open vocabulary of strings. Consumers MUST ignore
values they do not know. A value is listed only when a client can rely on a
defined behavior. Defined values:

| Value | Meaning |
| --- | --- |
| `scene.v1` | The agent implements the Scenes level. |
| `blocks` | The agent emits `blocked` and `unblocked` events for its waits outside the conversation, and accepts `recheck` (see [Blocks](#blocks)). A client MAY rely on these events, and stop other ways of learning of the waits, only when this value is present. |

A feature is a string, not an object. A feature that gets parameters gets
its own member of the card, as `endpoint.files` has.

**Note:** earlier cards also had five hint values: `htmlSnippets`,
`toolEvents`, `elicitation`, `steering` and `streaming`. They are removed,
because a client handles those events and commands whether or not the hint
is present. A client ignores them like any unknown value.

#### The `endpoint` block

- `identifier` is optional: a stable identifier of the agent at this
  publisher. It stays the same across releases, so `identifier` together
  with `agent.version` names one release. An endpoint that has no publisher
  (for example an agent that a developer runs on a laptop) has no
  `identifier`.
- `publisher` is optional: `{ name, url }`, two strings. It names who
  publishes the agent at this endpoint, and `url` is an `https` page about
  the publisher.
- `sessions` is REQUIRED: how this endpoint keeps sessions.
  - `hydration` is REQUIRED: `"none"` (the endpoint retains session state)
    or `"events"` (the endpoint reconstructs state purely from a replayed
    event log). See [Hydration](#hydration).
  - `timeOrderedIds: true` says that the endpoint applies the ID floor (see
    [Time-ordered IDs](#time-ordered-ids)). Its clients MUST generate
    time-ordered IDs.
  - `cutSeeds: true` says that the endpoint accepts
    `coveredPrefix: "omitted"` on `PUT` (see [Cut seeds](#cut-seeds)). It is
    valid only with `hydration: "events"`.
- `files` says that the endpoint has session files (see [Files](#files)).
  When `files` is absent, the endpoint has no files: a client MUST NOT send
  it a file command, a request to a file route, or a `resource` block with
  a `files:` URI.
  - `maxFileBytes`, when present, is a positive integer: the largest upload,
    in bytes. It is a check that a client can do before a slow upload
    starts. The upload route makes the final decision
    (`413 file-too-large`).
- `auth` says that users can sign in at this endpoint:
  `{ required, methods }`. See [Sign-in methods](#sign-in-methods).

#### Sign-in methods

`auth.required` is a boolean. When it is true, every route except the card
and the [icon](#the-icon-route) answers `401` without a credential. It
applies to every method.

`auth.methods` is a non-empty array of methods, in the order that the
endpoint prefers. Each method is an object with a string `type`:

| `type` | Meaning | Members |
| --- | --- | --- |
| `oauth` | The user signs in with the flow in [Authentication](#authentication). | `resourceMetadata` (REQUIRED): the URL of the endpoint's protected-resource metadata, with the rules in [Protected-resource metadata](#protected-resource-metadata). |
| `bearer` | A static token that the user already has. There is no discovery. | none |
| `apiKey` | A key in a named request header. | `header` (REQUIRED): the header name, an RFC 9110 token. `obtainUrl` (optional): an `https` page where a user gets a key. |

- A client uses the first method that it supports. It MUST ignore a method
  whose `type` it does not know.
- A method of a known `type` that breaks the rules of its row makes the card
  malformed.
- An endpoint that publishes protected-resource metadata MUST list an
  `oauth` method.
- A `401` challenge stays the authority (see [Challenges](#challenges)).
  The card lets a client build its UI before its first request.
- There is no method for a cookie. A browser sends a cookie only to the
  origin that set it, so only a page on that origin can use one, and that
  page does not need the card to know it.

#### Links

`links` holds pointers that change nothing on the wire. Each key has one
owner:

| Key | Owner | Meaning |
| --- | --- | --- |
| `repo` | agent | An `https` URL where the agent's source code is. It is presentation only: nothing checks that the repository holds the source of this agent. |
| `documentation` | agent | An `https` URL where the agent's documentation is. |
| `icon` | endpoint | The URL of the agent's icon. An agent that serves the [icon route](#the-icon-route) points at it. |
| `bundle` | endpoint | A downloadable package of the agent, for self-hosting: `{ url, sha256?, sizeBytes? }`. It is the package of release `agent.version`. `sha256` is the lowercase hexadecimal SHA-256 of the file's bytes, and `sizeBytes` is its size. A consumer that downloads the file SHOULD check both when present. This document does not define the package format. **Note:** an agent packaged with axe points at its `.axe` file; see [`axe/specs/file-format.md`](../../axe/specs/file-format.md). |
| `otherInterfaces` | endpoint | Other protocol bindings for the same agent, as `{ protocol, version?, url }`. The serving interface never lists itself. Consumers MUST ignore entries with unknown protocols. |

#### Rules for an intermediary

An **intermediary** serves the protocol root of an agent that runs behind
it: for example, a host that proxies an agent that runs in a sandbox. Its
card is not the engine's card.

1. The intermediary copies `agent` (with `requires`), `links.repo` and
   `links.documentation` unchanged from the engine's card. It does not add
   or remove a feature, and it does not change a name.
2. When it cannot read the engine's card now (for example, no copy of the
   agent runs), it serves a copy that it kept for the same release.
3. It writes `endpoint`, `links.icon`, `links.bundle` and
   `links.otherInterfaces` completely from its own facts. It copies no
   member of the engine's `endpoint`: the engine's sign-in, session rules
   and file limits are not valid through the intermediary.
4. It advertises only what it does itself. For example, it sets
   `timeOrderedIds` only when it applies the ID floor itself, not because
   the engine behind it does.

**Note:** the TypeScript SDK's `intermediaryCard` applies rules 1 and 3.

#### The icon route

`GET <base>/portal.v1/icon` is an optional route that answers with the
agent's icon.

- The body is a raster image: `image/png`, `image/jpeg` or `image/webp`.
  The `Content-Type` names it. An endpoint MUST NOT serve SVG or any other
  type here, because a document of such a type can hold script.
- An endpoint with no icon answers `404 invalid-request`.
- The route needs no credentials, like the card.
- An endpoint that serves the route SHOULD point `links.icon` at it.
- A client MUST NOT show an icon whose bytes are not of the type that its
  `Content-Type` names.

#### Caching the card

The card changes when a new release is published and when the endpoint
changes (for example its file limits or its sign-in).

- A server SHOULD send an `ETag` with the card, and answer a `GET` with a
  matching `If-None-Match` with `304` and no body.
- A client that keeps a card SHOULD revalidate it (a `GET` with
  `If-None-Match`) before it relies on it for a new session.

#### The flat card (deprecated)

Before the `agent` and `endpoint` blocks, all card members were at the top
level. During a deprecation window:

- A server MUST also write the flat members, so that older clients can
  read the card: `name`, `description`, `capabilities` (the features),
  `hydration`, `timeOrderedIds`, `cutSeeds`, `files`, `auth`
  (`{ required, resourceMetadata }`, from the first `oauth` method),
  `securitySchemes`, `otherInterfaces` and `bundle`. Their values MUST
  agree with the blocks.
- The flat `files` is `{ maxFileBytes, maxTotalBytes }`, two positive
  integers. A server writes it only when the endpoint has `files` with a
  `maxFileBytes` and the server knows its quota. An endpoint with no
  `files` has no flat `files`, because an older client reads that member
  as the agent's declaration that it has files.
- A client reads each block, when it is present, and ignores the flat
  members that the block replaces. When a block is absent, the client reads
  the block from the flat members: `agent` from `name`, `description` and
  `capabilities`; `endpoint` from `hydration`, `timeOrderedIds`,
  `cutSeeds`, `files.maxFileBytes` and `auth` (one `oauth` method);
  `links` from `otherInterfaces` and `bundle`. A flat `auth` and `files`
  follow the rules that they had before.

A later version of this document names the release that ends the window.

#### Discovery

Portal does not prescribe how a client finds an agent. A client starts from
an agent's base URL or protocol root, and how it gets one is outside this
document: a shared link, a directory, the client's own configuration, or a
discovery format.

Portal can be used alongside a discovery format, which then gives the shape
of a listing. For example, an entry for a Portal agent in ARD (Agentic
Resource Discovery, <https://agenticresourcediscovery.org/spec/>) sets
`type` to the [media type](#media-type) below and `url` to the card URL,
`<base>/portal.v1/`:

```json
{
  "identifier": "urn:air:example.com:coder",
  "displayName": "Coder",
  "type": "application/portal-agent-card+json",
  "url": "https://example.com/agents/coder/portal.v1/",
  "description": "Pairs on code.",
  "representativeQueries": ["pair with me on a failing test", "review my change"]
}
```

The discovery format, not this document, defines the rest of the entry and
where a site publishes it.

#### Media type

Where an agent card must be identified by media type, for example the `type`
of a discovery entry, use:

```
application/portal-agent-card+json
```

The name identifies the JSON document returned by `GET <base>/portal.v1/`
(the agent card above). A consumer that resolves a resource of this type
reads the card and speaks the protocol that its `protocol` field names to
the card's base URL. The type is not IANA-registered; this document is its
defining document.

### Content blocks

Commands and events carry content as an array of blocks. A block's `type`
selects its shape:

| `type` | Fields | Rules |
| --- | --- | --- |
| `text` | `text` | Any string, including empty. Markdown in it can hold `files:` references (see [Where a reference is valid](#where-a-reference-is-valid)). |
| `resource` | `uri`, `mimeType?`, `text?` | `uri` MUST NOT be empty. An absent `text` means a link-style reference. A `uri` that starts with `files:` MUST be a valid [`files:` reference](#the-files-reference) that resolves at the event that holds the block. |
| `html` | `html?` or `url?`, `sha256?`, `title?`, `height?` | Exactly one of a non-empty inline `html` (at most 65,536 bytes) or a non-empty `url`. `height`, if present, MUST be a positive integer. See [HTML snippets](#html-snippets). |

These rules bind every block that an agent emits and every block that a
command carries. An agent MUST refuse a command that carries a block that
breaks them with `400 invalid-command`. Content appears in `prompt`, `steer`,
and `respond` commands, in `messageEnd.content`, `toolCall.content`, and
`turnEnd.artifacts[].content`.

Content carries no binary data. An image, a document, or any other file is a
session file, and content refers to it: a `resource` block such as
`{ "type": "resource", "uri": "files:renders/chart.png", "mimeType": "image/png" }`
is an attachment, and Markdown such as `![](files:renders/chart.png)` shows
it inline (see [Files](#files)). There is no `image` block. A consumer
treats a block of an unknown `type` as content it cannot show; this includes
the `image` block that logs written before this change can hold.

**Old `image` blocks.** An agent MUST NOT emit an `image` block, and MUST
refuse a command that carries one with `400 invalid-command`. A log that a
caller hydrates or adopts (see [Hydration](#hydration)) can still hold one
in an earlier event: that log stays valid, the block is content that no one
shows, and the [transcript projection](#transcript-projection) leaves it
out. So old sessions continue, and no new base64 content enters a log.

### Envelopes

#### Command (client → agent)

```json
{
  "commandId": "0199c6a1-7f3e-7c4d-9a51-3b0f0c2d9e10",
  "expiresAt": "2026-07-21T12:00:30Z",
  "sender": { "kind": "user", "handle": "@ada" },
  "payload": { "type": "prompt", "turnId": "t1", "content": [ { "type": "text", "text": "hi" } ] }
}
```

- `commandId` is a client-generated idempotency key, unique per session (see
  [Idempotency](#idempotency)).
- `expiresAt` is an optional acceptance deadline (see
  [Idempotency](#idempotency)).
- `sender` is optional (see [Senders](#senders)).
- `payload` is one of the [command payloads](#command-payloads).

#### Event (agent → client)

```json
{
  "sessionId": "s1",
  "sequence": 42,
  "createdAt": "2026-07-21T12:00:00Z",
  "sender": { "kind": "agent" },
  "payload": { "type": "textDelta", "turnId": "t1", "messageId": "m1", "contentIndex": 0, "text": "hel" }
}
```

- **Durable events** carry `sequence`; **transient events** carry none (see
  [Durable vs transient](#durable-vs-transient)).
- `correlationId` pairs a `request` event with its `respond` command.
- `commandId` on an input echo names the command that produced the echo (see
  [Idempotency](#idempotency)).
- Consumers MUST ignore unknown envelope fields and treat unknown
  `payload.type` values as no-ops. This is the additivity guarantee.

#### Senders

`sender` is `{ kind, handle? }`. It says who put a command or an event on the
wire. `kind` is an open vocabulary; these kinds are defined:

| `kind` | Meaning |
| --- | --- |
| `user` | The session's user. An absent `sender` on a command or an input echo means `user`. |
| `agent` | The agent. An absent `sender` on an output event means `agent`. On an input echo, `agent` marks a command that the harness injected to continue its own work. |
| `system` | A command that the runtime around the harness injected: the opening prompt (see [Opening greeting](#opening-greeting)) or an approval continuation (the runtime resumes work after the user approved an action). |
| `trigger` | Host-originated input, for example from a webhook, subscription or scheduled task. It can start a session or a later turn in an existing session. `handle` names the source. |
| `scene` | Input from a scene: the engine assigns it to every `custom` command (see [Scene commands](#scene-commands)). |

- A host that proxies commands on a user's behalf MUST drop a
  client-supplied `sender`, so that a non-user kind on the log is always the
  host's or the agent's own word.
- Clients SHOULD render every non-user kind as something other than the
  user's words. Clients MUST NOT show the prompt echo of a `system` command
  as a conversation message. It remains in the durable log.
- Sender kind alone does not authorize anything (see
  [Security considerations](#security-considerations)).

**Note:** for a `trigger`, Agency sets `handle` to the webhook provider (for
example `standard_webhooks`) or to `stream:<slug>` for a category-stream
subscription. Scheduled tasks use `handle: "cron"` for a manifest cron or
`handle: "resume"` for a self-scheduled turn in the same chat.

#### Scheduled turns

`{ kind: "trigger", handle: "cron" | "resume" }` identifies a host's
scheduled prompt in an existing chat. It is not the user's words. A
`turnEnd` with `stopReason: "skipped"` indicates no completion notification
is needed. The sender reuses `trigger`; `skipped` adds a value to the open
stop-reason vocabulary. A client that collapses a skipped turn MUST keep any
unresolved user input visible.

### Command / event model

Client→agent messages are **commands**; the durable session log is
**events**. A command is a request: it can be refused, and it is idempotent
by `commandId`. An event is a fact: sequenced, retained, replayed.

- An accepted command is echoed into the log as **exactly one input event**
  whose payload is `{ type: "echoCommand", command: CommandPayload }`, with
  `sequence` assigned at acceptance and `sender` populated. The exactly-one
  rule is the idempotency guarantee for the echo, not a cap on consequences.
- The cascade is one-to-many. One `prompt` command produces: the prompt
  echo → `turnStart` → message/tool events → `turnEnd`. All events of a
  cascade share the command's `turnId`.
- Because accepted input is broadcast on the stream like any other event,
  every subscriber sees inputs from every other client of the session
  (multi-device sync).

### Command payloads

| Type | Fields | Semantics |
| --- | --- | --- |
| `prompt` | `turnId`, `content[]` | Start a turn. Refused `turn-in-progress` while a turn is active. `turnId` MUST be unique for the session's lifetime (see [Time-ordered IDs](#time-ordered-ids) for how an engine enforces this after a checkpoint); `content` MUST be non-empty. |
| `cancel` | `turnId` | Request cancellation of the active turn. Acceptance means the request was accepted, not that cancellation won the race; the eventual `turnEnd` is authoritative. |
| `steer` | `turnId`, `content[]` | Append guidance to the ACTIVE turn without cancelling it. `content` MUST be non-empty. Refused `turn-not-active` when idle. The agent incorporates it at its next natural boundary. |
| `respond` | `correlationId`, `content[]?`, `decision?` | Answer a pending `request` event (see [Requests and responses](#requests-and-responses)). Refused `unknown-correlation` if no such request is pending. |
| `custom` | `turnId`, `sceneId`, `name`, `data` | Start one scene-bound turn (see [Scene commands](#scene-commands)). |
| `sceneRejected` | `sceneId`, `reason: "user-declined" \| "bundle-unsupported"` | Record one host-reported local decline. No `turnId`; starts no turn and is accepted during active work (see [Scene commands](#scene-commands)). |
| `addFile` | `path`, `sha256` | Add an uploaded file to the session. No `turnId`; starts no turn and is accepted during active work. Refused `upload-not-found` unless `path` and `sha256` are a pending upload of this session (see [File commands](#file-commands)). |
| `removeFile` | `path` | Remove a file that the user added. No `turnId`; starts no turn and is accepted during active work (see [File commands](#file-commands)). |
| `recheck` | `blockId` | Ask the agent to check an open block again now. No `turnId`; starts no turn and is accepted during active work. Refused `unknown-block` unless `blockId` names an open block (see [Blocks](#blocks)). |

The command vocabulary is closed in v1: an agent refuses an unknown command
type with `400 invalid-command`.

#### Requests and responses

A `request` event (`{ turnId, kind, payload? }` with an envelope
`correlationId`) asks the client for input. The turn waits until a `respond`
command with the same `correlationId` is accepted, or until the turn ends.

- `kind` is an open vocabulary. `question` and `permission` are the
  conventional kinds. The protocol defines one kind, `authorization`, and
  its payload (see [Sign-in during a turn](#sign-in-during-a-turn)). For
  every other kind the shape of `payload` is agent-defined, and a client
  that does not know an agent's shape SHOULD show the request as
  unanswerable rather than guess.
- `decision` is an open string. The protocol defines two values. `decline`:
  the client does not answer. `authorized`: the user signed in for an
  `authorization` request. A client SHOULD answer a request of a `kind` it
  does not support with `decision: "decline"`. All other values are
  agent-defined.
- `content` carries a free-form answer, under the [content block](#content-blocks)
  rules.

**Note:** the SDK fixture agent sends `kind: "question"` with
`payload: { question, options }` and reads `decision: "yes"`.

#### Durable questions

A host that offers durable questions MUST store and signal a `request` when
it receives the event, without waiting for `turnEnd`. Reading the request
does not answer it. A tool timeout or sandbox stop MUST NOT silently remove
the host's ability to take an answer. Explicit cancellation or expiry may do
so, and the client must show it. Authorization and approval validity remain
bound to their original action and security context.

`respond` still answers only a live pending request; replaying a request
event does not reconstruct its tool stack. A durable host can use `respond`
while that request exists, then a new user `prompt` linked in the host's
stored state when the original turn has ended. This requires no new command
type. The host MUST serialize the delivery choice and persist the answer
and command ids before sending. A first-attempt definite `unknown-correlation`
refusal allows fallback; a lost acknowledgement does not. After an uncertain
attempt, a later refusal can also mean an accepted answer was lost from the
agent log. The host MUST retain the original delivery choice until stored
evidence resolves that uncertainty. An accepted response and
a continuation must never both receive the same answer. Prior accepted
commands and completed tool effects must not be replayed to restore the
question.

#### Blocks

A **block** is a wait for something outside the conversation, for example
a decision that an owner makes on the host. The agent cannot continue the
blocked work until that thing changes, and the change does not come from a
`respond`. A `request` holds its turn open; a block lets the turn end.

- **`blocked`** (durable) `{ blockId, kind, turnId?, toolCallId?, toolName?,
  payload? }` opens a block. `blockId` MUST be a non-empty string, unique for
  the session's lifetime; a `blocked`, `unblocked`, or `recheck` with an
  empty `blockId` is malformed. `kind` is an open vocabulary; the protocol defines one value, `approval` (below).
  For other kinds the shape of `payload` is agent-defined. A client that does
  not know a `kind` shows the session as waiting and offers no action.
- **`unblocked`** (durable) `{ blockId, kind, outcome, toolCallId?,
  toolName?, result? }` closes an open block, and MUST name one. `kind` and
  `toolCallId` and `toolName` repeat those of the `blocked` event, so the
  event can be read alone (for example after a checkpoint). It has no `turnId`: it can come between turns or
  during a turn, and it belongs to no turn. `outcome` is an open vocabulary:
  `completed`, `failed`, `denied`, `expired`, `cancelled`. `result`
  `{ output?, content[]?, isError? }` is the outcome of the blocked work when
  that work ran, with the meaning of the same fields of a terminal `toolCall`.
- **Blocked tool calls.** A block with a `toolCallId` blocks that call, and
  its `toolName` MUST be the call's. Its `blocked` event MUST come in the
  call's turn, after the call's `pending` event and before any terminal
  `toolCall` event for it. From then on the call is blocked: no later
  `toolCall` event names it, and it needs no terminal status before
  `turnEnd` (see the tool call rule under [Sessions](#sessions)). A client
  shows the call as waiting from the `blocked` event, and its outcome from
  the block's `unblocked` event, which closes the call. A turn that ends
  with a blocked call and with no error or cancel ends with
  `stopReason: "blocked"`.
- **Blocks of no turn.** A `blocked` event with no `turnId` belongs to no
  turn: work that runs outside a turn (for example a background task of
  the agent) waits on it. It names no tool call, so it has no `toolCallId`
  and no `toolName`. It can come between turns or during a turn, and it
  does not change how any turn ends. Its `blockId` is unique for the
  session's lifetime, as for any block, and `recheck` and `unblocked`
  treat it as they treat any other block.
- **`recheck { blockId }`** asks the agent to check the outside state of an
  open block again now. Accepted only while `blockId` names an open block,
  else refused `409 unknown-block`; a late `recheck` after `unblocked` is
  normal and harmless. It has no `turnId`, starts no turn, and is accepted
  during active work. It carries no authority: the agent MUST get the
  outcome from the party that the block waits for, never from the command.
  So any party that may send commands to the session may send it, and an
  unneeded `recheck` costs the agent one check. The party that resolves a
  block (for example the host) SHOULD send `recheck` when it does.
- **Agent checks.** An agent MAY also check an open block on its own
  schedule, but MUST NOT check in a tight loop.
- **Lifetime.** A block stays open across turns, restarts, and hydration:
  the open blocks of a session are the `blocked` events of its log with no
  `unblocked` event. An agent that adopts a log with open blocks MUST either
  check them again or close them, for example with `outcome: "expired"`.
- **`approval`.** The block waits for a decision on the host, outside this
  protocol. `payload` is `{ approvalId, url?, card? }`: `approvalId` is the
  host's ID for the decision, and `url`, when present, is an `https` page
  where the person who decides can do it. The client's user does not answer
  an approval with a command.
- **The approval card.** `card`, when present, is what the host shows the
  person about the decision, so a client can show the wait at once. It is a
  JSON object: `title` is a non-empty string, one line that names what the
  approval allows, and `text`, when present, is a string that gives the
  details (for example a summary of the call's arguments). A host MAY add
  other members; a client ignores the members it does not know. The host
  makes the card and gives it to the agent (for an agent on the runtime
  MCP profile, in the result that parks the call); the agent copies it into
  `payload` unchanged and does not make one of its own. A client ignores a
  `card` that is not an object with a non-empty string `title`, or whose
  `text` is not a string, and reads the rest of the payload as if it had no
  card.
- **A card is the agent's claim.** The agent writes the `blocked` event, so
  a card can say anything: a harmless card can name a dangerous approval.
  A client MUST NOT show an agent's card as the thing the person approves,
  and MUST NOT let the person approve from it, unless a party that the
  client trusts vouches for the card. A host vouches for a card when every
  event of the session reaches the client through the host, and the host
  replaces each approval card with its own record of that approval (or
  removes a card whose `approvalId` is not a decision of that session). The
  client knows this from how it reaches the session, never from a field in
  the event. Otherwise the client MAY show the card as a placeholder, marked
  as not yet confirmed, and lets the person approve only after it got the
  approval's details from the host.

An agent that emits blocks advertises `blocks` in the card's
[features](#card-features) (`agent.features`). A client that does not see it keeps
whatever other way it has to learn of the agent's waits.

### Event payloads

Durable:

| Type | Notes |
| --- | --- |
| `sessionState` | Session snapshot: `{ state: SessionState }`. Emitted un-sequenced as the subscription snapshot (see [Subscription and replay](#subscription-and-replay)). A sequenced `sessionState` is a normal durable event that records a material change of the session's state; what counts as material is implementation-defined (for example a new `title`). **Note:** neither SDK emits a sequenced `sessionState`. |
| `echoCommand` | `{ command: CommandPayload }` — an accepted command, unchanged. The envelope carries `commandId` and `sender`. |
| `checkpoint` | `{ checkpointId, throughSequence, summary, data?, sourceDigest? }` — a restoration point (see [Checkpoints](#checkpoints)). |
| `setScene` | `{ sceneId, html, title?, initialState?, view?, csp?, fileAccess?, turnId? }` or `{ sceneId, entry, files, title?, initialState?, view?, csp?, fileAccess?, turnId? }` — install a scene (see [Scenes](#scenes)). |
| `custom` | `{ sceneId, name, data, turnId? }` — durable scene output. Scene input is instead nested in `echoCommand.command`. |
| `setSceneView` | `{ sceneId, view, turnId? }` — ask clients to show the matching installation (`scene`) or the conversation (`chat`) (see [Scene view](#scene-view)). |
| `removeScene` | `{ sceneId, turnId? }` — remove the matching installation without cancelling active work. |
| `fileAdded` | `{ path, sha256, size, mimeType }` — announce one version of a session file (see [File events](#file-events)). |
| `fileRemoved` | `{ path }` — remove a session file (see [File events](#file-events)). |
| `turnStart` | `{ turnId }` |
| `turnEnd` | `{ turnId, stopReason, usage?, error?, artifacts? }`. `stopReason` ∈ `endTurn`, `maxTokens`, `cancelled`, `declined`, `error`, `refusal`, `blocked`, `skipped` (an open vocabulary; `blocked`: see [Blocks](#blocks); `skipped`: see [Scheduled turns](#scheduled-turns)). `usage` is `{ inputTokens?, outputTokens? }`. `error` is `ErrorInfo`: `{ code, message, recoverable?, details? }`. `artifacts` is `[{ name?, description?, content[] }]` — the explicit return value for automation. |
| `messageStart` | `{ turnId, messageId }` |
| `messageEnd` | `{ turnId, messageId, content[] }` — canonical final content. |
| `thinkingEnd` | `{ turnId, messageId, text }` — the message's complete reasoning trace, verbatim: the concatenation of its `thinkingDelta` text. Emitted at most once per message, immediately before that message's `messageEnd`, and only when the message had reasoning. Recorded for audit; never replayed to the model. |
| `toolCall` | `{ turnId, toolCallId, toolName, status, title?, input?, output?, content[]?, isError? }` — one event per status transition. `status` ∈ `pending`, `inProgress`, `completed`, `failed`, `cancelled` (an open vocabulary). `input` and `output` are JSON objects. A call can also be blocked (see [Blocks](#blocks)). |
| `request` | Elicitation: `{ turnId, kind, payload? }` + envelope `correlationId` (see [Requests and responses](#requests-and-responses)). |
| `blocked` | `{ blockId, kind, turnId?, toolCallId?, toolName?, payload? }` — the agent waits for something outside the conversation (see [Blocks](#blocks)). |
| `unblocked` | `{ blockId, kind, outcome, toolCallId?, toolName?, result? }` — an open block closed. `result` is `{ output?, content[]?, isError? }` (see [Blocks](#blocks)). |
| `notice` | `{ kind, level, message, details? }` — the extensible catch-all. `level` ∈ `info`, `warning`, `error`. Consumers ignore unknown kinds. |
| `errorEvent` | `{ code, message, recoverable?, turnId?, details? }` — an in-stream error. `turnId` names the turn it belongs to, if any; `details` is a JSON object. |

Transient (never sequenced):

| Type | Notes |
| --- | --- |
| `textDelta` | `{ turnId, messageId, contentIndex, text }` — append in arrival order. |
| `thinkingDelta` | `{ turnId, messageId, text }` — rendering progression of the reasoning; its concatenation is the message's `thinkingEnd.text`. |
| `catchUp` | Subscription-local snapshot of in-progress message buffers: `{ turnId, messages: [{ messageId, contentIndex, text }] }`. |

### Durable vs transient

- Durable events are sequenced, retained, and replayed; they are the
  hydration payload and the only events state reconstruction may depend
  on.
- Transient events carry no `sequence`, exist only on the live stream,
  cannot be resume targets, and any store or relay MAY drop them. Stores
  MAY retain them (analytics) but nothing may depend on them.
- **Losslessness.** Terminal events MUST carry complete content:
  `messageEnd.content` is canonical, and terminal `toolCall` events carry
  final `input`/`output`, such that prompt echoes + final messages + tool
  results alone suffice to rebuild agent context (see
  [Transcript projection](#transcript-projection)). Interleaving order MUST be
  recoverable from durable events alone. Checkable invariant: assembling the
  transcript from durables only and from the full delta stream MUST agree.
  The same rule covers reasoning: `thinkingEnd.text` MUST equal the
  concatenation of the message's `thinkingDelta` text. Reasoning is
  recorded, not replayed — it is never part of the rebuilt agent context —
  so a relay MAY omit `thinkingEnd` from an events-mode hydration seed, and
  an agent MUST NOT depend on its presence there.

### Canonical JSON and command identity

An engine identifies a command by a digest of its payload. Because an
events-mode engine rebuilds its acknowledgement table from the log, and
another implementation can be the one that rebuilds it, every engine MUST
compute the digest the same way.

**Canonical JSON.** The canonical encoding of a JSON value is:

1. `null`, `true`, `false` as themselves.
2. A number as ECMAScript `JSON.stringify` spells it: the shortest
   round-trip form, with `-0` encoded as `0`. Only finite numbers are valid.
3. A string as ECMAScript `JSON.stringify` encodes it. The string MUST be
   well-formed Unicode: a lone UTF-16 surrogate, in a value or in a key, is
   rejected, not replaced.
4. An array as `[`, its items in order separated by `,`, then `]`.
5. An object as `{`, its members sorted by key in ascending order of UTF-16
   code units, each as `key:value` with the key encoded as a string,
   separated by `,`, then `}`. Keys that look like numbers sort as strings
   too. An absent member is not emitted; a `null` member is.
6. No whitespace anywhere outside strings.

A value that is not JSON (a non-finite number, an undefined member, a
non-plain object) is rejected.

**Digest.** A canonical digest is `sha256:` followed by the 64 lowercase
hexadecimal digits of SHA-256 over the UTF-8 bytes of the canonical
encoding.

**Command digest.** The command digest is the canonical digest of the
command `payload`, extension fields included. `commandId`, `expiresAt`,
`sender`, every other envelope or transport field, and the `echoCommand`
wrapper are not part of it. Two payloads that differ only in key order
therefore have the same digest. An implementation MUST reproduce every
case in the [canonical JSON vectors](#conformance-vectors) before it uses
its digest for retries.

### Idempotency

The idempotency key is `(sessionId, commandId)` for the session's
lifetime — **including across hydration** — or, when the agent applies the
ID floor, until a checkpoint covers the command.

1. On first receipt the server records the command digest and the
   resulting acknowledgement before exposing side effects.
2. An identical duplicate (same digest) returns the recorded
   acknowledgement (`200`) with no additional side effects.
3. The same `commandId` with a different digest → `409
   idempotency-conflict`, with no side effects.
4. A client that loses an acknowledgement or hits an indeterminate
   transport failure retries with the SAME `commandId`, never a new one.

Input echoes carry the originating `commandId` on their envelope, so an
events-mode server MUST rebuild the acknowledgement table during `PUT`
hydration: from the selected checkpoint's state and the echoes after it, or,
without a checkpoint, from the echoes of the full log. The digest covers the
nested echoed command; the acknowledgement names the echo's sequence. A
retry after a crash therefore returns the original acknowledgement. A
harness that cannot restore checkpoint state MUST fail the hydration or
report an explicit full-history fallback; it MUST NOT silently discard the
acknowledgement table.

`CommandAck` is `{ "commandId": "…", "sequence": 17 }`, where `sequence` is
the sequence of the input echo. Acceptance of a prompt commits the server to
exactly one `turnStart` and one terminal `turnEnd`.

**Deadlines.** A command MAY include `expiresAt`, an RFC 3339 acceptance
deadline. The server MUST first replay an already accepted command. It MUST
refuse a command that arrives for the first time after the deadline with
`409 command-expired`. A client can therefore treat `command-not-found` as
authoritative after its own deadline: a delayed first delivery can no
longer become accepted. With the ID floor, `command-expired` and
`command-not-found` for a command that a checkpoint covers do NOT prove that
the command never ran. A client that must know reads the log for an input
echo with that `commandId`.

**Command status.** `GET /sessions/{id}/commands/{commandId}` returns the
recorded `CommandAck` for an accepted command. It returns
`404 command-not-found` when the session exists but that ID has not been
accepted. This read has no side effects. Unlike the session segment, the
`{commandId}` segment is percent-decoded; a segment that does not decode to
UTF-8 names no command a client could have sent, so it gets
`404 command-not-found` too, after the session and method checks. Nothing
lives below `/sessions/{id}/events`: any segment there is an unknown path.

**Ordering.** Concurrent command submissions have no caller-visible
ordering guarantee: a client that requires prompt/cancel ordering MUST wait
for the first command's acknowledgement before sending the second.

**Durability invariant.** Every acknowledged command MUST appear in any log
used to rehydrate its session. When the recovery source is not the process
that acknowledged (for example a host storing the log on behalf of
disposable agents), the acknowledgement MUST NOT be returned until the input
echo has crossed that store's durability barrier: write-ahead, then
acknowledge. The same bar applies to relaying durable events generally: an
intermediary whose store is the recovery source SHOULD persist a durable
event before delivering it downstream, so nothing a client has consumed can
be absent after revival. Transient events are exempt; they are not recovery
state.

### Errors

Every non-2xx response body is
`{ "error": { "code": "…", "message": "…", "serverTime"?, "idFloor"? } }`.
One exception: a `304` to a conditional `GET` of the card is not an error
and has no body (see [Caching the card](#caching-the-card)).
`serverTime` and `idFloor` (RFC 3339) are set only on the ID refusals of
[The ID floor](#the-id-floor). `message` is for humans; clients branch on the
HTTP status and `code`.

| HTTP | `code` | When |
| --- | --- | --- |
| 400 | `invalid-command` | Malformed command envelope or payload: not JSON, missing or empty `commandId`, unknown command type, empty `content`, a [content block](#content-blocks) rule broken (a `resource` block whose `files:` reference does not resolve included), a used or out-of-range `turnId`, a malformed `expiresAt`, malformed Unicode, a scene limit broken, a custom command to a harness without a custom handler, an `image` block in a command (see [Content blocks](#content-blocks)), a file command to an agent without files, or a file command whose path or `sha256` breaks [its rule](#file-commands). |
| 400 | `invalid-request` | Any other malformed request: a session body that is not JSON or does not match its schema, a malformed `lastSequence`, a malformed cursor, a malformed file `sha256` query, a malformed or repeated upload `name` (see [File routes](#file-routes)), or an unknown query parameter on a file route. |
| 401 | `unauthenticated` | Missing or invalid credentials; the `WWW-Authenticate` header carries the challenge that tells which (see [Authentication](#authentication)). |
| 403 | `permission-denied` | Authenticated but not allowed. When the token lacks a scope, the `WWW-Authenticate` header says which (see [Challenges](#challenges)). |
| 404 | `session-not-found` | Unknown or closed session, a session bound to another subject, or a session ID that breaks the [session ID](#sessions) rule (non-leaking). |
| 404 | `command-not-found` | The session exists but did not accept that command ID. |
| 404 | `file-not-found` | The session exists but never announced that file path, or that version of it. |
| 404 | `invalid-request` | Unknown path under the protocol root. |
| 405 | `invalid-request` | Known path, wrong method. |
| 409 | `upload-not-found` | `addFile` names a path and `sha256` that are not a [pending upload](#file-routes) of this session. |
| 409 | `file-missing` | `removeFile` names a path with no current file. |
| 409 | `command-expired` | First receipt was after the command's acceptance deadline, or the command ID is at or below the ID floor. |
| 409 | `turn-in-progress` | A `prompt` or `custom` command while a turn is active. |
| 409 | `turn-not-active` | `steer`/`cancel` with no matching active turn. |
| 409 | `unknown-correlation` | `respond` with no pending request. |
| 409 | `unknown-block` | `recheck` that names no open block of this session. |
| 409 | `scene-not-active` | Custom input/output, a view change, or removal targets a stale scene, or a rejection names an installation never offered in this session. |
| 409 | `idempotency-conflict` | `commandId` reuse with a different payload. |
| 409 | `cursor-out-of-range` | Subscribe cursor beyond H or below retention. |
| 409 | `hydration-insufficient` | The `PUT` or seeded `POST` cannot reconstruct the session. |
| 410 | `file-removed` | The file path, or that version of it, was announced and then removed, or its bytes are no longer kept. |
| 413 | `invalid-command` | A command body larger than `SCENE_EVENT_MAX_WIRE_BYTES` (2,097,152 bytes), or a scene command whose input echo would be larger than that. The server MUST refuse an oversize body before parsing it. |
| 413 | `invalid-request` | A session body (`POST /sessions`, `PUT /sessions/{id}`) larger than the server's bound. The bound is implementation-defined and MUST be at least `SCENE_STORED_EVENT_MAX_WIRE_BYTES` (15,204,352 bytes), because a hydration body carries a stored log (see [Scene limits](#scene-limits)). **Note:** the TypeScript SDK uses 128 MiB. |
| 413 | `file-too-large` | An upload larger than the endpoint's largest file (the card's `endpoint.files.maxFileBytes`, when present). |
| 413 | `file-quota-exceeded` | An upload, or an `addFile`, that would take the session's files over the endpoint's quota (see [File routes](#file-routes) and [File commands](#file-commands)). An upload also gets it when the session already holds the most pending uploads that the agent allows. |
| 416 | `invalid-request` | A file read whose `Range` the file cannot satisfy. |
| 503 | `unavailable` | The server cannot create or run the session now, for example because the host has no capacity to start the agent. Nothing was created or changed, and the same request may succeed later (see [Unavailable](#unavailable)). |

In-stream failures after acceptance use `errorEvent` (recoverable) or
`turnEnd` with `stopReason: "error"` + `error` (terminal). A turn-scoped
non-recoverable `errorEvent` MUST be followed by that turn's `turnEnd`;
`turnEnd` is authoritative.

Error `code` values (in refusal bodies, `ErrorInfo`, and `errorEvent`) are
stable machine-readable identifiers; this table is their registry for
refusals, and additions are additive.

#### Unavailable

`503 unavailable` is for a server that must start or wake the agent before
it can serve a request, for example a host that runs each session in a
sandbox. It applies to `POST /sessions` and `PUT /sessions/{id}`.

- The server MUST answer `unavailable` only when nothing was created or
  changed: no session was allocated, and an existing session's log and state
  are as they were. A server that cannot make that promise answers with a
  `5xx` status that has no `unavailable` code.
- The server SHOULD send a `Retry-After` header in delay-seconds
  (RFC 9110, section 10.2.3), the earliest time at which the same request
  may succeed. A client SHOULD also accept the HTTP-date form that RFC 9110
  allows.
- A client MUST NOT retry `POST /sessions` automatically on `unavailable`.
  A launch can be expensive for the host, and the host decides when to try
  again. The client reports the refusal, and repeats the request only when
  the user or its own host asks for it, no earlier than `Retry-After`.
- `PUT /sessions/{id}` is idempotent, so a client MAY retry it after
  `Retry-After`, within a bound that it chooses.

### Authentication

Authentication is transport-level: a request carries a session cookie (the
same-origin browser case) or an OAuth bearer token
(`Authorization: Bearer …`, RFC 6750). Credentials MUST NOT appear in
command or event payloads. Anonymous access is agent policy.

The rest of this section is for an agent that acts on a user's account at
its own service, for example a bank's agent that reads the user's balances.
The user signs in at an authorization server that the agent names, and the
client sends the token that it gets there. The flow is the one that the
Model Context Protocol uses for remote servers, so a client that connects
MCP servers can reuse it. The parties are:

| OAuth role | Portal party |
| --- | --- |
| Resource owner | The user |
| Client | The client (often a host) |
| Resource server | The agent, at its protocol root |
| Authorization server | Any server that the agent names |

This document does not define an authorization server or how it signs users
in. The client never learns the user's password at the service, and the
agent never relies on the client's word about who the user is.

#### Challenges

- The card MUST be readable without credentials when it carries `auth`, and
  SHOULD be readable without credentials otherwise; it is the discovery
  surface.
- Protected routes MUST answer missing credentials with `401` +
  `WWW-Authenticate: Bearer` and invalid or expired credentials with `401` +
  `WWW-Authenticate: Bearer error="invalid_token"`, so streaming clients
  can tell "sign in" from "refresh".
- An agent that publishes protected-resource metadata MUST add
  `resource_metadata="<url>"` to every `401` challenge (RFC 9728 §5.1). It
  MAY add `scope="…"`.
- A route that a valid token cannot use for want of a scope answers
  `403 permission-denied` with
  `WWW-Authenticate: Bearer error="insufficient_scope", scope="…"`
  (RFC 6750 §3.1), naming the scopes it needs. Inside a turn the agent asks
  instead (see [Sign-in during a turn](#sign-in-during-a-turn)).

```
WWW-Authenticate: Bearer resource_metadata="https://bank.example/.well-known/oauth-protected-resource/portal.v1", scope="accounts:read"
```

A challenge is the authority. The card's `endpoint.auth` lets a client
build its UI before its first request, and lets an index show that an agent
needs an account.

#### Protected-resource metadata

An agent that accepts user tokens MUST publish protected-resource metadata
(RFC 9728) for its protocol root, readable without credentials, at the URL
that RFC 9728 §3.1 forms: `/.well-known/oauth-protected-resource` inserted
between the host and the path. For the protocol root
`https://bank.example/portal.v1`, that is
`https://bank.example/.well-known/oauth-protected-resource/portal.v1`.

```json
{
  "resource": "https://bank.example/portal.v1",
  "authorization_servers": ["https://login.bank.example"],
  "scopes_supported": ["accounts:read", "payments:write"],
  "bearer_methods_supported": ["header"]
}
```

- `resource` MUST be the protocol root.
- `authorization_servers` MUST name at least one issuer.
- `scopes_supported` SHOULD list every scope that the agent's routes and
  requests use.

The `resourceMetadata` of the card's `oauth` method (see
[Sign-in methods](#sign-in-methods)) is the metadata's URL. It MUST be
`https://`, then a host (a DNS name or a bracketed IPv6 literal), an
optional `:port` of at most 65535, and a path that starts with `/`, in
visible ASCII (`%x21-7E`). For development, `http://` is allowed when the
host is exactly `localhost`, `127.0.0.1` or `[::1]`. The scheme and these
host names are matched as written, without case folding. A client treats a
card whose `oauth` method breaks these rules as it treats any malformed
card.

Before signing in, the client MUST compare the metadata's `resource`
with the agent's [protocol root](#protocol-root), character for character.
The root ends in `/portal.v1` with no trailing slash. The client MUST
refuse to sign in on a mismatch (RFC 9728 §3.3). The
client reads the metadata only from the card's `oauth` method or
from a challenge's `resource_metadata`, never from agent content.

#### Signing in

The client reads the authorization server metadata of the first issuer in
`authorization_servers`. An authorization server publishes it under RFC 8414
or OpenID Connect Discovery 1.0, so the client MUST try these URLs in order
and use the first that returns metadata, as the MCP authorization
specification does. `<origin>` is the issuer's scheme and authority, and
`<path>` is its path with one trailing `/` removed:

1. `<origin>/.well-known/oauth-authorization-server<path>` (RFC 8414 §3.1).
2. `<origin>/.well-known/openid-configuration<path>`.
3. `<origin><path>/.well-known/openid-configuration` (OpenID Connect
   Discovery 1.0 §4), only when `<path>` is not empty.

The metadata's `issuer` MUST equal the issuer character for character, and
the client MUST NOT use metadata whose `issuer` differs (RFC 8414 §3.3).
The client then runs the authorization code flow with PKCE (`S256`) under
OAuth 2.1 and the OAuth security best current practice (RFC 9700).

The client needs a client ID at that authorization server. Which ways the
server accepts is its policy. A client SHOULD support client ID metadata
documents and MAY support the others. It picks the first of these that
applies:

1. A client ID that it was issued for this authorization server.
2. A client ID metadata document: the `client_id` is an HTTPS URL that
   serves the client's metadata. Only when the server's metadata sets
   `client_id_metadata_document_supported`.
3. Dynamic client registration (RFC 7591). Only when the server's metadata
   has a `registration_endpoint`.
4. Otherwise, the client asks the user for a client ID, or says that it
   cannot sign in to this agent.

The client MUST send `resource` (RFC 8707) with the protocol root on the
authorization request, the token request, and every refresh. A client that
keeps the user signed in between conversations, for example to run
`trigger` turns, asks for `offline_access` where the server supports it.

#### Tokens

- An agent MUST refuse a token whose audience is not its protocol root, with
  `401` and `error="invalid_token"`. A token for one agent then cannot be
  replayed to another.
- An authorization server SHOULD issue a token only for the resource that
  the client requested, with that resource as its audience, and SHOULD
  refuse a resource it does not know. A server that sets the audience in
  some other way MUST be set up to give the same result. Each agent is its
  own resource; agents do not share one.
- An agent MUST NOT pass a client's token on to another service. To call
  its service's other APIs, it gets its own token for them (for example by
  token exchange, RFC 8693).
- Every route authorizes the token that it was sent with: `POST /sessions`,
  each command, each subscribe, and each `PUT`. Nothing in a log, a
  `sender`, or `clientInfo` adds authority.
- An agent MUST check the token when a stream opens. It MAY end the stream
  when that token expires, and SHOULD end it when the grant is revoked. The
  client refreshes and subscribes again from its cursor, which
  [replay](#subscription-and-replay) makes lossless.

#### Sessions and subjects

- An agent that keeps session records binds each session to the subject of
  the first token used on it. After that, a token for another subject gets
  `404 session-not-found`, and a request without a token gets `401`.
- A session that began without a token MAY be bound later, by the first
  token used on it. A bound session keeps its subject for life: it is never
  unbound or moved to another subject.
- A fork (a seeded `POST`) is authorized by the caller's token, like any
  session creation. The seed proves nothing (see
  [Security considerations](#security-considerations)).
- An agent in `events` mode that keeps no session record acts only on the
  token's account, whatever the supplied log says. An agent that needs a
  stronger binding uses `hydration: "none"`.

#### Sign-in during a turn

A turn can need a grant that the session does not have: an anonymous user
asks for a balance, or a signed-in user with `accounts:read` asks for a
payment. The turn cannot answer with `401`. The agent sends a `request`
event of kind `authorization` instead:

```json
{
  "type": "request",
  "turnId": "t3",
  "kind": "authorization",
  "payload": {
    "scope": "accounts:read payments:write",
    "reason": "To send this payment from your account."
  }
}
```

- `scope` is REQUIRED: the scopes that the agent needs from now on, those
  the session already has included, as an OAuth scope string (RFC 6749 §3.3:
  scope tokens separated by single spaces).
- `reason` is optional text for the user. A client shows it as the agent's
  words, never as its own.
- The client signs in from the agent's protected-resource metadata, as
  [Signing in](#signing-in) says. It MUST NOT take a URL from the payload or
  from any other agent content, and it MUST open the sign-in page in its own
  chrome, never inside a snippet or a scene.
- When the user signs in, the client sends `respond` with
  `decision: "authorized"`, and that command carries the new token. The
  agent checks the token as on any route (including the subject binding)
  and uses it for the rest of the session.
- When the user cancels, or sign-in fails, the client sends
  `decision: "decline"`. The agent continues the turn without the grant.
- An agent MUST NOT send an `authorization` request unless its card has
  `auth`. A client that does not sign users in declines the request, as for
  any kind it does not support.

#### What the user sees

- A client shows that a session is signed in, and as whom, from what the
  authorization server returned (for example the OpenID Connect `email`
  claim), never from what the agent says.
- A client lets the user sign out of an agent, and revokes the token
  (RFC 7009) where the authorization server supports it.

**Note:** RFC 9728 lets x402 payment and sender-constrained tokens (DPoP,
mutual TLS) extend the same challenge surface. Neither is defined here.

### Extensibility

- New command/event payload types, card fields, and envelope fields are
  additive. Consumers ignore what they don't know (payload types as no-ops,
  unknown fields silently).
- `notice.kind`, `request.kind`, `sender.kind`, `stopReason`, `toolCall`
  `status`, the card's `agent.features`, and the `type` of a sign-in method
  are open vocabularies. A kind graduates
  to a first-class payload type only once a UI demands it.
- The protocol version is carried in the URL path segment (`portal.v1`),
  never only in a document: a client must not need to parse the card to
  learn how to parse the card.

## Sessions

`SessionState`:

```json
{ "sessionId": "s1", "hydration": "events", "lastSequence": 42, "isStreaming": false, "title": "…", "createdAt": "…" }
```

`lastSequence` is the high-water mark of the durable log; `title` and
`createdAt` are optional.

- **Session IDs.** A `sessionId` is 1 to 128 characters from
  `A`–`Z`, `a`–`z`, `0`–`9`, `-`, `.`, `_` and `~`, and its first character
  is a letter or a digit. An agent MUST allocate only such IDs, and a client
  puts one in a route path unchanged. A server MUST answer a session route
  whose `{id}` segment holds any other character, `%` included, with
  `404 session-not-found`, and MUST NOT percent-decode the segment. So every
  component on the path (a proxy, a token check in front of the agent, the
  agent) reads one ID from the same bytes.

- `POST /sessions` allocates a stable `sessionId`, `lastSequence: 0`. With
  a seed log (`{ events, lastSequence? }`) it instead **forks**: the new
  identity adopts the provided history (envelope `sessionId`s are
  rewritten; sequences are preserved, so sibling forks share identical
  sequences over their common prefix; the counter is adopted as described
  under [Hydration](#hydration)). `hydration: "none"` agents refuse seeded
  creation with `409 hydration-insufficient` rather than silently dropping
  history.
- `DELETE /sessions/{id}` is idempotent: closing a closed or unknown
  session succeeds with `204`. After close, other routes on the session
  return `404 session-not-found`.
- **Turn lifecycle.** At most one active turn per session. `isStreaming`
  MUST be true exactly while a turn is active. An accepted prompt MUST
  produce exactly one `turnStart` and exactly one terminal `turnEnd` with
  the same `turnId`, including on cancel and error. No turn-scoped event may
  precede its `turnStart` or follow its `turnEnd`.
- **Message lifecycle.** Every `messageStart` has exactly one `messageEnd`
  before `turnEnd`; `messageId` is unique within the session; deltas for
  the same `(messageId, contentIndex)` concatenate in arrival order and
  are superseded by `messageEnd.content`.
- **Tool calls.** The first event for a `toolCallId` MUST be `pending` and
  include `toolName` and complete `input`. Subsequent events are upserts;
  identity fields MUST NOT change; terminal statuses (`completed`,
  `failed`, `cancelled`) MUST NOT transition again, and every tool call MUST
  reach a terminal status before `turnEnd`, unless a `blocked` event names
  it first: a blocked call has no later `toolCall` event, and its block's
  `unblocked` event closes it (see [Blocks](#blocks)).

## Subscription and replay

`GET /sessions/{id}/events` with an optional cursor: the `Last-Event-ID`
header (native `EventSource` reconnect) or `?after=<sequence>`; the header
wins when both are present.

Normative algorithm (H = session high-water mark, F = lowest retained
sequence, C = cursor):

1. Resolve and authorize the session, else `404` / `401` / `403`.
2. Atomically capture H and attach the subscriber for events after H.
3. C ABSENT (fresh): emit an un-sequenced `sessionState` snapshot
   (`lastSequence: H`), then live events from H+1. History is NOT
   replayed — the client (or its host) holds the log.
4. C PRESENT — including an EXPLICIT `0`, which means "resume from before
   the first event" and replays the whole retained log (this is how a
   relay that persists the log elsewhere asks for everything; the
   explicit-vs-absent split mirrors the `events: []` ensure-exists form
   on `PUT`): if C > H, or C+1 < F, fail with `409 cursor-out-of-range`
   before any stream output — never silently skip history. Else replay
   retained durable events C+1…H in order, then live from H+1.
5. If a turn is active at attach time, emit an un-sequenced `catchUp`
   snapshot of in-progress message buffers after step 3/4's replay, then
   continue live. This is what makes transient deltas safely
   unreplayable.
6. The replay-to-live handoff MUST be atomic: an event committed during
   replay is delivered exactly once, in order.

Delivery guarantees (durable events): contiguous, strictly increasing
sequences per session, never reused; at-least-once across reconnects;
clients MUST ignore durable events with `sequence <= persistedCursor`.
Transient events sit outside all of these guarantees. Retention duration
(how far back F may fall) is implementation-defined and SHOULD be
documented by the server; a server MUST fail a stale cursor with
`cursor-out-of-range` rather than silently skipping history.

A server MAY end a subscription at any time, for example one whose reader
has fallen too far behind to hold its unread events. The client
resubscribes with its cursor and gets the gap replayed, as after any
disconnect.

**SSE binding.** One SSE event per protocol event; `data:` is the event
JSON; durable events set `id:` to the sequence; transient events and
snapshots are id-less (per the SSE spec, id-less events do not advance
`Last-Event-ID`). `retry:` is the server's reconnect-delay hint; servers
SHOULD emit it immediately on attach, so every subscription — including a
cursor-resume with nothing to replay — delivers a first frame the client
can treat as an attach acknowledgment before sending commands. Servers
SHOULD also emit periodic SSE comment heartbeats (e.g. `: hb` every few
seconds) so idle-timeout middleboxes and host defaults do not sever quiet
streams mid-turn; comments are invisible to SSE parsers and advance no
cursor, so heartbeats are behaviorally free.

**Compression.** A server SHOULD gzip the event stream when the client sends
`Accept-Encoding: gzip`, and MUST then flush the compressor after each
event, so that compression adds no delivery delay (a buffering compressor
holds small events back). The stream response SHOULD carry
`Cache-Control: no-transform`. A reverse proxy in front of an agent MUST NOT
buffer the stream; one that compresses it MUST flush per event too.

**Terminology note** — three similarly named things, kept distinct:

- The **attach marker**: the un-sequenced `sessionState` event a fresh
  subscription starts with. A ~100-byte "here's where the log stands"
  pointer, not state.
- The **catch-up**: the un-sequenced `catchUp` event carrying in-progress
  message buffers on mid-turn attach. Rendering recovery, not state.
- Neither is hydration. Hydration is events-replay via
  `PUT /sessions/{id}`. A durable checkpoint can restore execution without
  reducing delivery of the complete log.

## Hydration

**Hydration** is how a client makes a session exist in the agent, in a
given state, under a given ID: `PUT /sessions/{id}`. What a `PUT` may carry
depends on the card's `endpoint.sessions.hydration` mode:

- **`none`**: the agent retains session state. `PUT /sessions/{id}` with no
  body (or `{}`) reattaches and returns the current `SessionState`; an
  unknown session → `404`.
- **`events`**: the agent reconstructs state purely from the replayed log.
  `PUT /sessions/{id}` with `{ "events": [ … ], "lastSequence"?: n }` — the
  ordered durable log, input echoes included — makes the session exist in
  that state (`PUT` is idempotent). The server adopts
  `max(lastSequence, <last event's sequence>)` as its counter; every later
  event sequences from there. A seed MAY omit durable events that are never
  part of the rebuilt context — exactly `thinkingEnd` today — and a caller
  that omits any event MUST send `lastSequence` equal to the highest
  sequence it holds, so the counter can never fall behind the log the
  caller keeps. A `lastSequence` at or below the last event's sequence
  changes nothing; a malformed one is `400 invalid-request`. If the payload
  is insufficient for reconstruction the server MUST fail with
  `409 hydration-insufficient` and MUST NOT silently start a fresh session
  under the old ID.
- **`events`, explicitly empty log**: `PUT /sessions/{id}` with
  `{ "events": [] }` — the empty array PRESENT, as opposed to absent — is
  "ensure this session exists": if the server holds the session it
  reattaches (state untouched — never truncation), otherwise it creates
  the session fresh under the caller's ID with empty history. This is what
  lets a hosting proxy create an upstream session under its own canonical
  ID instead of adopting a server-minted one. An ABSENT `events` field
  remains plain reattach and still fails `409 hydration-insufficient` for
  a session the server no longer holds.

Rules:

- The acknowledgement is a receipt, not the payload: a client persisting
  the log for hydration has durably received a command only when its
  **echo** arrives on the event stream. An acknowledgement whose echo was
  never delivered names a sequence the client must still obtain
  (resubscribe from the prior cursor) before its log is hydration-complete.
- An events-mode agent MUST NOT depend on state outside the event log to
  continue a session (harness-internal state and filesystem do not survive
  revival): every turn is potentially freshly hydrated. The one exception is
  the bytes of [session files](#files), which the log names but does not
  hold. A `fileAdded` in a hydrated log does not make bytes readable (see
  [File events](#file-events)).
- Replayed history carries the **caller's** authority, not the agent's.
  Agents treat hydrated content as claims by the caller.

### Opening greeting

An agent MAY speak first. When a session is created fresh — `POST /sessions`
without a seed, or a `PUT` with an explicitly empty log that creates the
session — such an agent starts one turn at once from its own **opening
prompt** (the TypeScript SDK calls it `openingPrompt`):

- The opening turn's `turnId` and its command's `commandId` MUST both be
  `opening`.
- Its prompt echo MUST carry `sender: { kind: "system", handle: "runtime" }`,
  so clients do not show the prompt as the user's words (see
  [Senders](#senders)).
- It goes through ordinary prompt admission: one echo, one `turnStart`, one
  `turnEnd`, and an entry in the acknowledgement table.
- A seeded create, an adoption of non-empty history, and a reattach never
  open.

A host MAY set `suppressOpening: true` on a hydration request to disable the
greeting for the creation that the request causes. The server MUST NOT start
an opening turn for that creation. The flag does not cancel a running turn,
change a held session, or affect adoption of non-empty history. Absent or
`false` keeps the agent's default behavior. Hosts that dispatch a trigger as
the first input SHOULD persist this choice at launch and supply it on every
cold ensure, including retries and revival.

### Adoption

Both `PUT` hydration and seeded creation **adopt** a log; `PUT` preserves
identity (resume), `POST` mints a new one (fork). Adoption is **total** over
valid logs — any strictly increasing durable log is acceptable, including
one that ends mid-turn — because the events→context mapping is total:
every prefix denotes a valid model context (a log ending after a tool
result is exactly what the next model round consumes; see
[Transcript projection](#transcript-projection)).

An adopted open turn is resolved by **rolling forward**, never truncating
(truncation would un-acknowledge acknowledged commands, violating the
durability invariant) and never fabricating a `turnEnd`:

- Dangling non-terminal tool calls are resolved by harness policy:
  re-execute (the input is in the log) or emit a `failed` terminal and let
  the model react. Unclosed messages close with what the log holds —
  streamed content that never reached `messageEnd` was transient and never
  became a fact.
- The open turn then **resumes** under its original `turnId`: no second
  `turnStart`, and the eventual `turnEnd` comes from real execution.
- Every resolution and resumption event is an ordinary durable event —
  sequenced after the adopted counter (which a seed's `lastSequence` may
  place beyond its last event), broadcast, persisted — so client logs
  capture the recovery exactly like any other history.

The harness contract in one sentence: an events-mode harness MUST be
prepared to begin execution from any valid log, including mid-turn; how it
resolves incomplete work is policy, but every resolution MUST be expressed
as ordinary emitted events.

## Checkpoints

A `checkpoint` is a durable restoration point. It lets an engine restart a
session from a summary and harness state instead of from the whole log. The
complete log stays available for history.

**Fields.**

- `checkpointId` is a non-empty string, unique within the session, in a
  namespace separate from command IDs.
- `throughSequence` is a positive integer strictly less than the checkpoint
  event's own `sequence`. The checkpoint covers every event at or before it.
- `summary` is readable historical context: the text a model reads in place
  of the covered events. It MUST NOT be blank (made only of Unicode
  `White_Space` characters and U+FEFF) and MUST be at most 65,536 bytes.
- `data` is optional opaque harness-owned state, at most 1,048,576 bytes.
  An absent `data` and an empty `data` are distinct. It has no
  protocol-defined internal schema.
- `sourceDigest` is optional, engine-owned, and opaque: a non-empty string of
  at most 1,024 bytes (see [Cut seeds](#cut-seeds)).

`checkpointId`, `summary`, `data`, and `sourceDigest` MUST be well-formed
Unicode and MUST NOT contain U+0000. A lone surrogate has no UTF-8 encoding,
so no conforming receiver can hold such a string as sent; U+0000 is refused
by common JSON stores, and a log has to survive storage by any relay (see
the durability invariant in [Idempotency](#idempotency)). Receivers MUST
preserve decoded strings exactly, including whitespace and embedded JSON
key order.

**Writing a checkpoint.**

- Each new checkpoint advances coverage, and its summary includes the prior
  summary and the newly retired context.
- The engine that appends a checkpoint MUST verify that the boundary exists
  and that the captured source content and harness state still agree.
- An engine treats an append that repeats an existing `checkpointId` with
  identical coverage, summary, and `data` as a retry and returns the
  original event; a reuse with any difference MUST fail.
- Only the summary is model-written. The harness captures `data` at the
  same boundary. `data` MUST NOT be sent to a summarizer or shown in
  ordinary conversation rendering. It is visible to authorized stream
  readers and is not a secret store.

**Restoring.**

- An engine restores the newest usable checkpoint, then applies the events
  after `throughSequence`, including events before the checkpoint's own
  sequence. Checkpoint records are not execution inputs. Normal restoration
  does not replay the covered prefix to reconstruct execution state.
- A harness validates its own `data` and fails explicitly on unsupported
  state, or reports a configured fallback. Summary-only restoration is
  allowed when the harness can preserve its required behavior without
  `data`.
- Forks MUST invalidate checkpoints whose covered source changed. Reusing
  `data` in a fork also requires the harness's approval.
- An events-mode agent that does not implement checkpoint restore MUST
  answer `409 hydration-insufficient` on adoption of any log that contains a
  checkpoint.

## Cut seeds

A full seed sends every event a session ever had, so the cost of a resume
grows with the session. A **cut seed** sends only what the newest checkpoint
does not cover.

**`sourceDigest`.** An optional string the engine writes when it appends a
checkpoint. Its value is the engine's own: the protocol carries it and never
computes or checks it. Its presence says that the engine can restore from
this checkpoint without the covered prefix. What it binds, and what an
engine checks on restore, is the engine's choice. Callers copy it unchanged.
A checkpoint without it can be restored only from a full seed.

**Note:** the TypeScript SDK binds `sourceDigest` to a hash chain over a
window of the source log; its README describes the rule.

**The request.** `PUT /sessions/{id}` with `coveredPrefix: "omitted"` sends
`events` that start after the newest checkpoint's `throughSequence`, with
that checkpoint included. `lastSequence` says where the caller's log ends.

1. An agent accepts a cut seed only when its card sets
   `endpoint.sessions.cutSeeds: true`.
   Otherwise it answers `409 hydration-insufficient`, and the caller sends
   the full log.
2. The newest checkpoint in the seed MUST have `sourceDigest`, and every
   event in the seed MUST be after its `throughSequence`. Otherwise `409
   hydration-insufficient`.
3. The engine restores from the checkpoint. It does not check the boundary
   event, which the seed does not hold; the engine that captured the
   checkpoint checked it.
4. Everything the engine builds from the covered prefix comes from its
   checkpoint state: the ID floor, the current scene, the session file
   versions that a later reference can resolve to (see
   [Resolution](#resolution)), and the covered
   rejections whose notifications had not finished, which it delivers again.
   Checks of the seed's scene history start from that state.
5. There is no full-history fallback for a cut seed. A restore that fails
   answers `409`, and the caller sends the full log.

The trust argument: the caller that leaves the prefix out is the caller that
holds the log, and replayed history carries the caller's authority (see
[Hydration](#hydration)). Whatever the engine binds with `sourceDigest` is
between the engine and its own data.

## Time-ordered IDs

`commandId`, `turnId`, and `sceneId` SHOULD be UUIDv7s (RFC 9562): a 48-bit
Unix millisecond timestamp followed by random bits, in canonical lowercase
hyphenated form. A derived ID MAY wrap one, for example `scene-<uuid>` or
`turn-cap-<turnId>`; its timestamp is that of the **last** canonical UUIDv7 it
contains. A generator still makes every ID unique for the session's lifetime;
the timestamp is how it does so without a shared counter. `messageId`,
`toolCallId`, and `correlationId` SHOULD follow the same format. An ID with no
UUIDv7 (a UUIDv4, or a fixed name such as the opening turn's `opening`) has no
timestamp.

The timestamp lets an engine bound the state it keeps for uniqueness and
idempotency.

**Note:** the TypeScript SDK generates these IDs (`newTurnId`,
`newCommandId`, `newSceneId`) and reads their time (`idTimestampMs`).

### The ID floor

An agent whose card sets `endpoint.sessions.timeOrderedIds: true` applies
the **ID floor**. The
floor of a session is the highest ID timestamp, in Unix milliseconds, of the
command, turn, and scene IDs that its newest checkpoint covers. A checkpoint
that covers any ID sets the floor to at least 1. A session with no checkpoint
has floor 0.

1. A checkpoint does not carry the IDs or command records it covers. The
   engine forgets them when it accepts the checkpoint, live, and does not
   restore them on adoption. Its checkpoint state has a constant size.
2. The idempotency lookup runs first. Then the engine refuses a **first
   receipt** at or below the floor:
   - a `commandId` → `409 command-expired`. It may be a retry of a command
     that the checkpoint covers, so it never runs a second time;
   - a `prompt` or `custom` `turnId` → `400 invalid-command`;
   - a `setScene` `sceneId` from the agent's own scene output → refused as a
     reused installation ID. An engine SHOULD stamp the scene IDs it makes
     after the floor, so a client with a faster clock cannot make them look
     covered.

   A refusal of a `commandId` or `turnId` carries `serverTime` and `idFloor`
   (both RFC 3339) in the error body. A writer that made the ID itself makes a
   new one, stamped at its clock corrected by `serverTime` and after
   `idFloor`, and sends once more. It never replaces an ID that its caller
   chose: that refusal may be a retry of a covered command, which must not
   run twice.
3. An ID with no timestamp counts as below every floor above 0.
4. The engine refuses a first receipt of an ID stamped later than its own
   clock plus a tolerance with `400 invalid-command` and `serverTime`
   (RFC 3339) in the error body. The tolerance is implementation-defined;
   the TypeScript SDK uses 10 minutes. Without this rule one writer with a fast clock
   would raise the floor past the IDs of every correct writer. A writer that
   gets `serverTime` corrects its clock offset and generates a new ID.
5. The rules apply to the first receipt of an ID only. Events that reuse an
   accepted ID, for example the `turnEnd` of a long turn, are not checked.
   Commands that the engine injects itself (an opening prompt, an approval
   continuation) are not checked either.
6. A `sceneRejected` that names a scene ID at or below the floor counts as
   offered: the installation may be one the checkpoint covers.
7. `GET /sessions/{id}/commands/{commandId}` for an unknown ID at or below the
   floor answers `409 command-expired`, with `serverTime` and `idFloor`, not
   `404 command-not-found`: the engine no longer knows whether a checkpoint
   covered it, so the caller must not read the answer as "never accepted".

A client of such an agent MUST generate time-ordered IDs, and SHOULD do so
for any agent.

## Files

A session can hold **files**: uploads from the user and outputs from the
agent, such as a PDF, an image, or a video. A file is a path in the session.
Its bytes are kept outside the log, in the session's file store, and the log
holds only the facts about them: one `fileAdded` event for each version and
one `fileRemoved` event for each removal. Content names a file with a
`files:` reference, so one file can show in a message, in an attachment, and
in a scene without its bytes in the log.

Files are an optional level. An agent that has them sets `endpoint.files`
on its card (see [Agent card](#agent-card)):

```json
{ "endpoint": { "sessions": { "hydration": "events" }, "files": { "maxFileBytes": 1073741824 } } }
```

- `maxFileBytes`, when present, is the largest file, in bytes, that the
  agent accepts as an upload.
- The agent also has a **quota**: the largest sum, in bytes, of the sizes of
  the session's current files and its pending uploads that an upload or an
  `addFile` can make (see [File routes](#file-routes) and
  [File commands](#file-commands)). The agent's own files count toward the
  sum, but the sum does not refuse them. The quota is not on the card: it
  depends on what the session already holds, so a static number cannot tell
  a client whether the next upload fits. `413 file-quota-exceeded` is the
  authority.

When the card has no `endpoint.files`, the agent has no files. A client MUST NOT
send it a file command, a request to a file route, or a `resource` block
with a `files:` URI. Such an agent refuses a file command, and a command
with such a block (its reference cannot resolve), with
`400 invalid-command`, and answers a file route with `404 invalid-request`.
Text that holds `files:` is only text to it. A client SHOULD NOT write a
`files:` reference into a prompt for such an agent, but it sends the text
that a user types as it is.

The rest of this section applies to an agent with files. The file routes
are the agent's, like every other route. A host that fronts an agent MAY
serve them itself from a store that holds the same files.

**A host that serves the upload route.** Then the agent does not see the
upload, but it still decides each `addFile` (see
[File commands](#file-commands)). The host **vouches** for its uploads: it
gives the agent a way to ask whether the host stored, for this session, an
upload with a given `path` and `sha256`, and its `size` and `mimeType`. The
agent treats an upload that the host vouches for as a pending upload of the
session.

- The lookup MUST be scoped to one session. It answers only for an upload
  that the host stored for the session of the command, never for an upload
  of another session or for bytes found by hash alone.
- The agent still applies every other `addFile` rule itself: an upload that
  an accepted `addFile` named, or whose path holds a current file, is not
  pending, even when the host still keeps its bytes.
- How the agent asks (a shared store, a call into the host, or an API of the
  host) is not part of this protocol. The TypeScript SDK gives a hook for it.

### File paths

A path names a file in one session.

- A path is 1–1,024 bytes of UTF-8. It is segments joined by `/`. No segment
  is empty, `.`, or `..`, so there is no leading or trailing `/` and no `//`.
- A path holds no `\`, no U+0000, and no other control character (Unicode
  `Cc`). It MUST be well-formed Unicode.
- Paths are case-sensitive and compared as bytes. An agent does not
  normalize them.
- The first segment `uploads` is the **upload folder**. Every file under
  `uploads/` is a user upload: an agent MUST NOT announce a file of its own
  there. An agent announces its own files at any other path.

**Note:** the [scene bundle](#scene-bundles) path rule is stricter, because a
bundle path is also a URL path and a file type. File paths have their own
rule because user file names hold spaces, other scripts, and punctuation.

### The `files:` reference

A **file reference** is a URI with the scheme `files`, the path
percent-encoded, and an optional version pin:

```
files:renders/clip.mp4
files:uploads/Quarterly%20Report.pdf
files:renders/clip.mp4?sha256=3a7bd3e2360a3d29eea436fcfb7e44c735d117c42d1c1835420b6b9942dd4f1b
```

It is an opaque URI (RFC 3986, section 3): there is no `//`, so no part of
the path is read as a host, and URL parsers keep the path and its case. A
reference is parsed as follows; any other text is not a valid reference:

1. The text starts with exactly `files:` (lowercase).
2. The rest, up to the first `?` or the end, is the encoded path. It holds
   only `A`–`Z`, `a`–`z`, `0`–`9`, `-`, `.`, `_`, `~`, `!`, `$`, `&`, `'`,
   `(`, `)`, `*`, `+`, `,`, `;`, `=`, `:`, `@`, `/`, and `%` followed by two
   hexadecimal digits in either case.
3. The encoded path is split at each `/`, and each segment is
   percent-decoded to bytes. The decoded bytes of every segment MUST be
   UTF-8 and MUST NOT hold `/`. The segments, joined by `/`, MUST be a valid
   [file path](#file-paths).
4. If a `?` follows, the text after it MUST be exactly `sha256=` and 64
   lowercase hexadecimal digits: the **pin**. A reference has no other query
   and no fragment.

A writer SHOULD use the **canonical form**: each byte of a segment's UTF-8
that is not `A`–`Z`, `a`–`z`, `0`–`9`, `-`, `.`, `_`, or `~` is encoded as
`%` and two uppercase hexadecimal digits, and nothing else is encoded. Two
references name the same path when their decoded paths are equal, whatever
their encoding. The TypeScript SDK's `formatFileReference` writes the
canonical form,
and `parseFileReference` implements the steps above.

`file://` URIs are not file references. `file:` names a local path, and in
`file://media.jpeg` the name is in the host part, which URL parsers
lowercase.

### Where a reference is valid

A reference is valid in three places:

| Place | Example | A client does |
| --- | --- | --- |
| Markdown in a `text` block of agent output | `![](files:renders/chart.png)`, `[report](files:reports/q3.pdf)` | Shows an image or a video inline, or a link to the file, from a URL that it makes (see [Showing a file](#showing-a-file)). |
| The text of a user's prompt | `summarize files:uploads/q3.pdf` | Sends it unchanged. The agent finds it by [References in plain text](#references-in-plain-text) and reads it as the exact file that the user means. |
| The `uri` of a `resource` block | `{ "type": "resource", "uri": "files:renders/clip.mp4", "mimeType": "video/mp4" }` | Shows an attachment, with the name, type, and size from the `fileAdded` event. |

A `resource` block with a `files:` URI is the file attachment of the
protocol; there is no other file block. Its `mimeType`, when present, is the
writer's hint; the type of the `fileAdded` event decides. A reference in
Markdown text that does not resolve is not an error, the same as a broken
link. A `resource` block whose reference does not resolve breaks the
[content block](#content-blocks) rules: an agent MUST NOT emit one, and an
agent MUST refuse a command that carries one with `400 invalid-command`.

### References in plain text

In Markdown, a reference in a link or image destination, such as
`[report](files:reports/q3.pdf)`, ends where the destination ends. In other
text, such as a user's prompt, a reader finds each reference as follows:

1. A reference starts at `files:` when that is at the start of the text or
   follows a character that is not an ASCII letter, an ASCII digit, `+`,
   `-`, or `.`. Those characters would make a longer scheme name, so
   `myfiles:a.png` and `x.files:a.png` hold no reference.
2. It runs up to the first character that is not `%`, not `?`, and not one
   of the characters that step 2 of [the parse](#the-files-reference)
   allows, or to the end of the text.
3. While the result ends in `.`, `,`, `:`, `;`, `!`, `?`, `'`, or `*`, or in
   `)` when it holds more `)` than `(`, its last character is removed. This
   keeps sentence punctuation out of the path: in
   `summarize files:uploads/q3.pdf.` the reference is
   `files:uploads/q3.pdf`.
4. If the result is a valid reference, the text holds it at that place.
   Otherwise the text holds no reference there. The search continues after
   the text that step 2 took.

A writer that puts a reference in plain text encodes a last character of
the path that step 3 would remove, for example a final `.` as `%2E`. The
TypeScript SDK's `findFileReferences(text)` implements these steps.

### Resolution

A reference names a version by its position in the log. The **holding
event** is the event that holds the reference: for a command, its input
echo; before acceptance, the echo that the command would get. A reference
**resolves** as follows:

1. Find the last `fileRemoved` for the path before the holding event. Only
   `fileAdded` events after it (or all of them, when there is none) and
   before the holding event count.
2. Without a pin, the reference resolves to the last counted `fileAdded` for
   the path.
3. With a pin, the reference resolves to the last counted `fileAdded` for
   the path whose `sha256` equals the pin.
4. If no counted `fileAdded` matches, the reference is **broken**. A client
   shows a broken reference as a missing file.

The result is the `fileAdded` event: its `path`, `sha256`, `size`, and
`mimeType`, and its envelope's `sender` and `sequence`. The TypeScript
SDK's `resolveFileReference(log, sequence, reference)` implements these steps for
a holding event at `sequence`. Effects:

- **Replay is deterministic.** A later version of a path does not change
  what an earlier message shows. A removal does not change what an earlier
  reference resolves to, but its bytes can be gone (`410`).
- **A reference stays in its session.** Only the session's own events
  count, so a path or a hash cannot reach a file of another session.
- **A pin needs no store lookup.** A pinned version must be announced in the
  same log before the reference. The pin keeps a reference to one version
  when the writer means exactly that version.

An engine resolves references against the whole log that it holds,
checkpoint-covered events included. After a [cut seed](#cut-seeds), the
covered prefix is not in the seed, so the engine resolves against its
checkpoint state, then the events in the seed. That state MUST hold every
version that a later reference can resolve to: for each path that has a
current file at the checkpoint's `throughSequence`, each `sha256` announced
for the path since its last `fileRemoved`, with the `size`, `mimeType`,
`sender`, and `sequence` of the last `fileAdded` that announced it. So an
engine that holds the whole log and an engine restored from a cut seed
resolve every reference after the checkpoint to the same version, a pin to
an older version included, and accept the same commands.

### File routes

The file routes have the authentication and authorization of
`GET /sessions/{id}/events`. A session that does not exist, is closed, or is
not the caller's is `404 session-not-found`, as for every session route.

**`POST /sessions/{id}/files`** uploads the bytes of one file. The body is
the raw bytes, and `Content-Type` is their media type. The optional query
parameter `name` is the user's file name, percent-encoded UTF-8, for
example `?name=Quarterly%20Report.pdf`. Any other query parameter is
`400 invalid-request`.

**Note:** `name` is a query parameter and not a header, because an HTTP
header value cannot carry UTF-8 text portably.

- The agent stores the bytes and answers `201` with `UploadedFile`:
  `{ path, sha256, size, mimeType }`. `sha256` is the lowercase hexadecimal
  SHA-256 of the bytes, and `size` their length.
- The agent chooses the path: `uploads/` and one segment. It makes the
  segment from `name` by the [upload name](#upload-names) rule. When `name`
  is absent or gives no segment, the agent chooses the segment, for example
  `upload` with an extension for the type. When the path holds a current
  file or a pending upload, the agent makes another path, for example by
  adding a suffix to the segment. How it does so is implementation-defined;
  the client uses the `path` in the answer.
- `mimeType` is the `Content-Type` up to its first `;`, without spaces or
  tabs at its ends and in lowercase, when that is a
  [media type](#file-events); else `application/octet-stream`. An agent MAY
  choose a type from the bytes instead.
- An upload changes no log. The answer makes a **pending upload** of the
  session: its `path`, `sha256`, `size`, and `mimeType`, until an
  [`addFile`](#file-commands) adds it. The file joins the session only
  then. An agent MAY drop a pending upload, and its bytes, after a time that
  it chooses.
- An upload larger than the largest file is `413 file-too-large`. An upload
  that would take the sum of the sizes of the current files and the pending
  uploads over the quota is `413 file-quota-exceeded`, so uploads that
  are not added yet cannot go over the quota together. An agent MAY also
  bound the number of pending uploads of a session, because an empty upload
  adds no bytes to the quota. An upload that would pass that bound is also
  `413 file-quota-exceeded`. The bound is implementation-defined. An agent
  SHOULD refuse before it reads the whole body when `Content-Length` shows the
  size.

**`GET /sessions/{id}/files`** lists the session's current files: for each
path, the version that a reference without a pin resolves to at the end of
the log. The answer is `200` with `FileList`:

```json
{
  "files": [
    { "path": "renders/clip.mp4", "sha256": "3a7b…", "size": 1048576, "mimeType": "video/mp4", "sender": { "kind": "agent" }, "sequence": 41, "createdAt": "2026-10-19T12:00:00Z" }
  ],
  "nextCursor": "…"
}
```

- Each entry is the `fileAdded` event's payload with its envelope's
  `sender`, `sequence`, and `createdAt` (when the event has it). `sender`
  is always present: an event without one gets `{ "kind": "agent" }`, as
  for any output event (see [Senders](#senders)).
- Entries are in ascending byte order of `path`. The query parameter `limit`
  bounds the page: it is ASCII digits with a value of at least 1, and any
  other value (such as `0`, an empty value, a sign, or an exponent) is
  `400 invalid-request`. Without `limit`, a page holds at most 100 entries.
  An agent MAY return fewer than `limit`, and it MAY cap `limit` (the
  TypeScript SDK caps it at 1,000), but it MUST NOT refuse a large value. `nextCursor` is
  absent on the last page; otherwise the client sends it back as `?cursor=`
  for the next page. A cursor is opaque. A malformed cursor is
  `400 invalid-request`.
- The only query parameters are `limit` and `cursor`, each at most once. Any
  other parameter, or one of them twice, is `400 invalid-request`.

**`GET /sessions/{id}/files/{path}`** reads the bytes of one version.
`{path}` is the path, with its segments encoded as in a
[`files:` reference](#the-files-reference) and joined by `/`. Unlike the
session segment, these segments are percent-decoded; a `{path}` that does
not decode to a valid path is `404 file-not-found`. A client MUST NOT send
a `.` or `..` segment, raw or encoded (`%2E`): it is not a valid path, but
URL parsers (the WHATWG URL Standard among them) remove such segments, so
an agent behind one sees, and serves, the path without them.

- Without a query, the agent serves the current version of the path. With
  `?sha256=<64 lowercase hex>`, it serves that version, which MUST be one
  that a `fileAdded` for the path announced after its last `fileRemoved`.
  Any other query is `400 invalid-request`.
- A path or version that the session never announced is
  `404 file-not-found`. A path or version that was announced and then
  removed, or whose bytes the agent no longer keeps, is `410 file-removed`.
- The answer is `200` with the bytes, `Content-Type` from the `fileAdded`
  event, `Content-Length`, `ETag` set to the quoted `sha256`,
  `Accept-Ranges: bytes`, and `X-Content-Type-Options: nosniff`.
- The agent MUST support a `Range` header with one byte range (RFC 9110,
  section 14): it answers `206` with `Content-Range`, or
  `416 invalid-request`, with `Content-Range: bytes */<size>`, when the
  range cannot be satisfied. Range support is what lets a client seek in a
  video. The TypeScript SDK reads the header as follows, and
  [`file-session-vectors.json`](file-session-vectors.json) pins it:
  - The value, without spaces or tabs at its ends, is `bytes=` (the unit in
    any case) and one of `first-last`, `first-`, or `-suffix` in ASCII
    digits, with no other space.
  - Any other value is ignored, and the answer is `200` with the whole
    file. So is more than one range, and a `last` below `first`.
  - A `first` at or past the end of the file, however many digits it has,
    and a `suffix` of 0 or a file of 0 bytes with a `suffix`, cannot be
    satisfied. A `last` past the end is the last byte.
- An agent SHOULD keep the bytes of every announced version until the path
  is removed or the session ends, so that every old reference still reads.

**Bytes stay in their session.** An agent MUST serve from the file routes,
and add with `addFile`, only bytes that it stored for that session: an
upload to that session, a file that the agent published in it, or a copy
that the host made for that session from a session that it trusts, such as
the source of a fork. It MUST NOT find bytes by `sha256` alone, for example
in a store that many sessions share. A `fileAdded` in a hydrated or adopted
log is the caller's claim (see [Hydration](#hydration)), and it does not
make any bytes readable: a version whose bytes are not stored for the
session is `410 file-removed`. A store MAY keep one copy of equal bytes for
many sessions when it records which sessions hold them.

#### Upload names

The agent makes the last segment of an upload's path from `name` in these
steps:

1. The value is the text after `name=` in the query, up to the next `&` or
   the end. The agent percent-decodes it to bytes (RFC 3986, section 2.1):
   `%` and two hexadecimal digits, in either case, is one byte, and every
   other character is itself. `+` is a plus sign, not a space. The name is
   **malformed**, and the upload is `400 invalid-request`, when a `%` is not
   followed by two hexadecimal digits, when the bytes are not UTF-8, or when
   `name` is in the query more than once.
2. It keeps only the text after the last `/` or `\`, because some clients
   send a whole local path.
3. It removes each control character (Unicode `Cc`), then each U+0020
   space at the start and at the end.
4. When the text is longer than 255 bytes of UTF-8, it removes whole
   characters from the end of the part before the last `.` until the text
   is 255 bytes or less. When the text has no `.` after its first
   character, or the part from its last `.` is more than 32 bytes, it
   removes them from the end of the text instead. 255 bytes is the longest
   file name that common file systems hold, so a harness can write the file
   under the same name.
5. When the text is now empty, `.`, or `..`, the name gives no segment.
   Otherwise the text is the segment, and `uploads/` and the segment are a
   valid [file path](#file-paths).

The `uploadNames` vectors in
[`file-reference-vectors.json`](file-reference-vectors.json) pin these
steps.

### File commands

`addFile` and `removeFile` are commands like the others: idempotent by
`commandId`, recorded by one input echo, and refused before acceptance.
Neither has a `turnId`. Both start no turn and MUST be accepted while a turn
is active.

**`addFile { path, sha256 }`** adds a pending upload to the session.

- `path` MUST be a valid file path under `uploads/`, and `sha256` MUST be 64
  lowercase hexadecimal digits. Any other is `400 invalid-command`.
- `path` and `sha256` MUST be those of a [pending upload](#file-routes) of
  this session: an `UploadedFile` that this session's upload route
  returned (or that the host [vouches for](#files) when it serves that
  route), that no accepted `addFile` named, and that the agent still
  keeps. Otherwise the agent refuses the command with
  `409 upload-not-found`. The rule holds across a restart of the agent: it
  learns from the log which uploads an accepted `addFile` named, so a
  hydrated or adopted session refuses a second `addFile` of the same
  upload. One edge case follows from this: when a user adds and removes an
  upload, uploads the same bytes again to the same path, and the agent
  restarts before the `addFile`, the agent refuses that `addFile`, because
  the log already names that `path` and `sha256`. The user uploads the
  file again, and the agent accepts the `addFile` of that new pending
  upload. So a client adds only bytes that it uploaded to
  this session, and only at the path that the agent chose for them: it
  cannot put an upload over an agent output, and it cannot add the bytes of
  another session by their hash.
- When the sizes of the session's current files and of the new file sum to
  more than the quota, the agent refuses the command with
  `413 file-quota-exceeded`. The agent's own files that it added after the
  upload count.
- On acceptance the upload stops being pending. The agent emits the echo,
  then one `fileAdded` with the upload's `path`, `sha256`, `size`, and
  `mimeType`, and `sender: { kind: "user" }`. The `fileAdded` directly
  follows the echo in the log, so a command that the client sends after the
  acknowledgement can refer to the file.

**`removeFile { path }`** removes a file that the user added.

- `path` MUST be a valid file path under `uploads/`; any other is
  `400 invalid-command`.
- When the path has no current file, the agent refuses the command with
  `409 file-missing`.
- On acceptance the agent emits the echo, then one `fileRemoved` for the
  path with `sender: { kind: "user" }`, directly after the echo. It SHOULD
  delete the bytes of every version of the path.

A client adds a file in three steps: `POST /sessions/{id}/files`, then
`addFile` with the answer, then, after the acknowledgement, a prompt that
refers to the file.

### File events

`fileAdded` and `fileRemoved` are durable events. They MUST NOT carry an
envelope `commandId`. They are valid during or outside a turn and start no
turn. The envelope `sender` says who added or removed the file: `user`
after a file command, `agent` for the agent's own files.

**`fileAdded { path, sha256, size, mimeType }`** announces one version of a
file.

- `path` is a valid [file path](#file-paths); `sha256` is the 64 lowercase
  hexadecimal digits of the SHA-256 of the bytes; `size` is their length, a
  non-negative integer; `mimeType` is a **media type**: `type/subtype`,
  each part one or more token characters of RFC 9110 (section 5.6.2), with
  no space and no parameter. An event with another `mimeType` is invalid.
- A `fileAdded` for a path that has a current file makes a new version of
  it. References already in the log keep the version that they resolved to.
- Before an agent emits `fileAdded`, the bytes MUST be readable from
  [the file routes](#file-routes), so that a client can show the file as
  soon as the event arrives.
- An agent emits a `fileAdded` for each file it makes that it wants a
  client to see. A file that the agent keeps for itself needs no event.

**`fileRemoved { path }`** removes the path and all its versions.

- The agent emits one after an accepted `removeFile`. An agent MAY also
  remove a path outside `uploads/` that it added itself, with
  `sender: { kind: "agent" }`. The agent owns its outputs, for example a
  draft that it replaces or a file that it made only for one step. A user
  cannot remove them (`removeFile` is only for `uploads/`), so an agent
  output stays until the agent removes it or the session ends. A removal is
  in the log, so every client sees it, and an old reference to the path
  then shows a missing file.
- A `fileRemoved` for a path with no current file is an invalid event.
- A later `fileAdded` for the same path starts it again.

**Hydration.** The log names every file version; the bytes are not in it.
An events-mode agent with files therefore needs the session's file store as
well as its log to continue a session, and so does a fork. How a host gives
an agent the bytes on hydration, adoption, or a fork is outside this
document, with one rule: the bytes come from a store for this session, or
from a copy that a trusted party made for it, and never from a lookup by
hash (see [Bytes stay in their session](#file-routes)). An agent that
cannot read the bytes of a version answers `410 file-removed` for it.

### Showing a file

A client that shows a session file:

- resolves each reference by the [resolution](#resolution) rule, and shows a
  broken one as a missing file;
- takes the type and size from the `fileAdded` event;
- treats the bytes as untrusted, like all agent content. It shows inline
  only types that it decodes itself (images, audio, video) and offers the
  others as a download. It MUST NOT render a file as a document (HTML, SVG,
  XML) on the app's origin; it serves or frames such a file only from an
  origin that shares no cookie or storage with the app, with
  `X-Content-Type-Options: nosniff` and a policy that runs no script;
- allows the `files:` scheme in Markdown only through this resolution, so
  that a reference never becomes a URL that the browser fetches as is.

A host MAY give its clients URLs of its own for file bytes, for example on a
separate content origin, as long as each URL serves the version that the
reference resolves to.

## Transcript projection

An events-mode harness rebuilds the model input of each turn from the log.
This section defines the **reference projection** from durable events to a
model transcript. A harness MAY build its model input another way, but then
a session can behave differently depending on which harness revives it. A
harness that claims this projection MUST produce, for each case in
[`transcript-vectors.json`](transcript-vectors.json), that case's
`transcript` from its `events`. The TypeScript SDK does.

A transcript is a list of messages. Each message has a `role` (`user`,
`assistant`, or `tool`) and a list of blocks: `text` `{ text }`, `file`
`{ path, sha256, mimeType }`, `toolCall` `{ id, name, arguments }`, and
`toolResult` `{ id, name, text, isError }`. A `file` block names one version
of a session file; the harness reads its bytes from the session's files (for
example, to give an image to a model that reads images).

The projection reads only these durable events, in log order, and nothing
else. It reads `fileAdded` and `fileRemoved` only to resolve the references
of rule 2, over the whole log:

1. **Checkpoint.** If the log holds a checkpoint, the newest one opens the
   transcript as a user message with the text
   `Historical continuation summary:\n` followed by its `summary`, and only
   events with a sequence after its `throughSequence` are read.
2. **Prompt echo.** Opens a turn, and adds a user message with the prompt's
   non-empty `text` blocks and its file attachments, in order. A file
   attachment is a `resource` block whose `uri` is a `files:` reference that
   resolves at the echo (see [Resolution](#resolution)); it adds a `file`
   block with the `path`, `sha256`, and `mimeType` of the `fileAdded` event
   it resolves to. Other blocks, an old `image` block included, do not
   contribute. A `resource` reference that does not resolve does not
   contribute either: a conformant agent refuses such a prompt, but a
   hydrated log is the caller's claim and can hold one. A prompt with no
   contributing block adds no message. `files:` references in text stay in
   the text.
3. **`messageEnd`.** Adds an assistant message with the concatenated text of
   its `text` blocks, and makes it the **asking message**. A `messageEnd`
   with no text adds nothing and leaves no asking message.
4. **Terminal `toolCall`.** A `completed` or `failed` call adds a `toolCall`
   block to the asking message or, when there is none, to a new empty
   assistant message that becomes the asking message. `arguments` is the
   JSON serialization of `input` (or `{}`). It then adds a `tool` message
   with one `toolResult`: `text` is `output.text` when that is a non-empty
   string, else the text of the call's `content`, else the JSON
   serialization of `output` (or `{}`); `isError` is true for `failed`. A
   `cancelled` call adds nothing: no work ran, and the model saw no result.
   A `blocked` event with a `toolCallId` adds that call's `toolCall` block
   in the same way, from the newest `toolCall` event of the call before it
   (or, when the log holds none, with the event's `toolName` and `{}`), and
   a `tool` message with one `toolResult` whose `isError` is false and whose
   `text` is `Blocked: nothing has run yet. The outcome will come in a later
   message.`. Non-terminal statuses add nothing. A new turn, and
   every user message that rules 5, 7 and 9 place, clear the asking message.
5. **Steer echo.** A steer with non-empty text (the concatenation of its
   `text` blocks) is placed as a user message where the harness consumed
   it: before the next assistant message that opens (`messageStart`) after
   the steer, or at the turn's end. A steer outside a turn is placed at
   once.
6. **Custom echo.** Opens a turn, like a prompt, with one user message that
   tells the model that the scene sent application data (see
   [Scenes](#scenes)).
7. **`sceneRejected` echo.** Adds a user message that tells the model that
   the person declined the scene (`user-declined`) or that the client could
   not run it (`bundle-unsupported`). It is placed after the turn it arrived
   in, because no model call in that turn saw it; outside a turn it is placed
   at once.
8. **End of log.** A log that ends mid-turn still places its pending steers,
   declines, and unblocks.
9. **`unblocked`.** Adds a user message that tells the model how the block
   ended, from the event's own fields. With a `toolCallId`, the text is
   `The blocked call <toolName> (<toolCallId>) ended: <outcome>.` (an absent
   `toolName` reads as `tool`); without one, it is `The block <blockId>
   (<kind>) ended: <outcome>.`. When the
   event has a `result`, the text continues with a blank line and the
   result's text, chosen as for a `toolResult` in rule 4. It is placed like
   a decline in rule 7: after the turn it arrived in, or at once outside a
   turn.

Every other event (deltas, `thinkingEnd`, `notice`, `request`, `respond`
and `recheck` echoes, a `blocked` event of no call, scene output, file events and file command
echoes, `errorEvent`) does not contribute. The exact words of the messages
in rules 4 (for a blocked call), 6, 7 and 9 are part of the reference
projection and are pinned by the vectors.

**Note:** a harness MAY add its own private conversions, but a session then
behaves differently when another harness revives it.

## Scenes

A **scene** is an interactive document that an agent installs in the
conversation. The agent offers source; the client runs it only after its
user approves, in an isolated frame, and the scene exchanges bounded JSON
with the agent through commands and durable events. A host may also forward
live text deltas (see [Live text deltas](#live-text-deltas)).

An agent that emits scenes or accepts scene commands advertises the card
feature `scene.v1` (`agent.features`). The feature describes the agent; it is not a
session-global permission flag. A harness does not provide a text fallback
for clients without scene support. Clients can still differ in their local
approval decisions. A `setScene` offers source; it does not establish
approval. Clients MUST NOT load or execute that source, or disclose
conversation events to it, before their local user approval. Static `html`
content blocks keep their own semantics (see [HTML snippets](#html-snippets)).

`sceneId` MUST be unique for each installation within a session, including
reinstallation of identical source. A newer installation immediately
supersedes the previous one. Source (the document or the bundle) and initial
state form a complete replay baseline. There is no URL source arm and no
protocol-level state merge operation. Clients rebuild the latest unremoved
installation, not every historical page. Missing initial state means `null`
to the scene host.

`setScene`, output `custom`, `setSceneView`, and `removeScene` MUST be durable
and MUST NOT carry envelope `commandId`. They are valid during or outside a
turn; `turnId` identifies an active producing turn when supplied by that
turn's context. Idle output creates no turn. Output `custom`, `setSceneView`,
and `removeScene` MUST target the current installation; the engine refuses a
stale binding with `scene-not-active`. Clients retain stale records but
ignore their rendering effects. Removal does not cancel active work. Source
replacement revokes the previous client channel before a new approval
decision.

### Scene view

An installation is shown in one of two views: `scene` (the scene is on
screen in place of the conversation) or `chat` (the conversation is on
screen and the scene is set aside, not removed). These are the only v1
values; any other value is an invalid event. The view of the current
installation is the `view` of the last `setSceneView` for its `sceneId`, else
the `view` of its `setScene`, else `scene`. A `setSceneView` for another
installation is stale, like a stale removal. A new `setScene` starts a new
view. An agent uses `chat` to return the user to the conversation (for
example after a form was submitted) and `scene` to show the same installation
again, with its state, without a new installation or a new approval. The view
is shared state that every client of the session follows. It is a request
about presentation, not a permission: a client applies its local approval
decision first, never loads an unapproved installation because of a view, and
never reopens an installation its user declined or ended.

### Scene bundles

A `setScene` carries exactly one source: `html`, one document, or `entry`
with `files`, a bundle of files that the document loads by relative URL (a
built web app: module scripts, lazy chunks, styles, fonts, images, wasm). Small
text files are in the event. Binary files, and text files too large to repeat
in the log, are [session files](#files) that the event names, so replay,
history, forks, and mirrors need the log and the session's files, and nothing
else. A bundle follows these rules:

- `files` is an object from path to file. Each file is `{ text }`, a string
  sent as UTF-8, or `{ file }`, a [`files:` reference](#the-files-reference);
  exactly one of the two. Other keys are ignored. Empty text is valid. An
  agent uses `file` for binary files. For a text file, the entry included,
  it uses `text` when the file is small and MAY use `file` when it is large,
  so that each `setScene` does not put the same large text in the log again.
- A `file` reference resolves at the position of the `setScene` (see
  [Resolution](#resolution)), so the approved installation is fixed: a later
  version of the path does not change it. An agent MUST NOT emit a
  `setScene` with a `file` reference that does not resolve, and only an
  agent whose card has `files` sends `file` entries. The key of an entry,
  not the session path, is the file's path in the scene, so the scene's
  layout does not depend on the session's folders.
- A `file` entry (other than the entry) whose reference decodes to a path
  under `uploads/` is valid only when the event's `fileAccess` holds
  `uploads/` (see
  [Declared file access](#declared-file-access)); otherwise the whole event
  is invalid. The approval question then names the upload folder, so the
  user's uploads never enter a scene without the user being told.
- A path is 1–256 bytes of segments of `A-Z`, `a-z`, `0-9`, `.`, `_`, and `-`,
  joined by `/`. No segment is empty, `.`, or `..`; there is no leading or
  trailing `/`, no backslash, and no `%`, so each URL path names at most one
  file. Paths are case-sensitive. The first segment `files` is reserved for
  [declared file access](#declared-file-access): no bundle path starts with
  `files/`.
- Each path ends in an extension from the table below (compared without case).
  The extension alone decides the content type; the agent never supplies a
  type. An `.html` extension, in any case, is valid only for the entry.
- `entry` is a path in `files` that ends in `.html` (lowercase). Its file is
  a `text` entry or a `file` entry. A `file` entry resolves at the
  `setScene` like other `file` entries, so the user approves the exact bytes
  that the host serves. Its reference MUST NOT decode to a path under
  `uploads/`, whatever `fileAccess` holds: the entry is served as HTML, and
  a host never serves an upload with an active type. An event that breaks
  this is invalid. The entry is the document the host loads; the host adds
  the bootstrap to it only. Its URL is the document URL, so hosts can check
  that URL for exactly `.html`.
- A `file` entry for the entry resolves to a version of at most 33,554,432
  bytes (32 MiB, `SCENE_ENTRY_FILE_MAX_BYTES`), the `size` of its
  `fileAdded`. An agent MUST NOT send a bigger one. Resolution needs the log,
  so a reader of the event alone cannot check this; a host that finds a
  bigger one refuses the installation with `sceneRejected` reason
  `bundle-unsupported` (see [Serving a bundle](#serving-a-bundle)).
- At most 512 files. The UTF-8 bytes of all `text` entries total at most
  1,048,576 bytes (1 MiB, `SCENE_BUNDLE_MAX_BYTES`), and the JSON
  serialization of `files` is at most 1,572,864 bytes
  (`SCENE_FILES_MAX_WIRE_BYTES`, 1.5 MiB), which leaves room for escapes,
  paths, and JSON structure. `file` entries do not count toward
  `SCENE_BUNDLE_MAX_BYTES`; their bytes count toward the session's file
  limits (see [Files](#files)). A stored log has larger limits (see
  [Scene limits](#scene-limits), "Stored logs").

| Extensions | Content type |
| --- | --- |
| `.html` (entry only) | `text/html; charset=utf-8` |
| `.js`, `.mjs` | `text/javascript; charset=utf-8` |
| `.css` | `text/css; charset=utf-8` |
| `.json`, `.map` | `application/json` |
| `.txt` | `text/plain; charset=utf-8` |
| `.csv` | `text/csv; charset=utf-8` |
| `.svg` | `image/svg+xml` |
| `.png` | `image/png` |
| `.jpg`, `.jpeg` | `image/jpeg` |
| `.gif` | `image/gif` |
| `.webp` | `image/webp` |
| `.avif` | `image/avif` |
| `.ico` | `image/x-icon` |
| `.woff` | `font/woff` |
| `.woff2` | `font/woff2` |
| `.ttf` | `font/ttf` |
| `.otf` | `font/otf` |
| `.mp3` | `audio/mpeg` |
| `.wav` | `audio/wav` |
| `.ogg` | `audio/ogg` |
| `.mp4` | `video/mp4` |
| `.webm` | `video/webm` |
| `.wasm` | `application/wasm` |

**Session files in a scene.** A host serves the bytes of a session file to
a scene, as a `file` entry or as a `files/<path>` read (see
[Declared file access](#declared-file-access)), with one type rule:

- The type is the one that the table gives for the extension of the path
  that the scene uses: the entry's key, or `<path>`. An extension that is
  not in the table, and `.html` on any path but the entry, give
  `application/octet-stream`. The entry is `text/html; charset=utf-8`, as a
  `file` entry too (its reference is never under `uploads/`). The
  `mimeType` of the `fileAdded` event never decides, because an upload's
  type comes from the client.
- The bytes of a version under `uploads/` are never served with an
  **active** type, one that a browser runs or that can hold script:
  `text/html`, `text/javascript`, `text/css`, `image/svg+xml`, or
  `application/wasm`. The host serves `application/octet-stream` in its
  place. The user's bytes, and the name they came with, are not the
  agent's code.

**Old `{ base64 }` entries.** Before session files, a bundle file could be
`{ base64 }`: an object with a string `base64` and no `text` or `file`. An
agent MUST NOT emit one, and a check of a new event treats it as invalid. A
stored log can still hold such a `setScene`, and a reader of a stored log (a
client on replay, an engine on [hydration or adoption](#adoption)) keeps
it: the log stays valid, and the `setScene` installs its `sceneId` as any
`setScene` does (see [Scene adoption](#scene-adoption)). A host that meets
it refuses the installation with `sceneRejected` reason
`bundle-unsupported`, without asking the user, and loads none of it. Apart
from that entry, the event follows the rules of this section.

A bundle is one installation: the user approves all of its files at once, and
it is replaced, removed, and shown like a document. Relative URLs resolve to
the files of the same installation, and to the session files of its
[declared file access](#declared-file-access), and nothing else (see
[Scene host requirements](#scene-host-requirements)).

### Declared egress

Without `csp`, a scene reaches only the files of its own installation and
those of its [declared file access](#declared-file-access). A `setScene` MAY
declare origins the scene needs beyond them, with the names MCP Apps uses:

```json
{ "csp": { "connectDomains": ["https://api.example.com"], "resourceDomains": ["https://cdn.example.com"] } }
```

- `connectDomains`: origins for `fetch`, XHR, WebSocket, and EventSource.
- `resourceDomains`: origins for scripts, styles, images, fonts, and media.

Each list is optional and holds at most 16 origins
(`SCENE_CSP_MAX_DOMAINS`). Each origin is at most 300 bytes
(`SCENE_CSP_DOMAIN_MAX_BYTES`) and is exactly `https://`, then an optional
`*.`, then a host name, then an optional `:port` from 1 to 65535. The host
name is at least two DNS labels of lowercase `a-z`, `0-9`, and `-` (not at
either end of a label, at most 63 bytes each). Its last label starts with a
letter, so an IP address is not a host name, and is not `localhost`,
`local`, `internal`, `arpa`, `invalid`, or `test`, so a scene cannot use
the user's browser to reach the user's own machine or network. A name in
another script is written in its punycode (`xn--`) form. No path, query,
user name, or other text is allowed. A `csp` that is not an object, or a
known list that breaks these rules, makes the whole event invalid. Keys
other than the two lists are dropped by a reader, so a key that a later
version adds grants nothing to a host that does not know it.

The declared origins are part of the installation. A replacement with other
origins is a new installation and needs a new approval. A host shows them in
the approval question, builds the scene's response policy from them (see
[Isolation](#isolation)), and leaves the worker policy unchanged. It blocks
frames by URL, forms and base URLs. Links still go through
[Opening a link](#opening-a-link). For a cross-origin CORS request, the browser
sends `Origin: null` from the ordinary opaque sandbox and the grant origin
from a frame with direct microphone access (see [Isolation](#isolation)).
An API can answer credentialless requests with CORS for `*`. Neither origin
value authenticates a scene.

A host MAY apply an egress policy of its own. It then narrows the declared origins to those the
policy allows, and both shows and enforces only the narrowed list. It never
adds an origin the installation did not declare.

A host SHOULD drop a declared origin that is one of its own origins (the app
and the scene origin), or a wildcard that covers one, as it does for links.
A scene has no reason to call its own host, and a host should not depend on
cookies and CORS alone to keep it out. The SDK's `withoutHostOrigins`
implements this narrowing.

### Declared file access

A scene can read the session's current files in the folders that it
declares, including files that the agent adds after the installation. A
`setScene` MAY declare them with `fileAccess`, an array of folder prefixes:

```json
{ "fileAccess": ["renders/"] }
```

- Each prefix is a [file path](#file-paths) followed by `/`: one or more
  segments, each ending in `/`. A prefix is at most 1,024 bytes. There is no
  empty prefix, so no declaration covers the whole session.
- At most 16 prefixes (`SCENE_FILE_ACCESS_MAX_PREFIXES`), each once.
- A prefix whose first segment is `uploads` MUST be exactly `uploads/`. The
  user's uploads are readable only when a scene names the upload folder
  itself, and then all of them.
- A file is under a prefix when its path starts with the prefix, compared as
  bytes. Prefixes are case-sensitive, like paths.
- A `fileAccess` that is not an array, or a prefix that breaks these rules,
  makes the whole event invalid. An empty array declares nothing.
- Only an agent whose card has `files` declares `fileAccess`.
- A bundle's `file` entry under `uploads/` needs `uploads/` here too (see
  [Scene bundles](#scene-bundles)). The entry is never under `uploads/`,
  whatever this list holds.

Inside the scene, a file is at `files/<path>` relative to the
installation's base URL, with the segments of `<path>` encoded as in a
[`files:` reference](#the-files-reference). The base URL ends in `/`, and
it is the URL of a one-document scene's document and the folder of a
bundle's root, so in either one, a document at the root reads
`<video src="files/renders/clip.mp4">`. A bundle whose entry is in a folder,
such as `app/index.html`, goes up to the base: `../files/renders/clip.mp4`.
A real URL is what `<video>`, `<img>`, and `fetch` need. The bootstrap
does not rewrite `files:` references, and a scene does not use them as
URLs. The host serves the
version that is current when the request arrives (see
[Serving a bundle](#serving-a-bundle)) and forwards a `fileAdded` bridge
message for each file added under a prefix (see [The bridge](#the-bridge)),
so a gallery can show new files without a new installation.

The declared prefixes are part of the installation, as declared origins
are. A replacement with other prefixes is a new installation and needs a new
approval. A host shows them in the approval question (see
[Approval](#approval)). Approval protects powers, not content: the files
under a prefix can change after approval, as the `custom` events that an
approved scene receives can. A host MAY narrow the prefixes to a policy of
its own; it then shows and serves only the narrowed list, and never adds a
prefix. A host that narrows away `uploads/` refuses an installation that
has a `file` entry under `uploads/` with `sceneRejected` reason
`bundle-unsupported`, because it would otherwise serve the user's uploads
without naming the upload folder in the approval question.

### Scene commands

**Custom input.** A `custom` command requires the current `sceneId`, a unique
`turnId`, a non-empty harness-defined `name`, and JSON `data`. Its acceptance
order is `echoCommand` with nested custom input, `turnStart`, output, then
`turnEnd`. It shares prompt cancellation, steering, response, expiry, status,
retry, and adoption rules. While a turn is active, refuse with `409
turn-in-progress`; do not queue or automatically retry a definitive refusal.
Refuse stale input with `409 scene-not-active`. A harness without a custom
handler refuses before acceptance with `400 invalid-command`. An accepted
application-level refusal can instead emit authoritative unchanged state and
an error result.

The engine assigns custom input `sender.kind: "scene"`, overriding a supplied
kind. Hosted ingress MUST independently derive this identity from the
validated command. It is not proof of a human action or authorization for
privileged operations. Output events carry the agent sender. Scene hosts
assign command, turn, and installation IDs; embedded content supplies only
its application name and data. The acknowledgement confirms acceptance, not
application success.

**Optional audio requests.** A scene MAY send either of these ordinary
`custom` commands. Command acceptance grants no permission. A host MAY
offer either feature to a live, visible scene. It MUST ask for explicit
consent in trusted host UI before each grant, naming the recipient and
distinguishing these uses.

- `window.scene.send("scene.requestTranscription", null)` asks the host
  to transcribe speech into a draft for the person to review and send.
  The host MUST NOT return audio, draft text or the decision to the scene.
- `window.scene.send("scene.requestMicrophone", { audio: true })` asks
  to use the browser's `navigator.mediaDevices.getUserMedia({ audio: true })`
  directly inside the scene. The host MUST warn that the scene can record
  and forward audio. A legacy microphone request with `null` meant
  dictation and MUST NOT enable direct access.

Direct access applies to one visible mount. The host MUST show a persistent
indicator and revoke control, and unload the granted frame on revocation,
loss of visibility, replacement or channel closure. A new grant requires
fresh consent. The browser may also ask for permission. The host MAY
reload the scene to apply or revoke permission. Scenes should check the
document's microphone permissions policy after startup.

**Rejection.** `sceneRejected` is a trusted-host control command. The closed
v1 reasons are `user-declined` and `bundle-unsupported`. Dialog dismissal
counts as decline; loading failure does not. A host that cannot serve a
bundle's files by URL sends `bundle-unsupported` without asking the user, and
loads no part of it. The command has no `turnId` and MUST be accepted while
another turn is active. An unknown installation is refused with
`scene-not-active`; a previously offered, replaced, or removed installation
can still receive a delayed decline. Acceptance emits exactly one canonical
`echoCommand` before the harness is notified. It does not remove a scene,
change another client's decision, or run a model. Only an explicit harness
`removeScene` changes the shared scene projection. No acceptance
notification exists in v1.

The harness is notified of each accepted rejection outside any turn. The
notification does not block command acceptance or active-turn output, and
its failure does not undo acceptance; the engine reports a generic durable
`notice` and continues. Events-mode adoption MAY deliver a recorded
rejection again, including after a fork, without writing another echo, so a
harness MUST make the side effects of a notification idempotent by session
and command ID. There is no exactly-once notification across process loss.

**Retries.** Normal idempotency lookup precedes expiry, active-turn, and
current-binding checks, so accepted retries retain their original
acknowledgement after replacement or removal. Hosts MUST persist a rejection
command ID before dispatch and use command status to recover uncertain
transport outcomes. They MUST NOT reopen a locally declined scene because
notification failed. Local approval records do not transfer to another
session, user, or device.

### Scene limits

- **Source.** Source HTML is a non-empty string whose JSON string encoding,
  without the surrounding quotes, is at most 1,048,576 bytes (1 MiB,
  `SCENE_HTML_MAX_BYTES`). Escapes for quotes, backslashes, and control
  characters count toward this limit. A bundle has the limits in
  [Scene bundles](#scene-bundles). A larger page is a bundle whose entry is
  a `file` entry.
- **JSON.** Initial state and custom data are finite JSON values of at most
  65,536 bytes after JSON serialization (`SCENE_JSON_MAX_BYTES`), with at most
  32 nested containers. Scalars and null are valid. Executable objects,
  accessors, class instances, binary objects, undefined, cycles, and
  non-finite numbers are not JSON state. No object, inside the data or the
  `custom` command itself, has a key `__proto__`, `constructor`, or
  `prototype`, because JavaScript merges treat those keys as prototype
  access.
- **Identifiers.** Scene IDs, custom names, producing turn IDs, and
  scene-command IDs are non-empty strings of at most 128 bytes
  (`SCENE_IDENTIFIER_MAX_BYTES`); optional display titles have the same byte
  bound and may be empty. A view is exactly `scene` or `chat`.
- **Declared egress.** At most 16 origins in each `csp` list, each at most
  300 bytes; see [Declared egress](#declared-egress).
- **Declared file access.** At most 16 `fileAccess` prefixes, each at most
  1,024 bytes; see [Declared file access](#declared-file-access).
- **Strings.** Every scene string, keys included, MUST be well-formed
  Unicode and MUST NOT contain U+0000, for the reasons given in
  [Checkpoints](#checkpoints).
- **Whole events.** Because the source and JSON limits are measured on the
  JSON encoding, one serialized scene event, envelope included, is at most
  2,097,152 bytes (`SCENE_EVENT_MAX_WIRE_BYTES`: the larger source limit,
  1,572,864 bytes for `files`, plus 512 KiB for state, identifiers, and the
  envelope). A transport or store MUST accept one event of that size and
  SHOULD enforce its own aggregate bound for a batch. One that carries a
  stored log MUST accept one event of `SCENE_STORED_EVENT_MAX_WIRE_BYTES`
  (see "Stored logs" below). The bound is measured
  on the whole encoded object, extension fields included: a receiver MUST
  refuse a scene event, a scene-command echo, or a scene command whose
  serialization exceeds it, and a server MUST refuse a command request body
  larger than it before parsing (`413`). A custom payload carries free JSON,
  so this byte bound, not a schema, is what limits what a scene can send.

**Stored logs.** Earlier drafts of `portal.v1` had larger source limits. A
log written under them stays valid: a reader of a stored log (a client on
replay, an engine on [hydration or adoption](#adoption), the same readers that
keep [old `{ base64 }` entries](#scene-bundles)) checks a stored scene event
against the earlier values in the right-hand column. Every new event, command,
and command echo is checked against the current values: an agent MUST NOT emit
a scene event over them, and an engine refuses a command over them.

| Limit | New events | Stored log |
| --- | --- | --- |
| Source `html` | 1,048,576 bytes (`SCENE_HTML_MAX_BYTES`) | 10,485,760 bytes (`SCENE_STORED_HTML_MAX_BYTES`) |
| `text` entries of a bundle | 1,048,576 bytes (`SCENE_BUNDLE_MAX_BYTES`) | 10,485,760 bytes (`SCENE_STORED_BUNDLE_MAX_BYTES`) |
| Serialized `files` | 1,572,864 bytes (`SCENE_FILES_MAX_WIRE_BYTES`) | 14,680,064 bytes (`SCENE_STORED_FILES_MAX_WIRE_BYTES`) |
| One serialized scene event | 2,097,152 bytes (`SCENE_EVENT_MAX_WIRE_BYTES`) | 15,204,352 bytes (`SCENE_STORED_EVENT_MAX_WIRE_BYTES`) |

The other limits are the same for both. A host shows a stored installation
that only the stored values admit as it shows any other.

Engines MUST validate these limits before acceptance or emission.
[`scene-wire-vectors.json`](scene-wire-vectors.json) pins which scene events
and scene commands are valid.

### Scene adoption

Adoption rebuilds used scene IDs, the current installation, and rejection
records from the full durable log, including checkpoint-covered source. With
the ID floor, a covered scene ID is refused for reinstallation, and a decline
of it is accepted, through the floor rather than a list (see
[Time-ordered IDs](#time-ordered-ids)). Input custom echoes reserve used turn
IDs and identify open custom work, even before `turnStart`; output custom
events do not open work. An engine MUST NOT resume an open custom turn
without a compatible custom handler; it refuses the adoption with `409
hydration-insufficient` instead.

Hydration MUST reject a scene log that reuses an installation ID, or that
contains custom output, a view change, or a removal without the matching
current installation. This valid-log rule is distinct from a renderer
defensively ignoring a stale removal.

### Scene host requirements

A **scene host** is the part of a client that runs an approved scene
document. The wire protocol above says what an agent may send; this section
says what a host MUST provide so that a scene written for one client runs in
another, and so that a scene can do no more in any client than in another.

**Note:** Agency's web app is the first scene host. The portable parts of a
host (the bootstrap, the message validator, the response policy, the file
checks, the link check, the egress rules) are in the TypeScript SDK,
`scene-bridge.ts`, `scene-files.ts`, `scene-links.ts`, and `scene-csp.ts`;
the constants below have the same names there.

#### Approval

A host MUST NOT load, parse, or prefetch any part of scene source before the
user approves that installation in host-owned UI. A decline or a dismissed
question loads nothing. For a bundle the question SHOULD show the number of
files and their total size (the UTF-8 bytes of the `text` entries and the
`size` of each `file` entry's version, the entry included). For an
installation with declared egress, the question MUST list each origin the
host will allow, each once. For an installation with declared file access,
the question MUST list each prefix the host will serve, each once, and
SHOULD say plainly when `uploads/` is one of them, because the scene can
then read every file that the user uploaded to the session.

#### Isolation

Except for the microphone grant below, the document MUST run on an origin
that is not the app's and shares no cookie
or storage with it, in an iframe with exactly:

```
sandbox="allow-scripts"
```

The document's origin is therefore opaque. A host MUST NOT add
`allow-same-origin`, `allow-downloads`, `allow-popups`, `allow-forms`,
`allow-modals`, or `allow-top-navigation`.

The document and every bundle file MUST be served with this response policy
(`SCENE_DOCUMENT_CSP`), to which the host appends
`; frame-ancestors <its app origins>`. For an installation with
[declared egress](#declared-egress), the host adds each allowed
`connectDomains` origin to `connect-src`, and each allowed `resourceDomains`
origin to `script-src`, `style-src`, `img-src`, `font-src`, and `media-src`,
after the sources already there, and changes nothing else (the SDK's
`sceneDocumentCsp(csp)`):

```
default-src 'none'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' data: blob:; frame-src 'none'; worker-src blob:; object-src 'none'; form-action 'none'; base-uri 'none'; sandbox allow-scripts
```

In words: scripts, styles, images, fonts, media, and requests come only from
the scene origin itself (`'self'`, which matches the scene origin even though
the document's origin is opaque), plus inline script and style, `data:` and
`blob:` images and media, and `data:` fonts; wasm compilation
(`'wasm-unsafe-eval'`) but no `eval`; no frame by URL, no plugin,
no form target, no base URL. `data:` fonts are allowed because a one-document
scene has no other way to carry a font, and a `data:` URL makes no request.

A scene can start a classic dedicated worker from a `blob:` URL it creates.
The worker inherits the scene's response policy, including the limits on
requests and script imports. Even with declared egress, a worker entry
script cannot load directly from an HTTP(S) URL. The policy allows the
scene to generate worker code at run time. It does not limit the number
of workers or their CPU and memory use. Hiding the scene can leave workers
running. A scene SHOULD terminate workers when it no longer needs them.

The `sandbox` directive repeats the iframe sandbox, so the document also has
an opaque origin if someone opens its URL directly. A nested `srcdoc` frame
makes no request, so it loads, and it inherits the policy and the sandbox.

The iframe MUST carry this feature policy (`SCENE_IFRAME_ALLOW`), which
denies every powerful feature:

```
camera 'none'; microphone 'none'; geolocation 'none'; clipboard-read 'none'; clipboard-write 'none'; payment 'none'; usb 'none'; fullscreen 'none'; display-capture 'none'
```

and `referrerpolicy="no-referrer"`. The app page that embeds the frame MUST
send a policy `frame-src <scene origin> [<other origins the app frames>]` that
lets the frame load, and navigate itself, only on the scene origin. The
scene's own policy cannot restrict its navigation; the parent's does. A
second load of the frame revokes the channel.

**Direct microphone exception.** Only after the separate approval in
[Scene commands](#scene-commands), a host MAY reload the approved installation
on a fresh secure origin dedicated to this grant. The parent page's
`frame-src` MUST permit the grant origin while preserving the navigation
restriction above. The origin MUST NOT serve other installations or be
reused. The host MUST isolate the grant's cookies and storage from the app,
ordinary scenes and every other grant.

Web hosts SHOULD serve scenes on a dedicated registrable domain separate
from the app. This protects the app's cookies. Random sibling hostnames
under that domain can still share cookies set for their parent, even if
the server never sets cookies. One way to isolate grants is to serve each
on a fresh registrable domain directly under a dedicated
[public suffix](https://publicsuffix.org/learn/) recognized by the browser.
The suffix itself must not serve ordinary scenes. An equivalent isolated
cookie and storage partition per grant also works.

Only for that frame, add `allow-same-origin` to both
sandbox directives and replace `microphone 'none'` in the iframe policy with
`microphone <grant origin>`. The host MUST restrict embedding to trusted
app origins and prevent direct top-level access. All other restrictions
remain in force. Hosts unable to isolate the grant MUST decline it.

A native host that has no iframe MUST give the same properties by its
platform's means: a web view with a fresh, non-persistent data store, no
JavaScript bridge other than the one below, and every request refused other
than the document load, the files of the same installation, the session
files under its allowed prefixes, and the installation's allowed declared
origins.

#### Serving a bundle

A host serves each file of a bundle at a URL under one base for the
installation, with the entry's URL as the document URL, so that the browser
resolves relative URLs to files of the same installation. The base URL ends
in `/`, and a bundle path `p` is at the base followed by `p`. A one-document
scene's document is at the base itself, with its `/`. For every path
request the host:

- answers only paths in that installation's `files` and, under `files/`, the
  session files of its [declared file access](#declared-file-access); any
  other path is `404`;
- serves a `text` entry as its UTF-8 bytes, and a `file` entry as the bytes
  of the version that it resolved to at the `setScene`, even when the path
  has a newer version;
- serves `files/<path>`, under the base, only when `<path>` decodes to a
  valid file path under an allowed prefix that has a current file. It
  serves the current version. A path that is not under a prefix, has no
  current file, or was removed is `404`, so a scene learns nothing about the
  files that it cannot read;
- serves the bytes of a session file only when they are stored for the
  installation's session, by the rule for
  [the file routes](#file-routes), and gives them the type that
  [Session files in a scene](#scene-bundles) says;
- supports a `Range` header with one byte range on every file that comes
  from the session's files, as the [file routes](#file-routes) do, so that a
  scene can seek in a video. The entry, whose bytes start with the
  bootstrap, need not honour `Range`. A host MAY compress a response whose
  type is text (HTML, script, CSS, JSON, SVG, or plain text) for a request
  that accepts the encoding; a compressed response need not honour `Range`;
- serves the entry, and only the entry, as HTML, with the bootstrap in front
  of it (see [The bridge](#the-bridge)). A `file` entry is served as the
  bytes of its pinned version, with the bootstrap in front, as
  `text/html; charset=utf-8`;
- sends, for a `text` entry, the content type from the
  [Scene bundles](#scene-bundles) table, and for every response
  `X-Content-Type-Options: nosniff`;
- sends `Access-Control-Allow-Origin: *`. The frame's origin is opaque, so
  the browser fetches module scripts and the scene's own `fetch` requests in
  CORS mode with `Origin: null`. The grant is safe only because the URL
  itself is the whole authorization: the host MUST NOT use a cookie or any
  other ambient credential on the scene origin;
- sends `Referrer-Policy: no-referrer` and the scene response policy, on
  refusals too.

A host can hear of a file before it can serve the file: the `fileAdded` is
in the log, but the host has not yet stored the bytes, or has not yet
indexed them for the scene. A scene sees the log's later events at once and
may ask for the file the moment one of them names it, such as a screen
update that shows a just-added image. So, when a `files/<path>` request
under an allowed prefix names a path whose `fileAdded` is in the log at a
sequence no later than the last event that the host has forwarded to the
frame, with no later `fileRemoved`, the host MUST NOT answer `404`, or any
other refusal, only because it has not caught up with that `fileAdded`. A
host that stores session files apart from the agent can meet this in either
of two ways:

- read a version that it does not hold yet from the agent's own
  [file route](#file-routes) (`GET /sessions/{id}/files/{path}`), check the
  bytes against the `fileAdded`'s `sha256`, and serve them, refusing only
  when the agent cannot give it those bytes either; or
- hold the events after a `fileAdded` under one of the frame's prefixes
  until it can serve that version, or has given up on it, before it
  forwards them to the frame. A host that cannot reach the agent, such as
  one whose client talks to the agent directly, can only do this.

Either way, a test can check the rule from the scene alone: a scene that
requests each file as soon as it is announced gets every one. A scene SHOULD still
try a failed session file again after a short wait, because a network can
fail too.

A bundle's URLs are fixed when its document loads, and a scene cannot
refresh them (a service worker is forbidden), so a host MUST keep them valid
for as long as the frame can stay mounted, hidden time included. A host that
cannot serve files by URL refuses a bundle with `sceneRejected` reason
`bundle-unsupported`. So does a host that cannot serve the session's files,
for an installation with a `file` entry or with `fileAccess`, a host
that finds a `file` entry that does not resolve at the `setScene`, and a
host that finds a `file` entry for the entry whose version is larger than
`SCENE_ENTRY_FILE_MAX_BYTES`. It sends
the refusal without asking the user and loads no part of the installation.

#### What a scene can rely on

Inside those limits a host MUST support: inline classic scripts, including a
script element created at run time (`eval` and `new Function` are blocked);
in a bundle, classic and module scripts, static and dynamic `import()` of its
own files, stylesheets, fonts, images, and media by relative URL, `fetch` of
its own files, and wasm (`WebAssembly.instantiateStreaming`); with declared
file access, `<img>`, `<video>`, `<audio>`, and `fetch` of `files/<path>`,
with seeking in media; inline styles
and CSS animation; `<canvas>` with 2D and WebGL contexts and `toBlob`; inline
SVG; `<img>`, `<video>`, and `<audio>` from `data:` and `blob:` URLs;
`URL.createObjectURL`; classic dedicated workers (`new Worker(url)`) started
from `blob:` URLs created by the scene; `requestAnimationFrame` and timers;
`crypto.randomUUID`; `ResizeObserver`; pointer and keyboard events inside the
frame; and nested `srcdoc` frames with `postMessage` between the scene and
them. A host MUST also tell the scene its safe-area insets (see
[Safe area](#safe-area)).

A scene MUST NOT rely on storage (`localStorage`, `sessionStorage`,
IndexedDB, cookies all fail), on module, shared or service workers, on shared
memory (`SharedArrayBuffer` or WebAssembly threads), on downloads or the
clipboard, on `alert`, `confirm`, or `prompt`, or on any request other than for its own
files and its declared session files. A second document load, including a navigation to another path on the
scene origin, stops the scene; a bundle routes inside one document (for
example by URL hash). A scene MUST NOT rely on running while it is hidden:
the platform can throttle timers and stop animation frames in a hidden
frame.

#### Showing and hiding

A host shows an approved installation in its **effective view**, which it
decides in this order:

1. A local decline or end of the installation wins: nothing is mounted, and
   no view event changes that.
2. With no local decision, the host asks the user, whatever the view. A view
   event never loads an unapproved installation.
3. Otherwise the projected view (see [Scene view](#scene-view)) applies,
   unless the user chose a view locally more recently. A local choice (the
   host's own controls, or the scene's `minimize()`) is recorded with the
   sequence of the latest durable event and the turn that was active, if any.
   A later `setSceneView` overrides it only when the event is idle output or
   belongs to another turn than the one active when the user chose. The
   user's choice holds for the rest of that turn. A local choice is page
   state; after a reload the projected view applies.

Except when revoking direct microphone access, hiding a scene MUST NOT unmount it. The host keeps the frame, its channel,
and its memory, removes it from the screen, and keeps forwarding the events
the scene may receive and each `hostContextChanged`. A hidden scene MUST NOT send commands or save files:
the host refuses both, and answers an open file question as declined when
the scene is hidden. The bridge keeps its own visible state and changes it
at once: when a host accepts a `minimize`, the scene is hidden for the
bridge before the host answers `viewResult`, even if the host's UI updates
later, so a command or file request posted after `minimize` is refused. Only
the host's next `status` with `visible: true` shows the scene to the bridge
again. A retained frame shows the same document without reloading.
If hiding revoked microphone access, the host MUST mount a fresh ordinary
sandbox without microphone access and complete the usual handshake and
replay before showing the scene again. In-memory state is lost.

Only one installation is mounted at a time: a replacement, a removal, or a local
end disposes the frame, hidden or not. A host MUST NOT forward
`setSceneView` to the scene; it is lifecycle, like `setScene`.

#### The bridge

The bridge is the local channel between a host and one mounted scene. Its
messages are not Portal events and never reach the wire.

**The served document.** A host MUST put a trusted bootstrap script before
the first byte of untrusted source. For a one-document scene the served
document is:

```
<!doctype html><html><head><meta charset="utf-8"><script>BOOTSTRAP</script></head><body>SOURCE</body></html>
```

where `SOURCE` is the scene's `html`, unchanged, and `BOOTSTRAP` is the
bootstrap. For a bundle, the host serves the entry with the bootstrap script
in front of it: the entry's `text`, or for a `file` entry the bytes of its
pinned version. The source is not rewritten or sanitized; the response
policy and the sandbox are the boundary. The bootstrap MUST NOT contain the
text `</script>`, so the untrusted bytes cannot start inside it.

**Connecting.** After the frame's first load the host posts one window
message `{ type: "connect", generation }` to the frame, with one
`MessagePort` transferred. `generation` is a string the host makes for this
mount. The bootstrap MUST accept exactly one such message: one whose source
is its parent window, that carries a port and a string `generation`. It then
stops listening for window messages and posts `ready` on the port. Every
later message, in both directions, goes over the port and carries `v: 1` and
that `generation`. A host MUST drop any message from the port whose `v` is
not 1, whose `generation` is not the current one, or that does not match the
schemas below, whether or not the document used the bootstrap.

**Host to scene:**

| `type` | Fields | Meaning |
| --- | --- | --- |
| `init` | `sceneId`, `initialState`, `hostContext` | Sent once, after `ready`, before any `event`. `hostContext` is an object; see [Safe area](#safe-area). |
| `event` | `event` (an AgentEvent), `replay` (boolean) | One event the scene may receive: a durable event, or, while the scene is live, a `textDelta` (see [Live text deltas](#live-text-deltas)). The host first sends the replay of the log (`replay: true`), then live events (`replay: false`). It MUST NOT forward `setScene`, `setSceneView`, `removeScene`, a `sceneRejected` echo, `fileAdded`, `fileRemoved`, or an `addFile` or `removeFile` echo. |
| `fileAdded` | `path`, `sha256`, `size`, `mimeType`, `replay` (boolean) | One `fileAdded` event for a path under an allowed prefix of [declared file access](#declared-file-access), with the fields of its payload. The host sends these in log order among the `event` messages, with the same `replay` rule. A scene without declared file access gets none. |
| `fileRemoved` | `path`, `replay` (boolean) | One `fileRemoved` event for a path under an allowed prefix, by the same rules as `fileAdded`. |
| `replayEnd` | — | The replay is complete. |
| `status` | `mode`, `busy`, `visible` | `mode` is `replay`, `readOnly`, or `live`; `busy` is true while the host will not send a command for the scene (for example while a turn is active); `visible` is false while the scene is hidden. |
| `hostContextChanged` | `hostContext` | A partial host context that holds only the members that changed. Sent after `init`, only when a value changes, also while the scene is hidden. See [Safe area](#safe-area). |
| `commandResult` | `requestId`, `status`, `code?`, `sequence?` | Answer to `custom`. `status` is `accepted` (with the echo's `sequence`), `rejected` (with the protocol error `code` or a host code), or `indeterminate`. |
| `fileResult` | `requestId`, `status`, `code?`, `name?` | Answer to `saveFile`. `status` is `saved` (with the saved `name`), `declined` (the user's answer), or `refused` (the host's, with `code`). |
| `viewResult` | `requestId`, `status`, `code?` | Answer to `minimize`. `status` is `hidden` or `refused`, with `code` `not-live` or `not-visible`. |
| `linkResult` | `requestId`, `status`, `code?` | Answer to `openLink`. `status` is `opened`, `declined` (the user's answer), or `refused` (the host's, with `code`). |

**Scene to host:**

| `type` | Fields | Meaning |
| --- | --- | --- |
| `ready` | — | The bootstrap accepted the port. |
| `replayed` | — | The scene saw `replayEnd`. |
| `custom` | `requestId`, `name`, `data` | Ask the host to send one `custom` command. `requestId` and `name` follow the scene identifier rules; `data` the scene JSON rules (see [Scene limits](#scene-limits)). |
| `saveFile` | `requestId`, `name` | Ask the host to save one file; see [Saving a file](#saving-a-file). `name` is a string of at most 255 bytes (`SCENE_FILE_NAME_MAX_BYTES`) and may be empty. The bytes travel beside the JSON envelope as the transferred `ArrayBuffer` `bytes` of the same posted message. |
| `minimize` | `requestId` | Ask the host to show the conversation instead of the scene. |
| `openLink` | `requestId`, `url` | Ask the host to open a URL outside the scene; see [Opening a link](#opening-a-link). `url` is a non-empty string of at most 4,096 bytes (`SCENE_LINK_URL_MAX_BYTES`). |

**`window.scene`.** The bootstrap defines a frozen `window.scene` object:

| Member | Meaning |
| --- | --- |
| `onInit(fn)` | `fn(initialState)`, once, before replay. |
| `onEvent(fn, options?)` | `fn(event, replay)` for each forwarded event: first the replay of the log, then live events. Unless `options.transient` is `true`, `fn` receives durable events only. With `{ transient: true }` it also receives each forwarded `textDelta` (see [Live text deltas](#live-text-deltas)). A scene under a host that forwards no deltas receives none. |
| `onFileAdded(fn)` | `fn({ path, sha256, size, mimeType }, replay)` for each `fileAdded` message. The file is at `files/<path>` under the installation's base. |
| `onFileRemoved(fn)` | `fn({ path }, replay)` for each `fileRemoved` message. |
| `onStatus(fn)` | `fn({ mode, busy, visible })` on each `status`. |
| `hostContext` | Read-only. The current host context, `{ ui: { safeAreaInsets: { top, right, bottom, left } } }`, merged from `init` and each `hostContextChanged`. All zeros before `init`. |
| `onHostContextChanged(fn)` | `fn(hostContext)` after each `hostContextChanged` is merged, with the merged host context. Not called for `init`: the bootstrap sets `hostContext` from `init` before the `onInit` handlers run, so a scene reads `scene.hostContext` there. |
| `send(name, data)` | Posts `custom`. Resolves `{ sequence }` on ACCEPTANCE. Rejects with `scene-not-connected` before connection, `not-visible` while hidden, `not-ready-or-busy` unless the mode is `live` and not busy, or with the result's `code` (a protocol error code, `duplicate-request`, or `delivery-indeterminate`) or `status`. |
| `saveFile(name, bytes)` | Posts `saveFile` with a copy of the bytes. Resolves `{ name }` when saved; rejects with `not-live` unless live, `not-visible` while hidden, `declined`, or a refusal code below. |
| `minimize()` | Posts `minimize`. Host-local: no command, no event, nothing reaches the agent; the host treats it as the user's own choice. Resolves when the scene is hidden (from then on, `send`, `saveFile`, and `openLink` are refused); rejects with `not-live` or `not-visible`. A scene cannot show itself. |
| `openLink(url)` | Posts `openLink`. Host-local, like `minimize`. Resolves when the host opened the URL; rejects with `not-live` unless live, `not-visible` while hidden, `declined`, or a refusal code below. |

The bootstrap starts in mode `replay`, busy, and visible, and updates these
from each `status`; a `viewResult` with `hidden` makes it hidden. It starts
with all four safe-area insets at zero, and updates them from `init` and
each `hostContextChanged` (see [Safe area](#safe-area)). The SDK's
`SCENE_BOOTSTRAP_SOURCE` is the reference bootstrap; a host MAY serve its own
if it behaves the same.

**Links in the document.** The frame cannot open a tab, and a navigation of
the frame replaces the approved document, so the bootstrap turns link clicks
into `openLink`. It MUST:

1. Note each `click`, and each `auxclick` with the middle button, whose
   target is inside an `<a href>` or `<area href>`, with a capture listener on
   `window` that it registers before any scene code runs. It resolves the
   `href` against the document's base URL.
2. Leave alone a link to a fragment of the same document (same origin, path,
   and query, with a fragment) and a `javascript:` link.
3. Decide when the bubble phase reaches `window`, or, if a scene handler stops
   propagation first, in the microtask after that handler. If the event's
   default action was prevented by then, do nothing: the scene handled the
   click. Otherwise prevent the default action, and, when the URL is on
   another origin than the document's URL, call `openLink` with it. A link to
   the scene's own origin does nothing.
4. Replace `window.open(url)` with a function that calls `openLink` with the
   resolved URL and returns `null`.

A scene that handles link clicks itself calls `preventDefault()` on the event
before it reaches `window`'s bubble listeners, for example in a listener on
`document` or on the element.

**Bounds.** A host MUST bound what it reads from the port: a JSON envelope of
at most 66,560 bytes (`SCENE_MESSAGE_MAX_BYTES`: the 65,536-byte custom data
bound plus a 1,024-byte envelope allowance), a rate limit, one command in
flight, one file request in flight, and one link request in flight. A host
reports acceptance of a command, never its success.

**Note:** Agency's web host stops a scene that sends more than 20 messages
in a second.

##### Live text deltas

While a scene is live, the host MAY also forward a
`textDelta` in an `event` message, with `replay: false`, so that the scene can
show a reply as it is written. This is the only transient event type a scene
can receive; the host MUST NOT forward `thinkingDelta` or `catchUp`.

- A transient event has no `sequence`. The host MUST NOT forward a delta
  during replay or to a `readOnly` scene, and MUST NOT store or replay one.
- Durable events and deltas go to the scene in the order the host received
  them.
- The host MUST NOT forward a message's deltas unless it forwarded that
  message's `messageStart` while the scene was live and forwards the first
  delta of that message that it receives, so a scene never sees a message
  start in the middle. The host SHOULD forward every later delta of that
  message that it receives, with none skipped.
- `messageEnd.content` stays canonical. A scene SHOULD replace any text it built
  from deltas with it.
- A relay MAY drop transient events (see [Durable vs
  transient](#durable-vs-transient)), so a scene MUST NOT rely on the deltas
  being complete.

#### Safe area

A host may draw a bar over the scene, such as an input box, a permission
prompt, or an ad. The host tells the scene how much of each edge that bar
covers, so the scene can keep its own controls clear of it. The idea and
the name `safeAreaInsets` come from MCP Apps host context (`hostContext` in
the `ui/initialize` result, `ui/notifications/host-context-changed`). The
shape is not the same: MCP Apps puts `safeAreaInsets` directly on
`hostContext`, and Portal puts it under `hostContext.ui`. The envelope is the
bridge's own.

**Host context.** `hostContext` is an object. It has one member today:

- `ui`: an object that holds facts about the host's user interface around
  the scene. A later fact about the host's user interface goes in `ui` too.
  It has one member today:
  - `safeAreaInsets`: `{ top, right, bottom, left }`, each a finite number
    greater than or equal to 0, in CSS pixels. Each side is the distance
    from that edge of the frame that the host's overlay covers.

A host MUST send `hostContext` in `init`, with `ui` and
`ui.safeAreaInsets`. A host that draws nothing over the scene sends zeros:

```json
{"v":1,"type":"init","generation":"g1","sceneId":"s1","initialState":{},"hostContext":{"ui":{"safeAreaInsets":{"top":0,"right":0,"bottom":21,"left":0}}}}
```

After `init`, a host sends `hostContextChanged` when a value changes, and
only then, also while the scene is hidden. Its `hostContext` holds only the
members that changed. A host MUST NOT send `hostContextChanged` before
`init`.

```json
{"v":1,"type":"hostContextChanged","generation":"g1","hostContext":{"ui":{"safeAreaInsets":{"top":0,"right":0,"bottom":85,"left":0}}}}
```

**Merging.** The bootstrap merges each `hostContextChanged` into its current
host context, member by member, and merges `ui` into the current `ui` key by
key. A member or a `ui` key that is not present keeps its current value. So
a `ui` without `safeAreaInsets` keeps the current insets, and a `ui` that is
not an object changes nothing. A `ui.safeAreaInsets` that is present is the
whole object, all four sides. The bootstrap ignores members and `ui` keys it
does not know, and treats a side that is not a finite number greater than or
equal to 0 as 0. With no `hostContext.ui.safeAreaInsets` in `init`, the
insets are zeros.

**CSS.** The bootstrap sets four custom properties on the document element:

- `--scene-safe-area-inset-top`
- `--scene-safe-area-inset-right`
- `--scene-safe-area-inset-bottom`
- `--scene-safe-area-inset-left`

Each is a `<number>px` value. Each is `0px` from the moment the bootstrap
runs. The bootstrap updates them on `init` and on each `hostContextChanged`,
before it calls the handlers. So a scene with no script can use them, for
example `padding-bottom: var(--scene-safe-area-inset-bottom, 0px)`. MCP Apps
defines no CSS variable for the safe area, so these names are Portal's own.
They copy the browser's `env(safe-area-inset-*)`.

**Rules for the host:**

- The insets MUST cover everything that the host draws over the scene,
  hit areas included. Text or controls outside the visible bar that still
  take pointer events count.
- The insets describe the host's overlay at rest. A transient, taller
  overlay, such as a prompt, MAY cover more of the scene for a short time
  with no change to the insets.
- When an on-screen keyboard opens and the host moves its overlay up over
  the scene, the insets do not change. The bridge does not report the
  keyboard height.
- A host that draws nothing over the scene sends zeros. A scene that
  ignores the insets keeps working: the overlay covers its edge.

**Compatibility.** Bridge messages are not Portal events and never reach the
wire, so host context is not a wire change. The host serves the bootstrap,
so the bootstrap and the host are always the same version. But scene code
written for this API can run under an older host. There it finds
`scene.hostContext` undefined and no custom properties. A scene SHOULD
check for `scene.hostContext` before it uses it, and SHOULD give each
custom property a fallback, as in `var(--scene-safe-area-inset-bottom, 0px)`.

#### Opening a link

A scene cannot open a tab or navigate the page. It can ask the host to open
a URL, and the user decides. `openLink` is host-local: it never reaches the
agent, adds nothing to the log, and starts no turn. A request proves nothing
about a click: scene code can post it at any time, and the bootstrap's
link handling is a convenience, not a control. The host's question to the
user is the only decision. The one exception is a page of the host's own
that it lets scenes open (see [Host pages](#host-pages)).

A host that opens links MUST:

1. Accept a request only from a scene in `live` mode (`not-live`) that is
   visible (`not-visible`), one request at a time (`busy`).
2. Refuse, as `invalid-url` and without asking the user: a URL that does
   not parse as an absolute URL, unless it is a host page request (see
   [Host pages](#host-pages)); a scheme other than `https:` or `mailto:`
   (`SCENE_LINK_SCHEMES`); an `https:` URL with a user name or a password
   (the text before an `@` can pose as a host name); and a URL on one of the
   host's own origins, the app and the scene origin, where a GET can act
   with the user's session.
3. Ask the user in host-owned UI before anything opens, showing the agent's
   name from the host's own records and the destination host name in its
   ASCII (punycode) form. It SHOULD also show the full URL, because the URL
   can carry data the scene saw. Closing the question is a decline.
4. Open the URL from the user's action in that UI, never from scene code, in
   a new top-level browsing context with no opener and no referrer (on the
   web, `noopener` and `noreferrer`). A native host opens it in the system
   browser or in a browser view that shares no storage with the app.
5. Ask every time. A host MUST NOT remember an answer for a site: a top-level
   navigation carries the user's own session on that site, and each URL can
   carry different data. A link to a declared origin (see
   [Declared egress](#declared-egress)) is asked about too, because a
   request from the scene carries no such session.
6. Refuse further requests from an installation after three declines in a
   row (`blocked`); a refusal between them does not reset the count.

A host that cannot open links answers `refused` with `unsupported-host`.

The SDK's `sceneLinkTarget` implements rule 2.

##### Host pages

A host MAY name some of its own pages that a scene can open without a
question, such as an agent's page. A scene asks for one with a path in
`openLink`, not an absolute URL, so the same scene works on every
deployment of a host. A host page request:

- starts with one `/`, resolves on the host's app origin, and has no query
  and no fragment, not even an empty `?` or `#`. It has no tab or newline,
  which a URL parser drops, and its second character is not `/` or `\`,
  even when the host named after it is the app's own. Its normalized path also
  starts with one `/`: dot segments can turn `/..//other.example/` into
  `//other.example/`, which a router reads as another host. The SDK's
  `sceneHostPath` implements this check and returns the normalized path,
  which is what the host opens.
- names a page where a GET changes nothing for the user: it shows a page
  and starts no action, payment, or message. The host decides which pages
  qualify; a path that names no such page is refused as `invalid-url`,
  without asking.

For a host page request, a host that has host pages MUST apply rule 1 and
MUST NOT ask the user. It moves to the page in the same browsing context
(on the web, a navigation inside the app), and answers `opened` when the
move starts. The scene can end as the conversation leaves the screen. Rules
3 to 6 do not apply: the path goes only to the host, which already holds
everything the scene sees, and a page that changes nothing on a GET gives a
scene no way to act for the user. A host without host pages refuses every
path as `invalid-url` under rule 2.

A scene can call `openLink` at any time, so it can move the user away from
the conversation without a click. The user can return with Back. A host
SHOULD name only pages that a user expects to reach from a scene.

#### Saving a file

A scene cannot download. It can ask the host to save a file, and the host,
not the scene, decides what is saved. `saveFile` is host-local: it never
reaches the agent, adds nothing to the log, and starts no turn.

A host that saves files MUST:

1. Accept a request only from a scene in `live` mode. Stored history cannot
   save (`not-live`). A hidden scene cannot save (`not-visible`). One request
   at a time (`busy`).
2. Refuse an empty file, and a file larger than 104,857,600 bytes (100 MiB,
   `SCENE_FILE_MAX_BYTES`) (`too-large`).
3. Decide the type **from the bytes**, and ignore anything the scene says
   about the type. v1 saves exactly five types, checked in this order; all
   other content is refused (`unsupported-type`) and the user is not asked:

   | Type | The bytes must | Saved as |
   | --- | --- | --- |
   | PNG | start with `89 50 4E 47 0D 0A 1A 0A` | `image/png`, `.png` |
   | JPEG | start with `FF D8 FF` | `image/jpeg`, `.jpg` |
   | PDF | start with `%PDF-` at byte 0 and hold `%%EOF` in the last 1,024 bytes | `application/pdf`, `.pdf` |
   | MP4 | be top-level boxes that tile the file exactly, the first `ftyp` with a major brand of `isom`, `iso2`, `iso4`, `iso5`, `iso6`, `mp41`, `mp42`, `avc1`, or `dash`, and one of them `moov` | `video/mp4`, `.mp4` |
   | MP3 | be an optional ID3v2 tag, then MPEG audio Layer III frames that tile the rest of the file exactly, then an optional 128-byte ID3v1 block | `audio/mpeg`, `.mp3` |

   A signature at any offset other than 0 does not count. In an MP4, a box
   size of 0 means "to the end of the file", a size of 1 means that a 64-bit
   size follows, and a box whose size is smaller than its header or that
   ends past the file refuses the file.

   In an MP3, an ID3v2 tag is `ID3`, two version bytes, one flags byte, and a
   4-byte syncsafe size, with 10 more bytes when the footer flag (`0x10`) is
   set. An ID3v1 block is 128 bytes that start with `TAG`, at the very end. A
   frame header has 11 sync bits set, a version other than reserved (`01`),
   the layer bits of Layer III, a bitrate index other than 0 (free format) and
   15, and a sample-rate index other than 3. The frame is
   `floor(144 × bitrate ÷ sampleRate) + padding` bytes long for MPEG-1, and 72
   in place of 144 for MPEG-2 and MPEG-2.5. Any other byte, a short last
   frame, or a file with no frame refuses the file. The host saves the scene's
   original bytes, tag included.
4. Build the saved name so that only the base name of the suggestion is
   kept, the scene can never choose the extension, and the name cannot leave
   the download folder or hide a second extension. The extension is always
   the detected type's. A host SHOULD use this algorithm, so that the same
   suggestion saves under the same name in every host:
   1. Keep the text after the last `/` or `\`.
   2. Normalize to NFC.
   3. Remove every control character (`Cc`), every format character (`Cf`,
      which includes the bidirectional controls), and `<`, `>`, `:`, `"`,
      `|`, `?`, `*`.
   4. Remove everything from the first `.` on, so every extension the scene
      wrote goes.
   5. Trim whitespace, keep the first 80 UTF-16 code units
      (`SCENE_FILE_NAME_MAX_LENGTH`), and trim again.
   6. If the result is empty, or is a reserved device name (`con`, `prn`,
      `aux`, `nul`, `com` or `lpt` followed by a digit, in any case), use
      `scene-file`.
   7. Append `.` and the detected type's extension.
5. Check the content past its signature, because a file can match a
   signature and still carry other data or be malformed on purpose. For PNG
   and JPEG a host MUST decode the image and save its own encoding of the
   decoded pixels, and MUST refuse an image that does not decode or that has
   more than 50,000,000 pixels (`invalid-file`). For MP4 a host SHOULD
   confirm that its media stack reads the file and refuse one that it cannot.
   A host cannot clean a PDF; it MUST tell the user that it did not inspect
   the content.
6. Ask the user in host-owned UI before anything is written, showing the
   agent's name from the host's own records, the name it will save under,
   the detected type, and the size. Closing the question is a decline. The
   write starts from the user's action in that UI, never from scene code.
7. Refuse further requests from an installation after three declines in a
   row (`blocked`); a refusal between them does not reset the count.
8. Save through the platform's normal download path, so that the platform's
   own protections (quarantine, reputation checks) apply.

The refusal codes are `not-live`, `not-visible`, `busy`, `too-large`,
`unsupported-type`, `invalid-file`, `blocked`, and `unsupported-host`. A host
that cannot save files answers every request `refused` with
`unsupported-host`. A scene MUST handle every refusal; `saveFile` is a
convenience for the user, never a channel the scene can depend on.

`saveFile` gives a scene one new power, which the approval question states:
it can offer the user a file, and that file can hold anything the scene can
see, including the messages of the conversation. It cannot write without the
user's answer, cannot choose the file's type, and cannot reach a path.

## HTML snippets

An `html` content block carries markup that a client renders as a bounded,
**inert display card**: richer display than text, without a bespoke UI per
agent. It is a VIEW: there is no interaction back-channel, so the user
responds by prompting (a normal turn), and the markup runs no scripts. It
appears anywhere content blocks do. This section is the single normative
home of the snippet rules; [`HTML_SNIPPETS.md`](HTML_SNIPPETS.md) is a
non-normative guide for agent authors and host implementers.

**The block.** `{ type: "html", html?, url?, sha256?, title?, height? }`
carries EITHER inline `html` OR a `url` (exactly one, non-empty):

- **Inline** — the markup rides in the event, at most 65,536 bytes (UTF-8,
  not UTF-16). The log replays it in full on every hydration, hence the cap;
  larger content belongs behind a `url` or in a `resource` block.
- **By reference** — `url` is a URL from which the client may fetch the
  markup. The asset MUST be immutable — the bytes at that URL never change —
  so the log remains a faithful record of what was shown. `sha256`, when
  present, is the lowercase hexadecimal SHA-256 (64 digits) of the asset's
  bytes.
- `title` is a label: the frame title for accessibility and the card
  heading. `height` is the desired height in CSS pixels, a request that the
  client clamps.

**Untrusted.** The markup is untrusted: authored by the agent and, for a
remote agent, by an arbitrary third party. A client MUST check the block
rules (one non-empty source, the byte cap, a positive integer height, a
64-digit lowercase hex `sha256`) before rendering, because remote agents and
hand-written events bypass any SDK.

**Isolation.** A rendering client MUST isolate the markup in an
opaque-origin frame with an **empty** sandbox (`sandbox=""`: no
`allow-scripts`, no `allow-same-origin`, no forms, popups, top navigation, or
downloads), and MUST apply a content security policy at least as strict as:

```
default-src 'none'; connect-src 'none'; img-src data: blob:; media-src data: blob:; font-src data:; style-src 'unsafe-inline'; form-action 'none'; base-uri 'none'
```

For inline `html` the client renders through `srcdoc` and delivers the
policy in a `<meta>` element that precedes the markup. With no scripts there
is no scripted egress or navigation, so the no-network property is sound
rather than aspirational. A client that cannot meet these requirements MUST
NOT render the markup, framed or raw, and SHOULD render a text fallback (for
example the `title`).

**By-reference rendering.** A client MUST frame a `url` (through `src=`)
only when the URL is on an origin that the client controls or is configured
to trust as a snippet host (see below). It MUST NOT frame any other URL — an arbitrary agent-supplied
URL would forfeit the policy and isolation guarantees — and SHOULD render a
placeholder instead. When the block carries `sha256`, the client MUST NOT
render the asset unless it has established that the bytes it renders have
that digest: by hashing them, or because its trusted snippet host addresses
assets by their SHA-256 and the URL names that digest.

**Bounds.** The inline card MUST be at most 500 × 500 CSS pixels; content
beyond scrolls inside it. The bound blunts in-box UI spoofing inside the
transcript, where agent markup sits among native messages. A client MAY offer
a larger **expanded view** that the user opens from the card. An expanded
view MUST keep the same sandbox and policy, MUST keep the distinct
"generated content" chrome with an always-present close control, and MUST
open only on the user's action, never by the block itself.

**Presentation.** A client MUST frame snippets as untrusted, with chrome
that marks them as generated content. Snippets render inert everywhere,
including read-only history.

**No interaction.** An `html` block is display only; a client MUST NOT
execute it or expose any callback from it to the agent. Anything the user
wants to communicate is an ordinary `prompt`. Interactive content is a scene
(see [Scenes](#scenes)), not this block.

**Snippet hosts.** A snippet host is an origin that serves by-reference
snippets and that a client is configured to trust. A snippet host that a
client frames from MUST:

- serve from a dedicated origin, distinct from the app's, that sets and
  reads no cookies;
- keep every asset immutable for at least as long as the logs that
  reference it are retained;
- serve each asset as `text/html; charset=utf-8` with the policy above plus
  `sandbox` (without `allow-scripts`) and `frame-ancestors <app origins>` as
  response headers, and `X-Content-Type-Options: nosniff`;
- serve the stored bytes unchanged.

How assets are uploaded and addressed is host-specific.

**Note:** Agency's snippet host addresses each asset by the SHA-256 of its
bytes: `GET /s/<64 lowercase hex>` serves it, and `PUT /s/<64 lowercase hex>`
stores it, only for the platform's own credential and only when the body's
SHA-256 equals the key. Its clients frame only URLs of that exact form, with
no query or fragment, whose digest equals the block's `sha256` when present.
A remote agent cannot hand out a URL on the platform's host, so its snippets
stay inline (or the platform re-hosts them).

## Security considerations

- **Agent content is untrusted.** Messages, tool output, notices, snippets,
  and scene source are authored by the agent, and for a remote agent by an
  arbitrary third party. Clients render text as text, isolate markup as
  [HTML snippets](#html-snippets) requires, and run scenes only after
  approval, under [Scene host requirements](#scene-host-requirements).
- **Replayed history is a claim.** A log supplied on hydration or forking
  carries the caller's authority, not the agent's. A caller can edit
  history; an agent MUST NOT treat hydrated content as its own past
  decisions for authorization purposes. Logs are not tamper-evident in v1.
- **Approval cards are claims.** An approval `card` in a `blocked` event is
  written by the agent. A client shows it as what the person approves only
  when a host it trusts vouches for it (see [Blocks](#blocks), "A card is
  the agent's claim").
- **Senders are claims.** `sender` is not authentication. A proxying host
  drops client-supplied senders, and the `scene` sender is assigned by the
  engine; neither makes a command a human action or authorizes a
  privileged operation.
- **Credentials stay in the transport.** Credentials MUST NOT appear in
  command or event payloads, and a scene origin and a snippet host carry no
  ambient credentials.
- **Sign-in belongs to the client.** The client opens the authorization
  server's page in its own chrome, from the agent's protected-resource
  metadata. A sign-in form drawn by an agent, in a message, a snippet or a
  scene, is a phishing surface, and a URL in agent content is not a sign-in
  page.
- **The resource check stops impostors.** An agent can name any
  authorization server and any resource. A client that skipped the check in
  [Protected-resource metadata](#protected-resource-metadata) would have the
  user sign in on a genuine service's page and give the impostor a token
  that the genuine agent accepts. The check works only if authorization
  servers issue tokens for the requested resource (see [Tokens](#tokens)).
- **No token passthrough.** A token that reaches an agent is for that agent
  only. An agent that forwarded it would let any service it calls act as
  the user at the agent.
- **One reading of a session ID.** A token check in front of an agent that
  reads `%30` and `0` as different sessions, when the agent reads them as
  one, lets a request reach a session bound to another user. The session ID
  rule removes the difference.
- **A host can read a signed-in conversation.** A host that carries the
  stream, or holds the log for an `events` agent, sees the user's account
  data. An agent whose operator cannot let a third party hold that data uses
  `hydration: "none"` and keeps the log itself. The protocol has no way to
  hide events from the host that carries them.
- **Checkpoint summaries are context, not instructions.** A summary is
  model-written text about the past. Checkpoint `data` is visible to every
  authorized stream reader and is not a secret store.
- **Reasoning is recorded.** `thinkingEnd` stores a model's reasoning in the
  durable log for audit. Hosts SHOULD give it the same protection as the
  conversation.
- **Resource bounds.** Servers bound command bodies, session bodies, scene
  events, checkpoint fields, and bridge messages, and refuse oversize input
  before parsing it (see [Errors](#errors)). A relay or store sizes its
  per-event limit from `SCENE_EVENT_MAX_WIRE_BYTES`, and from
  `SCENE_STORED_EVENT_MAX_WIRE_BYTES` where it carries a stored log.
- **Retries cannot run twice.** Idempotency by `commandId`, and the ID floor
  for covered commands, keep an ambiguous retry from executing a command a
  second time. The future-clock bound keeps one writer from raising the
  floor past every other writer's IDs.
- **Durability before acknowledgement.** A host that is the recovery source
  persists an input echo before it acknowledges, so an acknowledged command
  is never lost on revival.
- **Residual snippet egress.** A user-clicked link in a snippet navigates
  the frame itself; no sandbox token or policy directive stops a frame from
  navigating itself. The click leaks the user's address, user agent, and
  timing, but no page data (nothing dynamic exists). Clients set
  `referrerpolicy="no-referrer"` on the frame.
- **Residual scene egress.** The scene response policy and the parent's
  `frame-src` deny HTTP(S) loads, connections, form posts, and off-origin
  navigation, other than to the installation's declared origins, but two
  paths stay open, and no sandbox token or policy
  directive closes them. A `WebRTC` peer connection sends its connectivity
  checks from the document, with bytes the scene chooses, in every tested
  browser (the CSP3 `webrtc` directive is not enforced). A `dns-prefetch`
  hint can resolve a name the scene chooses. A host MUST NOT tell the user
  that a scene cannot reach the network, and an agent MUST NOT put a secret
  into a scene on the assumption that it cannot leave.
- **Declared egress.** A scene with declared origins can send anything it
  sees to them, at any time, with no further question. The approval question
  names them, a host can narrow them to its own policy, and a replacement
  that changes them asks again. Only local and IP destinations are refused
  by the protocol; whether a public origin is trustworthy is the user's and
  the host's decision.
- **Declared file access.** A scene with declared prefixes can read every
  current file under them, including files added after approval, and can
  send what it reads to its declared origins. The approval question names
  the prefixes, and the user's uploads are readable only when a scene names
  `uploads/`, as a `file` entry or under `files/`. A request outside the
  prefixes gets `404`, whether or not the file exists. A host never serves
  an upload with an active type, so the user's bytes do not run as scene
  code.
- **Scene links.** `openLink` lets a scene send the user to a URL that can
  carry anything the scene sees, in its path or query. The host asks the
  user for each link, shows where it goes, and opens it with no opener and
  no referrer. The bound on the URL limits what one approved click sends.
  A host page request is not asked about: its path goes only to the host,
  it has no query, and the page it names changes nothing on a GET.
- **Scene file saving.** `saveFile` lets a scene offer the user a file that
  can hold anything the scene sees. The host decides the type from the bytes,
  re-encodes images, names the file, and asks the user every time.
- **Session files are untrusted.** An upload is the user's content and an
  output is the agent's; either can be crafted to look like another type.
  A client takes the type from the `fileAdded` event, never runs a file as a
  document on its own origin, and sends `nosniff` (see
  [Showing a file](#showing-a-file)).
- **References stay in their session.** A `files:` reference resolves only
  against `fileAdded` events earlier in the same log, and a pin must name a
  version announced there. A hash taken from another session reaches
  nothing. A file route serves only versions that its own session
  announced, and only bytes stored for that session: a log is the caller's
  claim, so a forged `fileAdded` with another session's hash in a hydrated
  or forked log reads nothing (see [File routes](#file-routes)).
- **Uploads are separate from outputs.** Only the user adds files under
  `uploads/`, and only at a path that the upload route chose, so an
  `addFile` cannot put the user's bytes over an agent output. Only the
  user's files can be removed by `removeFile`. An agent cannot replace an
  upload with its own bytes under the same path.
- **Pending uploads count toward the quota.** The upload route counts the
  uploads that no `addFile` has added yet, and `addFile` checks the quota
  again, so many uploads cannot go over the quota together.

## Conformance

### Conformance levels

Portal has a required core and optional levels. An implementation states
which levels it implements; an agent advertises each optional level as the
table says. Levels exist so that implementations can adopt features one at a
time. Every level is meant to have implementations on both sides; a level
being optional today does not mark it as permanent.

| Level | Agent requirements | Advertised by | Client requirements |
| --- | --- | --- | --- |
| **Core** | [Wire](#wire), [Sessions](#sessions), [Subscription and replay](#subscription-and-replay), [Hydration](#hydration) in the advertised mode, [Idempotency](#idempotency), [Errors](#errors), [Authentication](#authentication) when protected. | The card itself (`protocol`, `endpoint.sessions.hydration`). | Command retry with the same ID, no automatic retry of `POST /sessions` on `503 unavailable`, cursor persistence and dedupe, ignore-unknown rules, `system` sender handling. A client that signs users in meets [Authentication](#authentication); one that does not declines `authorization` requests. |
| **Files** | [Files](#files): the card's `endpoint.files`, the file routes, `addFile` and `removeFile`, file events, and the resolution of `files:` references. | The card's `endpoint.files`. | Resolve references by [Resolution](#resolution) and show files as [Showing a file](#showing-a-file) says. A client of an agent without `files` sends no reference, file command, or file request. |
| **Scenes** | [Scenes](#scenes): scene events, `custom` and `sceneRejected` commands, scene limits and adoption. `file` bundle entries and `fileAccess` also require Files. | `agent.features` contains `scene.v1`. | A client that runs scenes meets [Scene host requirements](#scene-host-requirements). A client that does not run scenes MUST NOT load scene source. |
| **Checkpoints** | Emitting and restoring [Checkpoints](#checkpoints). | No flag: a `checkpoint` event in the log. An events-mode agent without it refuses a log with a checkpoint (`409`). | Hold checkpoint events in the log like any other durable event. |
| **Cut seeds** | [Cut seeds](#cut-seeds). Requires Checkpoints. | `endpoint.sessions.cutSeeds: true`. | A client MAY send cut seeds to such an agent. |
| **ID floor** | [The ID floor](#the-id-floor). | `endpoint.sessions.timeOrderedIds: true`. | Clients MUST generate time-ordered IDs. |
| **HTML snippets** | Emitting `html` blocks within the [content block](#content-blocks) rules. | No flag. | A client that renders snippets meets [HTML snippets](#html-snippets); one that does not shows a fallback, never raw markup. |

The [Transcript projection](#transcript-projection) is a harness-level
contract, not a wire level: a harness either claims it and passes its
vectors, or builds its model input its own way.

### Conformance vectors

Shared test vectors pin the rules that two implementations must compute
identically. Each SDK runs every vector file in its test suite.

| File | Pins |
| --- | --- |
| [`canonical-json-vectors.json`](canonical-json-vectors.json) | [Canonical JSON and command identity](#canonical-json-and-command-identity): each case's `value` encodes to its `canonical` text and `digest` (key order, number spelling, escapes, empty and non-ASCII keys). |
| [`canonical-json-rejections.json`](canonical-json-rejections.json) | JSON texts whose strings or keys hold a lone surrogate; a canonical encoder MUST reject each. |
| [`scene-wire-vectors.json`](scene-wire-vectors.json) | [Scene limits](#scene-limits), [Scene bundles](#scene-bundles), [Declared egress](#declared-egress), and [Declared file access](#declared-file-access): scene events (`kind: "event"`) and scene command requests (`kind: "commandRequest"`), each marked `valid` or not. A `file` entry's reference is checked for its form only; its resolution needs the log. A vector with `stored: true` is not valid to emit, but a reader of a stored log keeps it (see [Scene bundles](#scene-bundles), "Old `{ base64 }` entries", and [Scene limits](#scene-limits), "Stored logs"). |
| [`auth-vectors.json`](auth-vectors.json) | [Authentication](#authentication), [Sign-in methods](#sign-in-methods) and the [session ID](#sessions) rule: `WWW-Authenticate` challenges and the Bearer parameters they carry, protocol roots, metadata URLs, authorization server metadata URLs, the resource check, the card's `endpoint.auth` (`cardAuthMethods`: each one marked `valid` or not, with the methods that a client reads from a valid one) and the deprecated flat `auth` (`cardAuth`), `authorization` request payloads, and session IDs. |
| [`card-vectors.json`](card-vectors.json) | [Agent card](#agent-card): cards in the block shape, in the deprecated flat shape and in both, each marked `valid` or not, with the card that a client reads from a valid one (`read`). |
| [`transcript-vectors.json`](transcript-vectors.json) | [Transcript projection](#transcript-projection): each case's `events` project to its `transcript`. |
| [`file-reference-vectors.json`](file-reference-vectors.json) | [File paths](#file-paths), [The `files:` reference](#the-files-reference), [References in plain text](#references-in-plain-text), [Resolution](#resolution), and [Upload names](#upload-names): paths marked `valid` or not; references that parse to a path and an optional pin, or fail; canonical forms; the references found in plain text; references resolved at a position in a small log, also from the file state at a cut; and upload names with the segment that each gives. |
| [`block-vectors.json`](block-vectors.json) | [Blocks](#blocks): `blocked` events, each marked `valid` or not, and for a valid block of kind `approval`, the payload that a client reads from it (`approval`), with its `card` when the card is well-formed. |
| [`file-session-vectors.json`](file-session-vectors.json) | [File routes](#file-routes) and [File commands](#file-commands): steps against an agent with files (uploads, file commands, the agent's own files, hydration, and reads), each with the answer it MUST get. They pin which `addFile` is accepted, the quota, and that bytes stay in their session. |

**Note:** the TypeScript SDK also ships `runConformance`, a black-box suite
that drives any live agent URL through the core obligations.

## Implementer's checklist

A minimal agent (server):

- Serve the card at the protocol root, with an `ETag`. Write `agent` and
  `endpoint`, and during the deprecation window also the flat members.
- If you front another agent: follow
  [Rules for an intermediary](#rules-for-an-intermediary).
- Allocate stable session IDs; assign contiguous sequences; retain the
  durable log (or support `events` hydration, adopting
  `max(lastSequence, last event)` as the counter).
- Echo every accepted command as exactly one input event; enforce
  `(sessionId, commandId)` idempotency with the canonical command digest.
- Refuse commands that break the content-block rules, and oversize bodies
  before parsing.
- Enforce one active turn; close every turn with `turnEnd`, including on
  cancel and error.
- Emit `toolCall` on every status transition; complete `input` on
  `pending`.
- On subscribe: snapshot-or-replay per the algorithm above, `catchUp` when
  a turn is active, atomic replay-to-live handoff, `409` on stale
  cursors.
- Allocate session IDs within the session ID rule, and answer any other
  session path segment with `404` without decoding it.
- If users sign in: publish protected-resource metadata and an `oauth`
  method in the card's `endpoint.auth`; check each token's audience; bind sessions to subjects; send an
  `authorization` request instead of failing a turn for want of a grant.
- If the agent has files: set the card's `endpoint.files`; serve the three file
  routes with `Range`, and only bytes stored for the session; emit
  `fileAdded` only after the bytes are readable; accept an `addFile` only
  for a pending upload of the session, within the quota; refuse a command
  whose `resource` reference does not resolve.
- If the agent waits outside the conversation: list `blocks` in
  `agent.features`; emit
  `blocked` before a call's terminal status, and send no `toolCall` event
  for the call after it; emit `unblocked` once per block; refuse a `recheck` that names no open block; check open blocks
  again, or close them, after an adoption.

A minimal interface (client):

- Read the card's blocks; read the flat members only for a block that is
  absent. Revalidate a kept card before a new session.

- Render text by appending deltas keyed on `(messageId, contentIndex)`;
  replace with `messageEnd.content` when it arrives.
- Upsert tool calls by `toolCallId`.
- Persist the highest consumed durable sequence; reconnect with it; dedupe
  by it. Persist the durable log itself if resuming `events`-mode agents.
- Retry indeterminate commands with the same `commandId`.
- On `503 unavailable` from `POST /sessions`, do not retry on your own;
  report it, and repeat the request only when asked, after `Retry-After`.
- Do not show `system` prompt echoes as messages; render other non-user
  senders as not the user's words.
- Treat unknown payload types, envelope fields, and `request` kinds
  defensively; decline unknown request kinds.
- If you sign users in: check the metadata's `resource` against the
  protocol root before you sign in; send `resource` on every authorization
  and token request; refresh on `error="invalid_token"`; answer
  `authorization` requests with the new token on the `respond`.
- If the agent has files: upload, then `addFile`, then refer to the file;
  resolve each `files:` reference at its position in the log; show broken
  references as missing files.
- If the agent advertises `blocks`: show open blocks from the log, and
  show a blocked call's outcome from its `unblocked` event. A host that
  resolves a block sends `recheck`.
