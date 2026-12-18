// TypeSpec schema for the portal.v1 wire format.
//
// The normative specification is portal/specs/Portal.md; this file is the
// machine-readable schema maintained with it. If the two disagree, that is a
// defect, and Portal.md decides. Compile to OpenAPI 3.1 from the repo root
// with:
//
//   bunx --bun @typespec/compiler compile portal/specs --emit @typespec/openapi3
//
// (see portal/specs/README.md; a checked-in OpenAPI document and an oasdiff
// breaking-change check in CI are planned).
//
// SSE caveat: `GET /sessions/{id}/events` streams `text/event-stream` whose
// `data:` payloads are AgentEvent JSON. OpenAPI cannot type SSE frames, so the
// operation is modeled as returning `string` with the event schema reachable
// via the AgentEvent model.

import "@typespec/http";

using TypeSpec.Http;

@service(#{ title: "portal.v1" })
@route("/portal.v1")
namespace PortalV1;

// ---------------------------------------------------------------------------
// Shared primitives
// ---------------------------------------------------------------------------

/** Who put a frame on the wire. Absent = the session's 1:1 defaults.
 * Known kinds: user, agent (agent output, or a harness-injected command that
 * continues its own work), system (a runtime-injected command: the opening
 * prompt, an approval continuation), trigger (host-originated input, including
 * scheduled input in an existing session; `handle` names the source), scene (scene input). Open vocabulary
 * (Portal.md, "Senders"). */
model Sender {
  kind: "user" | "agent" | "system" | "trigger" | "scene" | string;
  handle?: string;
}

/** A block of prompt or output content. */
model TextBlock {
  type: "text";
  text: string;
}

/** A path in a session's files (Portal.md, "File paths"): 1 to 1,024
 * UTF-8 bytes of segments joined by `/`; no segment empty, `.`, or `..`; no
 * backslash, U+0000, or other control character. Case-sensitive. The first
 * segment `uploads` holds user uploads only. `@maxLength` counts
 * characters, so it is a weaker bound than the 1,024-byte rule. */
@minLength(1)
@maxLength(1024)
scalar FilePath extends string;

/** Lowercase hexadecimal SHA-256: 64 digits. */
@pattern("^[0-9a-f]{64}$")
scalar Sha256Hex extends string;

/** A `files:` reference (Portal.md, "The `files:` reference"): `files:`,
 * the percent-encoded path, and an optional `?sha256=<64 lowercase hex>`
 * pin. An opaque URI: never `files://`. It resolves by its position in the
 * log (Portal.md, "Resolution"). The pattern checks the characters, the
 * segments (none empty, `.`, or `..` as written), and the pin; the decoded
 * path must also be a FilePath, which a pattern cannot check. */
@pattern("^files:(?!\\.{1,2}(?:/|\\?|$))(?:[A-Za-z0-9._~!$&'()*+,;=:@-]|%[0-9A-Fa-f]{2})+(?:/(?!\\.{1,2}(?:/|\\?|$))(?:[A-Za-z0-9._~!$&'()*+,;=:@-]|%[0-9A-Fa-f]{2})+)*(?:\\?sha256=[0-9a-f]{64})?$")
scalar FileReference extends string;

/** A URI that is not empty and does not start with `files:`. The pattern
 * keeps ResourceUri exact: a `uri` that starts with `files:` matches only
 * FileReference, so a malformed reference fails the schema. */
@minLength(1)
@pattern("^(?!files:)")
scalar OtherUri extends string;

/** The `uri` of a resource block: a file reference (a file attachment), or
 * any other non-empty URI. A `uri` that starts with `files:` MUST be a
 * FileReference; the two members do not overlap. That the reference
 * resolves is a rule of the log, which a schema cannot check. */
union ResourceUri {
  file: FileReference,
  other: OtherUri,
}

/** A file attachment is a resource block whose `uri` is a `files:`
 * reference that resolves at the event that holds it. There is no image
 * block: an image is a session file. */
model ResourceBlock {
  type: "resource";

  /** An absent `text` means a link-style reference. A `files:` reference
   * MUST resolve at the event that holds the block. */
  uri: ResourceUri;
  mimeType?: string;
  text?: string;
}

/** HTML rendered by a client as an INERT display card (Portal.md, "HTML
 * snippets"). Carries EITHER a non-empty inline `html` OR a non-empty `url` of
 * an immutable asset (exactly one). Untrusted markup: clients isolate it in
 * an empty sandbox under a network-denying policy, and frame a `url` only from
 * a trusted snippet host. A snippet runs no scripts and has no back-channel. */
model HtmlBlock {
  type: "html";

  /** Inline markup, at most 65,536 UTF-8 bytes. Mutually exclusive with `url`. */
  html?: string;

  /** A URL the client may fetch the markup from; the asset is immutable.
   * Mutually exclusive with `html`. */
  url?: string;

  /** Lowercase hex SHA-256 (64 digits) of the referenced asset's bytes. */
  sha256?: string;

  /** Optional label — the frame title and card heading. */
  title?: string;

  /** Desired height in CSS px, a positive integer; the client clamps it (at most 500). */
  @minValue(1) height?: int32;
}

union ContentBlock {
  TextBlock,
  ResourceBlock,
  HtmlBlock,
}

/** Why a turn terminated. */
union StopReason {
  "skipped",
  "endTurn",
  "maxTokens",
  "cancelled",
  "declined",
  "error",
  "refusal",
  "blocked",
  string,
}

union ToolStatus {
  "pending",
  "inProgress",
  "completed",
  "failed",
  "cancelled",
  string,
}

model ErrorInfo {
  code: string;
  message: string;
  recoverable?: boolean;
  details?: Record<unknown>;
}

model Usage {
  inputTokens?: int64;
  outputTokens?: int64;
}

/** A named output of a turn — the explicit return value for automation. */
model Artifact {
  name?: string;
  description?: string;
  content: ContentBlock[];
}

// ---------------------------------------------------------------------------
// Agent card
// ---------------------------------------------------------------------------

model OtherInterface {
  protocol: string;
  version?: string;
  url: url;
}

/** A downloadable package of the agent, for self-hosting: the package of
 * release `agent.version`. The format is not defined by Portal; an axe agent
 * points at its `.axe` file. */
model BundleLink {
  url: url;
  /** Lowercase hexadecimal SHA-256 of the file's bytes. */
  sha256?: string;
  @minValue(0) sizeBytes?: int64;
}

/** One connector that an agent asks for, in the terms of the runtime
 * profile that `requires.profile` names (Portal.md, "The `agent` block"). */
model CardConnector {
  key: string;
  url: url;
  required: boolean;
}

/** What the agent asks for before it runs. Informative; a client that does
 * not know `profile` ignores it. */
model CardRequires {
  @minLength(1) profile: string;
  connectors?: CardConnector[];
  grants?: string[];
}

/** What the agent is. The engine writes it; an intermediary copies it
 * unchanged (Portal.md, "Rules for an intermediary"). */
model CardAgent {
  /** The agent's short machine name. Not unique. */
  name: string;

  /** The title people see. Absent: a client shows `name`. */
  displayName?: string;

  description?: string;

  /** The agent's release version: the only version on the card. */
  version?: string;

  /** Open vocabulary (Portal.md, "Card features"): `scene.v1`, `blocks`. */
  features?: string[];

  requires?: CardRequires;
}

/** Who publishes the agent at this endpoint. */
model CardPublisher {
  name: string;
  url: url;
}

/** How this endpoint keeps sessions. */
model CardSessions {
  /** The endpoint retains session state, or replays event logs. */
  hydration: "none" | "events";

  /** True when the endpoint applies the ID floor (Portal.md, "Time-ordered IDs"). */
  timeOrderedIds?: boolean;

  /** True when the endpoint accepts `coveredPrefix: "omitted"` on PUT
   * (Portal.md, "Cut seeds"). Only with `hydration: "events"`. */
  cutSeeds?: boolean;
}

/** The endpoint has session files (Portal.md, "Files"). */
model CardFiles {
  /** The largest upload, in bytes. A pre-check: the upload route decides. */
  @minValue(1) maxFileBytes?: int64;
}

/** The user signs in with OAuth (Portal.md, "Authentication"). */
model OAuthMethod {
  type: "oauth";

  /** The endpoint's RFC 9728 protected-resource metadata: https://, a host,
   * an optional port, and a path, in visible ASCII; http:// only on
   * localhost, 127.0.0.1 or [::1] (Portal.md, "Protected-resource metadata"). */
  @pattern("^(https|http)://(\\[[0-9A-Fa-f:.]+\\]|[A-Za-z0-9.-]+)(:[0-9]{1,5})?/[\\x21-\\x7E]*$")
  resourceMetadata: string;
}

/** A static token that the user already has. */
model BearerMethod {
  type: "bearer";
}

/** A key in a named request header. */
model ApiKeyMethod {
  type: "apiKey";

  /** The header name, an RFC 9110 token. */
  @pattern("^[!#$%&'*+.^_`|~0-9A-Za-z-]+$")
  header: string;

  /** An https page where a user gets a key. */
  obtainUrl?: url;
}

/** One way to sign in. A client ignores a `type` that it does not know. */
union CardAuthMethod {
  oauth: OAuthMethod,
  bearer: BearerMethod,
  apiKey: ApiKeyMethod,
}

/** Whether and how a user signs in (Portal.md, "Sign-in methods"). */
model CardAuth {
  /** True when every route except the card and the icon answers 401
   * without a credential. */
  required: boolean;

  /** In the order that the endpoint prefers. */
  @minItems(1) methods: CardAuthMethod[];
}

/** How this endpoint serves the agent. Whatever serves the protocol root
 * writes it; an intermediary writes all of it again. */
model CardEndpoint {
  /** A stable identifier of the agent at this publisher, across releases. */
  identifier?: string;

  publisher?: CardPublisher;
  sessions: CardSessions;

  /** Absent: no files, and a client sends no `files:` reference, file
   * command, or file request. */
  files?: CardFiles;

  auth?: CardAuth;
}

/** Pointers. `repo` and `documentation` are the agent's; `icon`, `bundle`
 * and `otherInterfaces` are the endpoint's. */
model CardLinks {
  repo?: url;
  documentation?: url;
  icon?: url;
  bundle?: BundleLink;
  otherInterfaces?: OtherInterface[];
}

model AgentCard {
  protocol: "portal.v1";
  agent: CardAgent;
  endpoint: CardEndpoint;
  links?: CardLinks;
  ...LegacyCardFields;
}

/** Deprecated: the flat members that a server also writes during the
 * deprecation window (Portal.md, "The flat card (deprecated)"). A client
 * reads them only for a block that is absent. */
model LegacyCardFields {
  name?: string;
  description?: string;
  capabilities?: string[];
  hydration?: "none" | "events";
  timeOrderedIds?: boolean;
  cutSeeds?: boolean;
  files?: LegacyCardFiles;
  auth?: LegacyCardAuth;
  securitySchemes?: Record<unknown>;
  otherInterfaces?: OtherInterface[];
  bundle?: LegacyBundlePointer;
}

/** Deprecated flat `files`. */
model LegacyCardFiles {
  @minValue(1) maxFileBytes: int64;
  @minValue(1) maxTotalBytes: int64;
}

/** Deprecated flat `auth`: one OAuth method. */
model LegacyCardAuth {
  required: boolean;

  @pattern("^(https|http)://(\\[[0-9A-Fa-f:.]+\\]|[A-Za-z0-9.-]+)(:[0-9]{1,5})?/[\\x21-\\x7E]*$")
  resourceMetadata: string;
}

/** Deprecated flat `bundle`. */
model LegacyBundlePointer {
  url: url;
  sha256?: string;
  sizeBytes?: int64;
  version?: string;
}

// ---------------------------------------------------------------------------
// Sessions
// ---------------------------------------------------------------------------

/** 1 to 128 characters; the first a letter or digit (Portal.md, "Sessions").
 * Never percent-encoded in a route path. */
@pattern("^[A-Za-z0-9][A-Za-z0-9._~-]{0,127}$")
scalar SessionId extends string;

model SessionState {
  sessionId: SessionId;
  hydration: "none" | "events";

  /** High-water mark of the durable log. */
  lastSequence: int64;

  isStreaming: boolean;
  title?: string;
  createdAt?: utcDateTime;
}

model CreateSessionRequest {
  clientInfo?: {
    platform?: string;
    uuid?: string;
  };

  /** Seed log — a fork: the new session adopts this history under a fresh
   * identity (spec: Adoption). `hydration: none` agents refuse it. */
  events?: AgentEvent[];

  /** The highest durable sequence the caller holds. The server adopts
   * `max(lastSequence, <last event's sequence>)` as its counter; required
   * whenever `events` omits anything the caller holds (spec: Hydration). */
  lastSequence?: int64;
}

/** PUT body: absent/empty reattaches (hydration: none); `events` replays. */
model HydrateSessionRequest {
  /** Suppress automatic opening when an empty seed creates a session. Ignored on reattach/adoption. */
  suppressOpening?: boolean;
  events?: AgentEvent[];

  /** The highest durable sequence the caller holds; see CreateSessionRequest. */
  lastSequence?: int64;

  /** "omitted": `events` starts after the newest checkpoint's covered boundary (a cut seed). */
  coveredPrefix?: "omitted";
}

// ---------------------------------------------------------------------------
// Commands (client → agent)
// ---------------------------------------------------------------------------

model PromptCommand {
  type: "prompt";
  turnId: string;
  content: ContentBlock[];
}

model CancelCommand {
  type: "cancel";
  turnId: string;
}

model SteerCommand {
  type: "steer";
  turnId: string;
  content: ContentBlock[];
}

model RespondCommand {
  type: "respond";
  correlationId: string;
  content?: ContentBlock[];

  /** Open. Defined: `decline`, and `authorized` for an `authorization` request. */
  decision?: string;
}

/** Finite JSON only; scene values are bounded by serialized UTF-8 bytes and depth. */
union JsonValue {
  string,
  float64,
  boolean,
  null,
  JsonValue[],
  Record<JsonValue>,
}

/** Starts one scene-bound turn; accepted input is nested in echoCommand. */
model CustomCommand {
  type: "custom";
  turnId: string;
  sceneId: string;
  name: string;
  data: JsonValue;
}

/** Local host decline; this command has no turnId and starts no turn. */
model SceneRejectedCommand {
  type: "sceneRejected";
  sceneId: string;
  reason: "user-declined" | "bundle-unsupported";
}

/** Adds a pending upload to the session; no turnId, starts no turn.
 * `path` is under `uploads/` (else `400 invalid-command`), and `path` and
 * `sha256` are those of an UploadedFile that this session's upload route
 * returned and that no accepted addFile named (else
 * `409 upload-not-found`). Refused `413 file-quota-exceeded` when the
 * current files and this one would sum to more than the quota. */
model AddFileCommand {
  type: "addFile";
  path: FilePath;
  sha256: Sha256Hex;
}

/** Removes a user-added file (a path under `uploads/`); no turnId, starts no
 * turn. Refused `409 file-missing` when the path has no current file. */
model RemoveFileCommand {
  type: "removeFile";
  path: FilePath;
}

/** Asks the agent to check an open block again now; no turnId, starts no
 * turn, carries no authority. Refused `409 unknown-block` unless `blockId`
 * names an open block of the session (Portal.md, "Blocks"). */
model RecheckCommand {
  type: "recheck";
  @minLength(1) blockId: string;
}

union CommandPayload {
  PromptCommand,
  CancelCommand,
  SteerCommand,
  RespondCommand,
  CustomCommand,
  SceneRejectedCommand,
  AddFileCommand,
  RemoveFileCommand,
  RecheckCommand,
}

model CommandRequest {
  /** Idempotency key, unique per session for its lifetime. */
  commandId: string;

  /** Final time for first acceptance. Accepted commands still replay later. */
  expiresAt?: utcDateTime;

  sender?: Sender;
  payload: CommandPayload;
}

model CommandAck {
  commandId: string;

  /** Sequence of the input-echo event the acceptance produced. */
  sequence: int64;
}

// ---------------------------------------------------------------------------
// Events (agent → client)
// ---------------------------------------------------------------------------

model SessionStateEvent {
  type: "sessionState";
  state: SessionState;
}

/** Exactly one durable record of the accepted unchanged command. */
model EchoCommandEvent {
  type: "echoCommand";
  command: CommandPayload;
}

/** Harness restoration boundary (Portal.md, "Checkpoints"). Summary is at
 * most 64 KiB of UTF-8 and not blank (made only of Unicode White_Space and
 * U+FEFF); data is at most 1 MiB. checkpointId, summary, data, and
 * sourceDigest are well-formed Unicode without U+0000. Decoded strings are
 * preserved exactly. */
model CheckpointEvent {
  type: "checkpoint";
  @minLength(1) checkpointId: string;
  @minValue(1) throughSequence: int64;
  @minLength(1) summary: string;
  data?: string;

  /** Engine-owned and opaque; carried unchanged. Its presence lets a seed omit the covered prefix (Portal.md, "Cut seeds"). At most 1,024 UTF-8 bytes. */
  @minLength(1) @maxLength(1024) sourceDigest?: string;
}

model TurnStartEvent {
  type: "turnStart";
  turnId: string;
}

model TurnEndEvent {
  type: "turnEnd";
  turnId: string;
  stopReason: StopReason;
  usage?: Usage;
  error?: ErrorInfo;
  artifacts?: Artifact[];
}

model MessageStartEvent {
  type: "messageStart";
  turnId: string;
  messageId: string;
}

model MessageEndEvent {
  type: "messageEnd";
  turnId: string;
  messageId: string;

  /** Canonical final content — supersedes assembled deltas. */
  content: ContentBlock[];
}

/**
 * Durable: the message's complete reasoning trace, verbatim — the
 * concatenation of its thinkingDelta text. Emitted at most once per message,
 * immediately before its messageEnd, and only when the message had reasoning.
 * Recorded for audit; never replayed to the model, so a hydration seed may
 * omit it.
 */
model ThinkingEndEvent {
  type: "thinkingEnd";
  turnId: string;
  messageId: string;
  text: string;
}

/** One event per status transition; input and output are JSON objects. */
model ToolCallEvent {
  type: "toolCall";
  turnId: string;
  toolCallId: string;
  toolName: string;
  status: ToolStatus;
  title?: string;
  input?: Record<unknown>;
  output?: Record<unknown>;
  content?: ContentBlock[];
  isError?: boolean;
}

/** Elicitation: turn waits until a `respond` command echoes correlationId. */
model RequestEvent {
  type: "request";
  turnId: string;

  /** Open vocabulary: question, permission, … Unknown kinds are declined.
   * `authorization` carries an AuthorizationRequestPayload. */
  kind: string;

  payload?: Record<unknown>;
}

/** The payload of a request of kind `authorization` (Portal.md, "Sign-in
 * during a turn"). The client signs in from the protected-resource metadata,
 * never from a URL in agent content. */
model AuthorizationRequestPayload {
  /** The scopes the agent needs from now on: RFC 6749 scope tokens separated
   * by single spaces. */
  scope: string;

  /** Shown to the user as the agent's words. */
  reason?: string;
}

model NoticeEvent {
  type: "notice";
  kind: string;
  level: "info" | "warning" | "error";
  message: string;
  details?: Record<unknown>;
}

/** In-stream error. `turnId` names the turn it belongs to, if any. */
model ErrorEventPayload {
  type: "errorEvent";
  code: string;
  message: string;
  recoverable?: boolean;
  turnId?: string;
  details?: Record<unknown>;
}

/** Transient: rendering progression only. Never sequenced. */
model TextDeltaEvent {
  type: "textDelta";
  turnId: string;
  messageId: string;
  contentIndex: int32;
  text: string;
}

model ThinkingDeltaEvent {
  type: "thinkingDelta";
  turnId: string;
  messageId: string;
  text: string;
}

/** Transient subscription-local snapshot of in-progress message buffers. */
model CatchUpEvent {
  type: "catchUp";
  turnId: string;
  messages: {
    messageId: string;
    contentIndex: int32;
    text: string;
  }[];
}

/** Durable: announces one version of a session file. No envelope commandId;
 * starts no turn. The envelope sender is `user` after `addFile`, `agent` for
 * the agent's own files. The bytes are readable before the event is sent. */
model FileAddedEvent {
  type: "fileAdded";
  path: FilePath;
  sha256: Sha256Hex;
  @minValue(0) size: int64;

  /** A `type/subtype` media type. */
  mimeType: string;
}

/** Durable: removes a path and all its versions. No envelope commandId;
 * starts no turn. */
model FileRemovedEvent {
  type: "fileRemoved";
  path: FilePath;
}

/** Durable: the agent waits for something outside the conversation
 * (Portal.md, "Blocks"). With a toolCallId it comes in that call's turn,
 * and the call then needs no terminal status: unblocked closes it. */
model BlockedEvent {
  type: "blocked";

  /** Unique for the session's lifetime. */
  @minLength(1) blockId: string;

  /** Open vocabulary. `approval` carries an ApprovalBlockPayload. */
  kind: string;

  /** Absent for a block of no turn: work outside a turn waits on it, and
   * it changes how no turn ends. */
  turnId?: string;

  /** Set only with turnId. */
  toolCallId?: string;

  /** The blocked call's toolName; set with toolCallId. */
  toolName?: string;

  payload?: Record<unknown>;
}

/** The payload of a block of kind `approval`: a decision on the host. */
model ApprovalBlockPayload {
  /** The host's ID for the decision. */
  approvalId: string;

  /** An https page where the person who decides can do it. */
  url?: string;

  /** What the host shows the person about the decision. The agent copies it
   * from the host unchanged. It is the agent's claim: a client shows it as
   * what the person approves only when a host it trusts vouches for it. */
  card?: ApprovalCard;
}

/** The card of an approval block. A host may add other members; a client
 * ignores the ones it does not know. */
model ApprovalCard {
  /** One line that names what the approval allows. Not empty. */
  title: string;

  /** The details, for example a summary of the call's arguments. */
  text?: string;

  ...Record<unknown>;
}

/** The outcome of blocked work that ran: the fields of a terminal toolCall. */
model BlockResult {
  output?: Record<unknown>;
  content?: ContentBlock[];
  isError?: boolean;
}

/** Durable: closes an open block. No turnId; belongs to no turn. */
model UnblockedEvent {
  type: "unblocked";
  @minLength(1) blockId: string;

  /** The blocked event's kind, repeated so the event reads alone. */
  kind: string;

  /** Open vocabulary: completed, failed, denied, expired, cancelled. */
  outcome: string;

  /** The blocked event's toolCallId and toolName. */
  toolCallId?: string;

  toolName?: string;

  result?: BlockResult;
}

union EventPayload {
  SetSceneEvent,
  CustomEvent,
  SetSceneViewEvent,
  RemoveSceneEvent,
  FileAddedEvent,
  FileRemovedEvent,
  SessionStateEvent,
  EchoCommandEvent,
  CheckpointEvent,
  TurnStartEvent,
  TurnEndEvent,
  MessageStartEvent,
  MessageEndEvent,
  ThinkingEndEvent,
  ToolCallEvent,
  RequestEvent,
  BlockedEvent,
  UnblockedEvent,
  NoticeEvent,
  ErrorEventPayload,
  TextDeltaEvent,
  ThinkingDeltaEvent,
  CatchUpEvent,
}

/** Immutable scene installation; a fresh ID is required even when reinstalling source.
 * The source is exactly one of `html` (one document) or `entry` with `files`
 * (a bundle loaded by relative URL); see "Scene bundles" in Portal.md. */
union SetSceneEvent {
  html: SetSceneHtmlEvent,
  bundle: SetSceneBundleEvent,
}

/** A scene whose source is one document. */
model SetSceneHtmlEvent {
  ...SetSceneFields;

  /** At most 1 MiB in its JSON string encoding (`SCENE_HTML_MAX_BYTES`; a
   * stored log allows 10 MiB). */
  html: string;
}

/** A scene whose source is a bundle of files loaded by relative URL. */
model SetSceneBundleEvent {
  ...SetSceneFields;

  /** The bundle's document: a path in `files` ending in lowercase `.html`.
   * Its file is `{ text }` or `{ file }`; a `file` reference never decodes
   * to a path under `uploads/`, and its version is at most 32 MiB
   * (`SCENE_ENTRY_FILE_MAX_BYTES`). */
  entry: string;

  /** Path to file. Paths, extensions, and limits: "Scene bundles". No path
   * starts with `files/`. The `text` entries total at most 1 MiB
   * (`SCENE_BUNDLE_MAX_BYTES`; a stored log allows 10 MiB). */
  files: Record<SceneBundleFile>;
}

/** The fields every scene installation has besides its source. */
model SetSceneFields {
  type: "setScene";
  sceneId: string;
  title?: string;
  initialState?: JsonValue;

  /** The installation's first view; absent means "scene". */
  view?: SceneView;

  /** Declared egress; absent means the scene's own files only. */
  csp?: SceneCsp;

  /** Declared file access ("Declared file access"): folder prefixes of
   * session files that the scene reads at `files/<path>`. Each is a file path
   * followed by `/`, at most 1,024 bytes, each once; a prefix in the upload
   * folder is exactly `uploads/`. At most 16. Requires the card's `files`. */
  @maxItems(16) fileAccess?: string[];

  turnId?: string;
}

/**
 * Origins a scene may reach beyond its own files ("Declared egress"). Each
 * entry is `https://host` or `https://*.host`, with an optional port.
 */
model SceneCsp {
  /** Origins for fetch, XHR, WebSocket, and EventSource; at most 16. */
  connectDomains?: string[];

  /** Origins for scripts, styles, images, fonts, and media; at most 16. */
  resourceDomains?: string[];
}

/** One bundle file: UTF-8 text, or a `files:` reference to a session file
 * that resolves at the setScene ("Scene bundles"). Exactly one of the two. A
 * reference under `uploads/` needs `uploads/` in `fileAccess`, and the entry
 * is never under `uploads/`. A stored log
 * can hold an old `{ base64 }` entry, which a reader keeps and a host
 * refuses ("Old `{ base64 }` entries"); it is never valid to emit. */
union SceneBundleFile {
  { text: string },
  { file: FileReference },
}

/** Which view clients show for the current installation. */
union SceneView {
  "scene",
  "chat",
}

/** Durable output only; custom input instead uses echoCommand.command. */
model CustomEvent {
  type: "custom";
  sceneId: string;
  name: string;
  data: JsonValue;
  turnId?: string;
}

/** Shows the current installation or the conversation without removing it. */
model SetSceneViewEvent {
  type: "setSceneView";
  sceneId: string;
  view: SceneView;
  turnId?: string;
}

/** Clears the matching installation without cancelling a turn. */
model RemoveSceneEvent {
  type: "removeScene";
  sceneId: string;
  turnId?: string;
}

model AgentEvent {
  sessionId: string;

  /** Present on durable events only; absent = transient. */
  sequence?: int64;

  createdAt?: utcDateTime;
  correlationId?: string;

  /** On input echoes: the id of the command that produced this echo, so
   * events-mode hydration can rebuild the idempotency ack table. */
  commandId?: string;

  sender?: Sender;
  payload: EventPayload;
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

model ProtocolErrorInfo {
  ...ErrorInfo;

  /** RFC 3339 server clock, set when an ID was refused for its timestamp. */
  serverTime?: string;

  /** RFC 3339 session ID floor, set when an ID was refused at or below it. */
  idFloor?: string;
}

model ProtocolError {
  error: ProtocolErrorInfo;
}

// ---------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------

/** The answer to an upload. The file joins the session only on `addFile`. */
model UploadedFile {
  path: FilePath;
  sha256: Sha256Hex;
  @minValue(0) size: int64;
  mimeType: string;
}

/** One current file: its fileAdded payload fields and envelope facts.
 * `sender` is always present: `{ kind: "agent" }` when the event has none. */
model FileListEntry {
  path: FilePath;
  sha256: Sha256Hex;
  @minValue(0) size: int64;
  mimeType: string;
  sender: Sender;
  sequence: int64;
  createdAt?: utcDateTime;
}

/** One page of the session's current files, in ascending byte order of path. */
model FileList {
  files: FileListEntry[];

  /** Absent on the last page. */
  nextCursor?: string;
}

// ---------------------------------------------------------------------------
// Operations
// ---------------------------------------------------------------------------

/** The card. A server SHOULD send an ETag and answer a matching
 * If-None-Match with 304 (Portal.md, "Caching the card"). */
@route("/")
@get
op card(@header ifNoneMatch?: string): {
  @statusCode statusCode: 200;
  @header etag?: string;
  @body card: AgentCard;
} | {
  @statusCode statusCode: 304;
  @header etag?: string;
};

/** The agent's icon: a PNG, JPEG or WebP image, no credentials. An agent
 * with no icon answers 404 (Portal.md, "The icon route"). */
@route("/icon")
@get
op icon(): {
  @statusCode statusCode: 200;
  @header contentType: "image/png" | "image/jpeg" | "image/webp";
  @body bytes: bytes;
} | {
  @statusCode statusCode: 404;
  @body error: ProtocolError;
};

@route("/sessions")
@post
op createSession(@body body?: CreateSessionRequest): {
  @statusCode statusCode: 201;
  @body state: SessionState;
};

@route("/sessions/{id}")
@put
op hydrateSession(@path id: string, @body body?: HydrateSessionRequest):
  | SessionState
  | ProtocolError;

@route("/sessions/{id}")
@delete
op closeSession(@path id: string): {
  @statusCode statusCode: 204;
};

/** SSE stream of AgentEvent JSON; `id:` = sequence on durable events. */
@route("/sessions/{id}/events")
@get
op subscribe(
  @path id: string,
  @query after?: int64,
  @header("Last-Event-ID") lastEventId?: string,
): {
  @header contentType: "text/event-stream";
  @body stream: string;
};

@route("/sessions/{id}/commands")
@post
op sendCommand(@path id: string, @body command: CommandRequest):
  | CommandAck
  | ProtocolError;

@route("/sessions/{id}/commands/{commandId}")
@get
op getCommand(@path id: string, @path commandId: string):
  | CommandAck
  | ProtocolError;

/** Uploads the raw bytes of one file. `name`, percent-encoded UTF-8, is the
 * user's file name; the agent makes the path's last segment from it
 * (Portal.md, "Upload names"). A malformed or repeated `name`, or another
 * query parameter, is `400 invalid-request`. `413 file-too-large` over
 * the largest file; `413 file-quota-exceeded` when the current files and the
 * pending uploads would sum to more than the quota. */
@route("/sessions/{id}/files")
@post
op uploadFile(
  @path id: string,
  @query name?: string,
  @header contentType: string,
  @body bytes: bytes,
): {
  @statusCode statusCode: 201;
  @body file: UploadedFile;
} | ProtocolError;

/** Lists the session's current files, one page at a time. */
@route("/sessions/{id}/files")
@get
op listFiles(
  @path id: string,
  @query cursor?: string,
  @query limit?: int32,
): FileList | ProtocolError;

/** Reads one version of a file: the current one, or the `sha256` one. A
 * `Range` header with one byte range gets `206` and `Content-Range`; a range
 * that the file cannot satisfy is `416 invalid-request`. 404 file-not-found,
 * 410 file-removed. Only bytes stored for this session are served. */
@route("/sessions/{id}/files/{+path}")
@get
op readFile(
  @path id: string,

  // `path` is the file path, its segments encoded as in a files: reference
  // and joined by `/`, so it spans many URL segments. OpenAPI 3 has no form
  // for that; the `+` expansion is the TypeSpec form, and the openapi3
  // emitter warns that it cannot write it.
  #suppress "@typespec/openapi3/path-reserved-expansion" "The path spans URL segments; OpenAPI 3 cannot express that."
  @path path: string,

  @query sha256?: Sha256Hex,
  @header range?: string,
):
  | {
      @header contentType: string;
      @header contentLength: int64;
      @header etag: string;
      @header acceptRanges: "bytes";
      @body bytes: bytes;
    }
  | {
      @statusCode statusCode: 206;
      @header contentType: string;
      @header contentLength: int64;
      @header contentRange: string;
      @header etag: string;
      @header acceptRanges: "bytes";
      @body bytes: bytes;
    }
  | ProtocolError;
