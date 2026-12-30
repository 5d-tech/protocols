# Agency host notes

Agency (by 5D) is one host of axe, and the first implementation of it. This document
collects what is specific to Agency: its policies, its product surfaces, and how its
implementation works. None of it is required of another host. The normative specs
are listed in [README.md](README.md); where a section here relates to one of them, it
says which.

## The agent file

Relates to [file-format.md](file-format.md).

- **Visuals.** Agency makes the agent's look from `visuals.creatorColor`: when it
  paints, an accessible ramp that keeps the hue gives the chat bubble, the text on
  it and the page behind the agent. Agency stores none of these derived colors, and
  it has no generated cover.
- **Model aliases.** Agency shows an alias's `description` under the alias in the
  launch dialog and in the conversation details. When an author names a
  `recommended` model id that Agency does not know and no capability is required,
  Agency warns at create time. Agency can serve `systemone` models through TypeSafe or OpenRouter.
- **MCP auth modes.** Agency's create flow supports only `auth: "oauth"` for an HTTP
  MCP requirement.
- **`version`.** Agency's pack and publish paths refuse a non-SemVer `version`.
  Agency's stored manifests from before that rule keep parsing.
- **`network`.** Agency enforces `network` as internet on or off, per sandbox:
  - **Internet on** (`"*"`, a retired host list, or the owner's choice): the
    guest has unrestricted egress.
  - **Internet off** (`"none"` or absent): the guest reaches only Agency's
    runtime ingress, one static IP that serves RT, the model broker and
    Agency's object proxy, and nothing else. It reads web pages through RT's
    `web_fetch`, when the session holds `web:fetch` or may request it.
  - **The owner may turn internet on at launch** for a `"none"` agent. The
    owner cannot turn it off for a `"*"` agent. The choice is a launch setting,
    not a capability grant: the sandbox keeps the mode it was created with,
    resumes and forks reuse it, and it cannot be asked for or revoked in the
    middle of a chat. `rt://info` reports it in its `network` section.
  - An "off" launch never falls back to a substrate that cannot enforce it.
  - Rollout: until enforcement is switched on, every Agency sandbox still runs
    with internet on, and the launch review says so.
- **`env.requires`.** Agency parses and stores it and does not enforce it yet.
- **Limits.** Agency's publish path enforces the caps of file-format.md §10.

## Model broker

Relates to [ModelBroker.md](ModelBroker.md).

- **Base URL.** Agency sets `PIC_TOKENS_URL` to `<platform>/api/tokens/v1`.
- **Catalog rows.** In `GET /models`, every catalog row has `owned_by: "agency"`.
  The list never names the upstream provider that serves a model.
- **Policy refusals.** `POST /chat/completions` can answer `403`, type
  `subscription_required`, when the pinned model is served through the user's own
  model subscription and the user has not connected (or must reconnect) it.
- **The chat request schema.** An `llm` alias whose pinned model is in
  Agency's catalog has a chat request schema
  ([ModelBroker.md](ModelBroker.md#the-chat-request-schema)). The `maximum` of
  `max_tokens`, `max_completion_tokens` and `reasoning.max_tokens` is Agency's
  limit for one request, the same value as `maxTokens` in `rt://info` (32,768
  today), for every model. `temperature` is from 0 to 2. Image parts are in the
  schema only for a model with `vision`, and function tools only for a model with
  `tool_use`. A model that is not in the catalog has no schema.
- **Routing.** Agency removes the `provider` field from a chat request before
  it sends the request upstream. Agency chooses the upstream route and its
  retention settings; an agent cannot choose them.
- **Runs launched before model aliases.** A run whose launch predates model
  aliases has no alias map. For it the broker serves the model that launch
  pinned, or the requested model when that launch pinned none.
- **Metering.** Usage is recorded per request under the pinned model's id and
  attributed to the run's user and chat. An upstream error records nothing.
- **Switches.** The person using a chat can switch the model of any `llm` alias
  between turns, by hand or with Automatic. A switch is refused while a turn
  runs.
- **Alias checks at publish.** When an agent is published (`aex publish`),
  Agency resolves every alias against its catalog, counting every model
  subscription as connected. A required alias that no model can satisfy refuses
  the publish with a `MODEL` issue that names the alias. An optional alias that
  no model can satisfy only warns. An edit in Agency's own agent form changes
  only `default`, so the other aliases warn instead of refusing: they passed
  this check when they were published.
- **Alias choices on triggers.** A webhook endpoint or a stream subscription can
  store a model for each alias with its launch selection. Agency checks each
  choice against the agent's current release when the endpoint or subscription
  is saved, with the same rules as a launch. At a triggered launch, a stored
  choice for an alias that a newer release no longer declares is dropped (with
  a warning in Agency's logs) instead of refusing the launch.

### The SystemOne route

Agency serves [SystemOne](ModelBroker.md#the-systemone-route) through
TypeSafe for text and JSON and through OpenRouter Decisions for models
including multimodal ones. The catalog controls the provider and model.
An upstream error gets the broker's own reply
([Errors](ModelBroker.md#errors)), never the upstream's body.

**Errors.**

| Status | `type` | When |
| --- | --- | --- |
| 400 | `invalid_request_error` | The body is not JSON, or it is not valid against the alias's request schema. `param` names the field. |
| 400 | `unknown_model_alias` | `model` is not a systemone alias or pinned id of this run. |
| 400 | `model_type_mismatch` | `model` names an `llm` alias, or the pinned model is not a `systemone` row. |
| 400 | `context_length_exceeded` | Agency found that the upstream refused the request because it is longer than the model's context window. The `message` contains `context_length_exceeded`. |
| 400, 413, 422 | `upstream_error` | The upstream refused the request for any other reason, or Agency did not find a context overflow in the refusal. |
| 404 | `model_alias_unavailable` | `model` names an optional alias the launch could not pin. |
| 429 | `upstream_error` | The upstream is rate limited. `Retry-After` is sent only when the upstream gave a delay in whole seconds, from 0 to 99,999. |
| 502 | `upstream_error` | The upstream answered with any other error. |
| 503 | `systemone_unavailable` | The pinned model's provider is not configured on the platform. |
| 504 | `upstream_timeout` | The upstream did not answer within 60 s. |

**Availability.** While Agency has no provider configured for systemone models,
those models are not served anywhere: launch treats them as unavailable, so a
required systemone alias fails the launch and an optional one becomes unavailable,
and this route answers `503`.

**Usage.** Each successful call is metered like a chat completion, with the
upstream's `input_tokens` and `output_tokens` as prompt and completion tokens. An
upstream error records nothing.

The broker MUST NOT log `state`, `questions`, or `answers`.

### The image routes

Relates to [ModelBroker.md](ModelBroker.md#image-routes).

> **Status.** Served since December 2026. The catalog has one image model,
> `flux-3.1-fast`, which can edit.

- **The provider.** Agency serves image models through fal.ai. The wire names
  neither fal nor the model's endpoint there, as chat does not name its
  upstream. The response has no `usage`, because the provider reports no token
  counts.
- **Fields.** Agency serves the fields of ModelBroker.md and no field of one
  model only. A request schema lists `quality`, `output_format` and `background`
  values only when the pinned model has them.
- **Limits.** `n` is at most 4. `POST /images/edits` takes at most 8 input
  images, or fewer when the pinned model takes fewer. An input image is at most
  16 MiB, and the input images of one request are at most 48 MiB together. The
  request schemas of an alias state these limits.
- **Input images.** A base64 `data:` URL, as the spec requires. Agency gives the
  provider the bytes of an input image, never a URL that the agent chose.
- **Size.** For a size that the pinned model cannot make exactly, Agency makes
  the size with the nearest aspect ratio, and of those the smallest that has at
  least the requested number of pixels (or the largest, when none has).
- **Several upstream calls.** When the pinned model makes fewer images for one
  call than `n`, Agency makes more calls and joins their images.
- **Time.** A request that is not complete after 240 s gets
  `504 upstream_timeout`. Agency continues a request that the provider already
  accepted, so a later request with the same `Idempotency-Key` gets `409`, the
  images, or the final error.
- **Idempotency.** Agency keeps the result of a request for 1 hour, and knows
  its key for 24 hours. A request with the key between those times gets `410`.
- **Safety.** Agency always runs the pinned model's safety checks, at a level
  that a request cannot change.
- **Metering.** Each request that succeeds is one usage record, priced for the
  images it returned and attributed to the run's user and chat. A request that
  is refused or fails records nothing, and an image that a safety check removed
  is not charged.
- **Logs.** Agency never logs `prompt`, the input images, or the images made.
- **No provider key.** While Agency has no key for the provider, image models
  are not served: launch treats them as unavailable, and the image routes answer
  `503`, type `images_unavailable`.

### The speech route

Relates to [ModelBroker.md](ModelBroker.md#the-speech-route).

Agency serves the models that its admins add to its catalog. On a deployment
with no speech model, no `speech` alias can be pinned: a required one fails
the publish check or the launch, and an optional one is unavailable.

- **The provider.** Agency serves speech models through OpenRouter. The wire
  names neither OpenRouter nor the model's upstream, as chat does not name its
  upstream.
- **Fields.** Agency serves the fields of ModelBroker.md and no field of one
  model only.
- **Limits.** `input` is at most 2,000 characters for every model, or fewer
  when the pinned model takes fewer. The request schema of an alias states the
  limit. A voice list has at most 256 voices.
- **Languages.** Agency knows the languages of a model from the model's
  provider, or from its voices. A model whose languages Agency does not know
  cannot be pinned to an alias that requires languages.
- **Time.** A request that is not complete after 60 s gets
  `504 upstream_timeout`.
- **Metering.** Each request that succeeds is one usage record, priced for the
  characters of `input` and attributed to the run's user and chat. A request
  that is refused or fails records nothing.
- **Logs.** Agency never logs `input`, `instructions`, or the audio.
- **Nothing is kept.** Agency does not store the audio. An agent that wants to
  keep it writes it to a session file.

## The agent process

Relates to [agent-process.md](agent-process.md). Agency’s guest daemon,
`agrt`, does the host’s in-sandbox work. It fetches, checks, and extracts the
agent file, restores the agent folders, runs `setup`, and starts the agent process.
The specs do not depend on this program.

### Environment

- Agency supplies the [PIC settings](agent-process.md#environment) and
  keeps a single key for raw credentials and secret mounts.
  It sets `FILES_ROOT` and the deprecated `ARTIFACTS_ROOT` to the same path for
  one release, for agents built before the rename. Its RT root is
  `<platform>/api/v1/rt`, so RT is at `<platform>/api/v1/rt/mcp`.
- `BUNDLE_URL` tells the agrt daemon where to fetch the agent file. The agent
  process does not use it.
- `TOKENS_MODEL` is `default`, the name of the run's `default` alias. A process
  that sends it before it reads `rt://info` reaches that alias. It is not part of
  the contract.
- `aex run` ([`cli/src/cli/run.ts`](https://github.com/5d-tech/packages/blob/main/cli/src/cli/run.ts) in 5d-tech/packages) is a second host that sets
  the same variables, with `HOST=0.0.0.0` and `PORT=8082` in the guest.

### Starting the agent

`agent.json` carries no harness ID, and Agency provides no harness. agrt runs
`setup` once at prepare, then runs `entrypoint` through `sh -c` in the bundle root.
`meta.harness` is a hint for the platform; agrt never reads it.

agrt refuses an agent file whose manifest has no `entrypoint`, including a legacy
`runtime.harness: "angie"` manifest (file-format.md §5.5); Agency refuses to
publish one. A legacy `runtime.harness: "custom"` manifest starts
`runtime.customConfig.entrypoint`.

### The prepared serve marker

During preparation, agrt saves the decision of what to start at
`<run-dir>/.agrt-serve.json`, so that `agrt --run-dir` can start the agent without
network access and without reading `agent.json` again:

```json
{ "kind": "vm", "entryCommand": "bun agent.bundle.js" }
```

A marker in an older harness form (`{ "kind": "harness", ... }`, or a harness ID
as `kind`, such as `{ "kind": "angie" }`) names a harness that is no longer
installed. agrt refuses it, and Agency's resume path treats that as an unreachable
sandbox and redeploys. Readers reject unknown fields, explicit `null` values, and
fields whose JSON types do not match.

### Guest commands for RT

agrt exposes the RT client as shell commands: `agrt tools` (list), `agrt tool`
(call), and `agrt info` (read `rt://info`). They exist so that an agent whose own
code does not speak RT can still reach it from the sandbox. They are named for the
capability: a sandboxed agent is told it has tools, and RT is how the host serves
them.

agrt writes one static skill at `<run-dir>/skills/runtime/SKILL.md` that describes
these commands and the agent folder commands. That path is a convenience, not a
contract: an agent that does not read `skills/` should read that file and put its
text into its own prompt.

### The trace relay

An agent process MAY send its own spans to Agency as OTLP/JSON at
`<PIC_URL>/otlp/v1/traces` with the run's bearer. The relay is internal to Agency
and nothing more of it is specified. A process MUST NOT block a turn on that call,
MUST NOT retry a 4xx answer, and MUST NOT put message content, tool arguments, or
the token into a span. `axe/packages/rust/agent-telemetry` is a client.

## Agent folders

Relates to [agent-process.md](agent-process.md#the-agent-folders). The durable copy of
`STATE_ROOT` and `FILES_ROOT` lives in Agency's object store. It is reached
through the runtime's file routes under `<PIC_URL>/files/…` (manifest, upload
reservation, state and session file commit, status) with the run's bearer; bytes travel
over presigned URLs the runtime mints. The routes are plain HTTP beside `/mcp` and
never appear in `tools/list`: they are plumbing that agrt and the agent call, not a
model verb. Their wire format is not specified here. The guest needs outbound HTTPS
to the runtime and to the object store's host; every Agency sandbox has
unrestricted egress today.

- **Scope.** A chat created since per-chat state has its own `STATE_ROOT`
  (`rt://info` `config.files.state.scope` is `chat`), and so does a chat with no
  saved agent. A chat with a saved agent from before then shares one state per
  owner and agent (`user_agent`); its scope does not change and no data moves.
- **Restore.** agrt restores the scope's latest committed revision into
  `STATE_ROOT`. It downloads several files at once, the smallest first, and holds
  the entrypoint's start for 2 s of downloads at most. Files that have not arrived
  by then follow in the background, each moved into place whole. `agrt files pull`
  completes the restore: when it succeeds, no file is still on its way, so an agent
  that pulls before its first turn sees every saved file whose stored bytes pass
  their check (see "Degraded restore" below). `agrt files status` counts the files
  still missing, for either reason, in `local.missingStateFiles`. Every `sync` keeps a
  missing file in the saved state. A local file at the path of one that has not
  arrived is never overwritten, and never replaces the saved copy: if the two
  differ, `sync` prints `conflict`. A set of files that belong together, such as
  a database and its log, can arrive in parts; pull before opening it. Guest images
  from before agrt 0.13.0 finish the restore before the start. On an in-place
  revive of the same disk the local folder is kept. `FILES_ROOT` is restored by
  check-then-sync (see [Session files](#session-files)).
- **Sync at safe points.** An agent has no turn loop the platform can see, so it
  runs `agrt files pull` before it starts work on a turn, `agrt files sync` after
  it finishes, `agrt files publish <path>` to publish one session file at once, and
  `agrt files remove <path>` to remove one of its own session files.
- **The watcher.** When the folders sync, `agrt serve` starts a watcher
  (`agrt files watch`) beside the agent process. Once writes stop, it publishes new
  session files after 10 s and commits changed state after 60 s, and it checks both
  folders in full every 5 minutes. It also brings in the files a restore left for
  later. It never pulls a newer revision, and it never syncs while an
  agent holds the folder lock. It covers files written outside a turn and agents
  that never call `agrt files sync`. The watcher saves whenever writes stop, so
  sync at your own consistent points anyway. The watcher is part of the guest, not a setting.
- **Path and key limits.** A path inside either folder is at most 1,024 bytes; its
  depth and sizes are bounded by `rt://info` `config.files.quotas`.
  `POST /files/uploads` takes an `idempotencyKey` of at most 1,152 UTF-8 bytes
  (the longest path plus 128). The agent-files client sends
  `"<kind>:<sha256 of kind:path:digest>"` (`kind:path:digest:exec` for an
  executable state file), at most 74 characters for any path. After
  `agrt files remove <path>`, an artifact's key also hashes `:r<n>` after the
  digest, where `n` is how many times that path was removed in this sandbox. A
  later publish of the same bytes at that path then reserves a new upload and
  does not reuse the removed one. A key with no removal is unchanged. An agent
  with its own client must keep its keys within the limit. A key over it is
  refused with HTTP 400 `invalid_body`.
- **One writer at a time.** Every sync holds an exclusive `flock` on
  `<data dir>/.agency-files.lock` and reads the restore record from disk after
  taking it. The `agrt files` commands do this (waiting up to 20 s). An agent that
  runs its own sync client must hold the same lock for each sync.
- **One last sync at teardown.** Before Agency tears a sandbox down, it runs
  `agrt files sync` in the guest once, with the guest's own token and a 30 s limit:
  on a chat close before the token is revoked, and before an idle reap while the
  token is still live. It is best effort: an agent must not rely on it in place of
  its own sync, and a guest killed without warning gets none.
- **Visibility.** A file becomes visible to the user, or to another session of the
  same agent, only after a successful sync or publish. Another session sees it at
  its next pull.
- **Parallel sessions converge, never merge.** `pull` fast-forwards only when the
  local tree is unchanged since its baseline. `sync` commits only against the
  revision it last pulled or synced; when another session moved the revision, it
  retries once if the changed paths are disjoint, and otherwise prints `conflict`
  with the overlapping paths and changes nothing remote. After a conflict the agent
  may keep working, and session files still publish, but state does not save again this
  session. The conflict is kept in the restore record, so every writer stops saving
  state alike. When the revision merely keeps moving while `sync` retries, it fails
  with a message that says so, nothing is recorded, and the next `sync` tries
  again.
- **Consistency.** `sync` captures each file as it is on disk at that moment. A
  file that changes while `sync` reads it is skipped and reported.
- **Outcomes versus faults.** Every command prints one JSON object and exits 0 for
  an outcome, including `conflict`, `skipped`, and `disabled`. It exits 1 only for a
  fault: no runtime configured, a refused token, a path outside the folder, the
  folder lock still held after 20 s, a `sync` that could not finish, or a `pull`
  that could not download a file, a timeout included. Run the
  command again after a fault.
- **Degraded restore.** When `agrt files status` reports `degraded: true`, the
  restore failed and the folder may be empty. `sync` refuses to commit state in
  that session, so an empty tree never replaces a saved one. `publish` still works,
  and the next launch tries the restore again. A single stored file whose bytes
  fail the size or digest check does not degrade the restore, and neither does one
  that could not be downloaded in time. agrt leaves it out, every `sync` keeps it
  in the saved state, and the next `pull` tries it again. That `pull` is a fault
  while a download fails or times out; a file that fails the check does not stop
  it. A local file written at
  the path of one that failed the check replaces it.
- **Quotas.** The runtime enforces the limits in `rt://info` `config.files.quotas`
  (`fileBytes`, `stateBytes`, `stateFiles` and `depth` for `STATE_ROOT`;
  `sessionFileBytes` and `sessionFilesBytes` for session files, with the
  deprecated aliases `artifactFileBytes` and `artifactBytes` for older guests).
  A file over the per-file limit is skipped and named in the command's output.

### Session files

`FILES_ROOT` holds the files of the chat's Portal session
([agent-process.md](agent-process.md#session-files-in-files_root)). Its durable copy is the
chat's session file store, the same store that Agency's Portal proxy serves the
file routes from. The proxy serves the list, read, and upload routes from the
store and never wakes the sandbox for them; it forwards `addFile` and
`removeFile` to the agent like other commands.

> **Status.** This section describes Agency's guest from the agrt release that
> supports session files on. The restore by manifest, `agrt files fetch`,
> `agrt files wait`, `agrt files remove` and the publish spool are not in older
> guest images; an agent that needs them checks for them (for example, the spool
> file exists, or `agrt files remove` is a known command) before it relies on them.

- **The local record.** The restore record (`<data dir>/.agency-files.json`, where
  the data dir is the parent of `STATE_ROOT`) maps each session file path that is
  present in `FILES_ROOT` to its SHA-256.
- **Check-then-sync restore.** On start and on resume, agrt reads the store's
  manifest of the session's current files and compares it with the record, by
  path and SHA-256. A file that is missing from the record, or whose digest
  differs, is to fetch; a record that cannot be read counts every file as
  missing. agrt fetches the missing files smaller than 8 MiB before the
  entrypoint starts, and the rest in the background after it starts. A stopped
  sandbox keeps its disk, so a resume usually fetches only the uploads added while
  it was stopped. agrt writes each file to a temporary name beside its path, then
  renames it into place, and updates the record per file.
- **Push of uploads.** When a user adds an upload while the sandbox runs, Agency
  runs `agrt files fetch <path> <sha256>` in the guest, so the file arrives without
  waiting for the next resume. It uses the same presigned read as a restore, checks
  the digest, and renames the file into place. When the sandbox is stopped, the next
  resume's check-then-sync fetches it.
- **Waiting for a file.** A path that is in the manifest but not yet in
  `FILES_ROOT` is pending. An agent runs `agrt files wait <path>`, which returns
  when the file is present (exit 0, `{"status":"ready"}`), when the path is not a
  session file (exit 0, `{"status":"unknown"}`), or after its timeout (exit 1). A
  path that is already present returns at once.
- **The publish spool.** Each publish of a session file, by `agrt files publish`,
  `agrt files sync`, or the watcher, appends one JSON line to
  `<data dir>/.agency-files.published.jsonl`, beside the record, after the store
  has committed the bytes:
  `{ "path": "<path>", "sha256": "<hex>", "size": <bytes>, "mimeType": "<type>" }`.
  agrt does not serve Portal, so the process that does reads the spool and emits
  one `fileAdded` (sender agent) for each line whose version is not already the
  current one in the session's log. An agent built on the TypeScript SDK can
  follow it with `@5d-tech/agent-core`'s
  `followPublishSpool`, and a Pi agent served by `@portal-protocol/core/pi` can pass
  its `PiAgentServer` to it. A reader reads only complete lines (text after the
  last newline waits for the next read) and skips a line that does not parse.
  The spool only grows while the sandbox lives.
- **Removing a file.** `agrt files remove <path>` deletes the file from
  `FILES_ROOT` and appends one removal line to the spool:
  `{ "path": "<path>", "sha256": "<hex>", "removed": true }`, where `sha256` is
  the version that was removed. It refuses a path under `uploads/` (a user
  removes an upload) and a path that is not a session file. The process that
  serves Portal emits one `fileRemoved` (sender agent) for such a line only
  when its `sha256` is still the path's current version in the session's log,
  so a stale or replayed line does nothing. The process folds the unread
  lines of a path to the newest one; a removal whose version was published
  within those lines removes the path's current version, since that version
  was never in the log and its bytes are gone.
  `followPublishSpool` does this.
- **Uploads are read-only to the agent.** A file under `uploads/` is never
  published from the guest, and a write there is not saved.

## RT

Relates to [RuntimeMCP.md](RuntimeMCP.md). Agency's RT server is mounted at
`<platform>/api/v1/rt/mcp` and reports the server info `agency-runtime`, version
`mcp:1`. It answers with `401` before any MCP handling when the bearer is missing
or invalid.

### Launch and grants

- **The owner chooses at launch.** The manifest's request decides what the launch
  surface shows first and what is pre-checked: a requested capability in the
  default-on set renders checked; a requested capability outside that set renders
  unchecked. The owner may grant beyond the request through an explicit "more"
  choice; such grants are never pre-checked. Nothing is remembered from an
  earlier launch.
- **Grants last for one chat.** Agency keeps every capability grant for one
  chat: the run and its resumes. A grant approval offers this chat or deny, and
  Agency refuses any other duration with `InvalidArgument`. No grant reaches
  another chat of the agent, and a sub chat starts with the base grants. Agency
  lists every first-party capability it can serve as requestable in every
  interactive run, whatever the manifest requests.
- **Call approvals.** A connector tool call, a payment or a web fetch asks for
  one call, or for a rule that lasts for the chat: every call to one tool, every
  tool of one connector, every payment to one seller origin, every fetch to one
  host name, or every fetch. A rule never covers a tool
  with a destructive hint. A changed tool list asks again.
- **Recording.** The part of the grant that the owner added beyond the manifest's
  request is recorded on Agency's runtime session record for audit: never in the
  token, never in `rt://info`.
- **Memory baseline.** Agency grants `owned` memory to every newly launched agent,
  whatever its manifest requests. This
  is the platform baseline, not an owner-added grant. Launch dialogs say that the
  agent's own memory is available and ask only whether to add `shared` access. A
  manifest that requests `shared` never enables it without an explicit selection.
  Live credentials from before the baseline are unchanged; a new launch or a
  renewed launch authorization applies it.
- **Web search** is in the default-on set: pre-checked when the manifest requests
  it, and grantable under "more" when it does not.
- **Web fetch.** Agency offers `web_fetch` in every session that holds
  `web:fetch` or may request it, with internet on or off, and lists `web:fetch`
  as requestable in every session a human watches. The first fetch in a chat shows one
  card that grants `web:fetch` and approves the fetch (Allow DOMAIN, Allow every
  domain, or Deny), as the first payment does. A launch pre-grant (`aex run
  --grants web:fetch`) grants the capability only, so the first fetch to each
  host still asks.
- **Internet access** is not a grant. It is the launch setting described under
  [The agent file](#the-agent-file), shown in the launch review and sent with the
  launch selection; `aex run --internet` turns it on.
- **Pay** is never default-on: every surface renders it unchecked, and spending is
  opt-in at each launch.
- **User summary** is personal data and never default-on: a FIRST launch renders the
  consent unchecked even when the manifest requests it. An explicit always-allow
  remembers a checked choice like any other grant.
- **Runs from before a grant existed.** Runs, tokens, and stored records that
  predate the web search, pay, or user summary grant read as not granted; the owner
  launches again to gain it.
- **Identity in schemas.** A test walks every first-party tool's advertised input
  schema and fails on identity-shaped property names. Third-party schemas belong to
  their upstreams and are advertised as they are.

### Scheduled resumes

Agency requires a `schedule:resume` grant and a saved agent in the current chat.
The three tools are registered together while background sessions are enabled.
The minimum delay is 1 minute, the maximum horizon is 366 days, and at most 25
resumes may be pending per chat. A missing user time zone uses UTC. Reminder ids
are UUIDs. A manifest cron runs only in the owner's main chat and requires
consent to its exact cron and resolved prompt; it is separate from the runtime
self-resume grant. A default host policy rejects cron intervals below 1 hour.
See [Scheduled resumes](RuntimeMCP.md#scheduled-resumes) for the shared contract.

### Payments

Agency pays sellers that use x402 payment challenges, from a platform treasury.

- **Catalog trust is anchored on the origin, not a pinned payee.** A catalog
  service's request goes to a vetted, TLS-authenticated host, so whatever payee that
  host's challenge names is authentic to the seller; some sellers rotate the
  receiving address per request, so no static payee can be pinned. The payee is
  still taken only from the vetted origin, the first payment is still held for the
  owner, and the per-payment ceiling still applies. A **raw URL** has no origin
  trust: the approval pins the exact payee, and a payee change there holds the
  payment again.
- **What is held.** The first payment to any vendor, and every raw-URL payment,
  pauses as `input_required` for the owner. The approval card shows the
  challenge's payee and amount, never the agent's stated intent. "Always allow
  this vendor" is conversation-scoped (as in RT's always-allow) and keys on the
  seller's origin alone, because a catalog seller's payee rotates.
- **The per-payment ceiling** cannot be overridden: a demand above it is refused
  without creating an approval. `rt://info` `config.budgets.pay` reports it and the
  session spend cap.

### Compaction

- **Limits.** `defaultSummaryBytes` is 24,576 and `maxSummaryBytes` is 65,536.
  `maxInputBytes` is the lesser of a shared portable cap (4 MiB) and the bound the
  configured summarizer honors: three sections of its context limit, minus the
  reserved output, the framing allowance, and the fixed prompt, multiplied by an
  operator-attested bytes-per-token ratio. Every planned request keeps room for one
  shrink retry: a section or merge reply over its byte bound is charged and
  repeated once with an instruction stating the reply size and the bound; a reply
  still over the bound fails `output_too_large`.
- **One operation** uses at most three section requests and one merge, under one
  deadline and a reserved cost ceiling. Section summaries are bounded to an even
  share of `maxSummaryBytes`. An indivisible exchange too large for a section
  fails; evidence is never silently truncated.
- **Authorization** is the live credential: the runtime session must exist, belong
  to the caller, and be neither revoked nor expired. It is checked before cached
  results, before dispatch, and before every later section or merge; a session
  revoked during an operation answers `provider_unavailable` from the next check
  on. Persisted terminal failures have `retryable: false`. Ambiguous failures keep
  the worst-case reservation. Completion is persisted before the tool reports
  success, and an identical completed call returns the persisted result even if
  model settings changed.
- **Retention.** Cached summary text expires after seven days, and reads reject
  expired results at once. A bounded sweep each minute clears expired or revoked
  results (up to twenty batches of 500 per pass); charge and reservation records
  stay until the owning chat is deleted, when a daily sweep removes them.
  Revoking a credential, and a durable chat close, also clear completed cached
  text. No source transcript is stored.
- **Spend** is capped per operation by the reserved call plan, and per chat by an
  operator-set cap over a rolling window (24 hours by default) across every runtime
  session of the chat, so a resume does not reset it. The web search and pay
  session caps sum over the same window.
- **Model limits.** `config.model.contextWindow` comes from an operator-configured
  entry for that exact model id, or else from the model catalog's published window.
  `config.model.contextAccounting` comes from an operator-configured entry for that
  model, or is `{ "kind": "utf8-bytes-v1", "framingTokens": 256 }` whenever a window
  is known and no entry exists. Invalid entries disable accounting.

### Naming

Agency uses the [PIC metadata keys](RuntimeMCP.md#identity-and-_meta). The
intended profile extension name is `tech.5d.agency/runtime`, a wire identifier
that stays as it is.
