<!-- The agent process contract: how a host starts every agent process, the environment it gets, where it serves, readiness, signals, folders, and secrets. -->

# The agent process contract v1

This document defines the contract between a host and the **agent process**: the
process inside the sandbox that serves an agent over Portal. It defines how the
host connects the agent to [PIC](README.md).

Every agent file declares an `entrypoint` ([file-format.md](file-format.md)
§5.1), the command that starts its own agent process. A host does not provide a
program that serves an agent file without one: such a file is not valid, and a
host MUST refuse to launch it.

The keywords **MUST**, **MUST NOT**, **SHOULD**, **SHOULD NOT**, and **MAY** have
their RFC 2119 meanings. Portal is normative in
[Portal.md](../../portal/specs/Portal.md), RT in [RuntimeMCP.md](RuntimeMCP.md),
the model broker in [ModelBroker.md](ModelBroker.md), and the manifest in
[file-format.md](file-format.md). How Agency implements this contract (its agrt
daemon) is in [agency.md](agency.md#the-agent-process).

## One session per process

A host MUST start a separate agent process, with its own two agent folders
([The agent folders](#the-agent-folders)), for each Portal session that it
serves: a second conversation with the same agent is a second process. A
process MAY assume that every session request it receives is for that one
session. Agency runs each chat in its own sandbox.

## Before the process starts

The host does this work, and the agent process MUST NOT rely on doing any of it
itself:

1. Fetch the agent file and check it ([file-format.md](file-format.md) §8). The
   host MUST NOT start an agent process for an agent file that fails the check.
2. Extract it into the **bundle root**, applying each entry's mode (§3.3).
3. Create the two agent folders, `STATE_ROOT` and `FILES_ROOT` (see
   [The agent folders](#the-agent-folders)), and, when it keeps state for this
   run's scope, restore the saved state into `STATE_ROOT`. Part of it may
   arrive after the start, under the rules in that section.
4. When the manifest has `setup` (which is only valid with `entrypoint`), run it
   once through `sh -c` with the bundle root as the working directory, before the
   agent process starts for the first time in this sandbox.
5. Decide, from the owner's launch choices, what the run is granted. The agent
   process never authorizes its own capabilities: RT does
   ([RuntimeMCP.md](RuntimeMCP.md)).

## Starting the process

The host runs the `entrypoint` through `sh -c`, with the bundle root as the
working directory. The process gets the environment below and inherits standard
input, output, and error from the host's launcher.

## Environment

| Name | Status | Meaning |
| --- | --- | --- |
| `PIC_VERSION` | REQUIRED | The [PIC compatibility date](#runtime-version), including on runs without RT. |
| `HOST` | REQUIRED | The network address the process MUST bind. |
| `PORT` | REQUIRED | The TCP port the process MUST serve Portal on. |
| `WORKSPACE_ROOT` | REQUIRED | The bundle root, as an absolute path. The process SHOULD read the bundle root from this variable. |
| `BUNDLE_ROOT` | REQUIRED | The same absolute path as `WORKSPACE_ROOT`. Agency’s agrt daemon uses it as the exact extraction directory when launched without an explicit download directory. |
| `STATE_ROOT` | REQUIRED | An absolute path to a writable directory for files kept across runs. See [The agent folders](#the-agent-folders). |
| `FILES_ROOT` | REQUIRED | An absolute path to a writable directory that holds the session's files. See [The agent folders](#the-agent-folders). |
| `PIC_TOKENS_URL` | REQUIRED | The model broker's base URL ([ModelBroker.md](ModelBroker.md)). |
| `PIC_URL` | REQUIRED when the host serves RT | The runtime root URL. RT is served at `<PIC_URL>/mcp`. Absent means the host serves no RT to this run, and the agent has no runtime tools. |
| `PIC_AUTH_TOKEN` | REQUIRED when the host serves RT or authenticates the broker | The run's credential, a bearer token for RT and the model broker. |

The [compatibility rules](#compatibility-with-existing-agents) apply when
launching existing agents or connecting to earlier providers.
A process uses [direct bearer access](PICSignIn.md#direct-bearer-access).
Acquiring the credential is the host's responsibility. The guest needs
no interactive sign-in.

- A process MUST read the runtime root from `PIC_URL`.
- A process MUST read the files folder from `FILES_ROOT`.
- A process MUST remove one trailing `/` from `PIC_URL` or `PIC_TOKENS_URL` before it
  appends a path.
- A process MUST NOT require any other variable to start. It MAY read other
  variables as optional inputs (for example, `TOKENS_MODEL` as the model name to
  send before it reads `rt://info`; Agency sets it, see
  [agency.md](agency.md#the-agent-process)).
- Capabilities are never passed in the environment: what a run may do is decided
  by RT at request time ([RuntimeMCP.md](RuntimeMCP.md)).

> **Implementation status.** `src/runtime-env.ts` in `@axe-protocol/core` lists the
> variables for Agency and `aex run`. The agent can run with just the broker
> when no RT endpoint is available.

## Runtime version

The host MUST declare the PIC compatibility date in `PIC_VERSION` before
starting the agent process. When it serves RT, the host MUST report the same
date in the top-level `runtimeVersion` field of
[`rt://info`](RuntimeMCP.md#the-rtinfo-resource) and any [PIC session documents](RuntimeMCP.md#pic-information).

The first revision is **2026-12-11**. It covers the v1 process contract,
the v1 RT profile when served, and the v1 model broker. A date identifies a
published revision of these contracts. It stays fixed across builds. A host
MUST advertise only a revision it supports. Later dates MUST preserve the
guarantees of earlier dates. An incompatible change needs a separate
compatibility mechanism before it can be introduced. A date conveys no
grants, model capabilities or optional tools.

Dates are valid Gregorian calendar dates in ASCII `YYYY-MM-DD` form, with
years 0001 through 9999. An agent can check a minimum date by comparing the
two validated strings in byte order, accepting equality. It MUST ignore
missing or malformed declarations. If no source supplies a valid date,
the runtime version is unknown and a minimum check fails. If the dates
differ, as during a rolling upgrade, the agent MUST use the earliest valid date
for a minimum check. An agent can still use older hosts without a date
when it does not need a minimum revision.

## Serving and readiness

- The process MUST bind `HOST:PORT` and serve `portal.v1` there at the fixed
  `/portal.v1` path. It MUST serve the Portal card at both `/portal.v1` and
  `/portal.v1/`, as Portal requires.
- The process MUST serve the protocol the manifest names in `protocol`
  (`portal.v1` is the only value today).
- A host MUST decide that the process is ready only by requesting the card and
  validating a successful Portal card response. It MUST NOT use `/health` or any
  other route: a health route can answer before the process can handle sessions
  and turns, so it does not prove that the first user command can be served.

### Reading the card

A host or a registry can start the process only to read its Portal card, for
example to check a new version before it publishes it (Portal.md, "Agent
card"). So:

- The process MUST serve its card with no network access, no credentials and no
  session. It MUST NOT make the card depend on a model call, an RT call, a
  connector or a session file. The card's `agent` block comes from the agent's
  own files (for an axe agent, `agent.json`; RuntimeMCP.md, "Card
  requirements").
- The process MUST start and serve the card when `PIC_URL` is absent and when
  `PIC_TOKENS_URL` answers nothing. A request that it makes at start and that fails
  MUST NOT stop it from serving the card.

For a card read, the host:

- gives `HOST`, `PORT`, `WORKSPACE_ROOT` and `BUNDLE_ROOT` as for a run;
- gives `STATE_ROOT` and `FILES_ROOT` as new empty folders, and restores no
  saved state;
- gives `PIC_TOKENS_URL` as an address that answers no request, and
  `PIC_AUTH_TOKEN` as a value that no service accepts, because an agent can
  refuse to start without them;
- gives no `PIC_URL`, and no other secret;
- gives the process no network access;
- runs `setup` first, when the manifest has one, as for a run.

The host reads the card as for readiness. It then stops the process.

## Signals and exit

- The process MUST terminate when it receives `SIGTERM` or `SIGINT`. Version 1
  does not require graceful draining of requests in progress. A host MAY kill the
  process after a grace period of its choice.
- Exit status `0` means the process stopped cleanly. Any other status, or a
  termination by signal other than the host's own `SIGTERM` or `SIGINT`, means it
  failed. A host MAY restart a failed process or end the run.

## The agent folders

Every host provides two directories and names them in the environment. The
environment is the contract; the physical paths differ per host.

- **`STATE_ROOT`** holds files kept across runs. The host chooses the scope of
  the saved copy: one conversation, or one owner and one saved agent across that
  owner's conversations. A run that is not tied to a saved agent keeps state for
  that one conversation only. When the host keeps state, it MUST begin to
  restore the latest saved state into `STATE_ROOT` before the agent process
  starts, and SHOULD finish before then. A host MAY start the process while
  files are still arriving, so that a large state does not delay the start. It
  then MUST put each file in place whole, MUST NOT overwrite a file the process
  wrote, MUST NOT let a save remove or replace a saved file that has not
  arrived, and MUST give the process a way to wait until the restore is
  complete. A saved file whose stored bytes fail the host's integrity check
  cannot arrive: the host MAY let a file the process writes at that path
  replace it. Until the restore is complete, a process MUST NOT take a file that
  is absent from `STATE_ROOT` to mean that none was saved. A process that needs
  the whole state waits through the host's means (Agency's are in
  [agency.md](agency.md#agent-folders)). On any host, a process that needs one
  file that it knows was saved can wait until its path appears.
- **`FILES_ROOT`** holds the files of the Portal session that the process
  serves: the session files of
  [Portal.md, "Files"](../../portal/specs/Portal.md#files). A file at
  `FILES_ROOT/<path>` is the session file at `<path>`, the path that a
  `files:<path>` reference names. Files that the user uploads are under
  `uploads/`; the agent writes its own files anywhere else. Each session has
  its own process and its own folder
  ([One session per process](#one-session-per-process)), so the bytes of
  one session never answer for another
  ([Portal.md, "File routes"](../../portal/specs/Portal.md#file-routes)).

Whether and how the folders are kept is a host feature. RT's `rt://info` says
which: when `config.files` is present the host keeps the folders, with the scope
of `STATE_ROOT` (`user_agent` or `chat`), the saved revision, and the quotas it
enforces; when it is absent both folders are local to the sandbox and are lost
with it ([RuntimeMCP.md](RuntimeMCP.md#the-rtinfo-resource)). How an agent process
saves and publishes files is host-specific; Agency's file routes, commands, and
lock are in [agency.md](agency.md#agent-folders).

Rules every agent process follows:

- A file is visible to the user, or to another run of the same agent, only after
  the host has saved or published it. A process MUST NOT assume a write is kept
  until then.
- Two runs of the same agent can be active at once. Saved state converges by
  revision; it is never merged file by file. A process that keeps a database in
  `STATE_ROOT` SHOULD close or checkpoint it at the points where the host saves.

### Session files in `FILES_ROOT`

When the host keeps the session's files (the agent card has `files`), these
rules apply to `FILES_ROOT`:

- **Present before a read.** The host MUST make every session file present in
  `FILES_ROOT` before the agent reads it: the files of an earlier run of the
  session when the process starts or resumes, and each upload that a user adds.
  The fetch MAY run in the background. A read of a file that is not yet fetched
  MUST wait until the file is present: the agent process waits through the
  host's means (Agency's are in [agency.md](agency.md#session-files)), or by
  waiting until the path appears.
- **Atomic arrival.** The host writes each fetched file to a temporary name in
  the same file system, then renames it to its path, so a process never reads
  part of a file. Uploads arrive under `uploads/`, with the path that the
  `fileAdded` event names.
- **The agent's own files.** A file that the agent writes outside `uploads/`
  becomes a session file when it is published. When the host serves the file
  routes (it takes the uploads and fetches them into the folder), a process
  MUST NOT write under `uploads/`: that part of the folder is the host's. A
  process that serves the upload route itself, as under `aex run`, writes the
  uploads it takes there, and only those.
- **`fileAdded` for each publish.** The process that serves Portal MUST emit a
  `fileAdded` event (sender agent) for each file that it publishes, whether the
  agent published it during a turn or the host published it outside one, and
  only after the bytes are readable through the file routes. When a host
  publishes files on the agent's behalf, it MUST tell that process, so that the
  process can emit the event (Agency's publish spool is in
  [agency.md](agency.md#session-files)).
- **`fileRemoved` for each removal.** When a host removes one of the agent's
  files on its behalf, it MUST tell the process that serves Portal the path
  and the `sha256` of the version it removed (Agency's removal line is in
  [agency.md](agency.md#session-files)). The process MUST emit one
  `fileRemoved` (sender agent) for it when that version is still the path's
  current one, and nothing otherwise. The lines of a path that the process has
  not yet read fold to the newest one. A removal whose version the host
  published within those lines folds to a removal of the path's current
  version: that version never reached the session, and its bytes are gone. The
  process MUST ignore a removal that is malformed or names a path under `uploads/`.
- **References.** To show a file to the user or to refer to it, an agent writes
  `files:<path>` ([Portal.md, "The `files:` reference"](../../portal/specs/Portal.md#the-files-reference)),
  in text or as the `uri` of a `resource` block. A process that ends a turn with
  `turnEnd.artifacts` SHOULD attach each file that the turn published as such a
  `resource` block.
- **Model input.** A process that serves a vision model SHOULD give the model the
  bytes of an image that a prompt names with a `files:` reference, read from
  `FILES_ROOT`.

## Internet access

A guest runs with internet on or off ([file-format.md](file-format.md) §5.1): the
manifest's `network` sets the default, and the owner may turn internet on at
launch. With internet off, the guest reaches only the host's own APIs at
`PIC_URL` and `PIC_TOKENS_URL`.

- A process MUST NOT need internet to start and serve when its manifest says
  `"none"`.
- A process SHOULD read `rt://info` `network`
  ([RuntimeMCP.md](RuntimeMCP.md#the-rtinfo-resource)) to know whether a direct
  request can work before it tries one. An absent section means the host did
  not say.
- A process that runs a model loop SHOULD offer the model the host's
  [`web_fetch`](RuntimeMCP.md#web_fetch) when `tools/list` has it, with internet
  on or off: with internet off it is the only way to read a web page. It
  MAY also keep its own page-fetch tool that runs in the guest, beside the
  host's; with internet on it can be the better choice (it needs no approval per
  host name). A process that offers both MUST NOT show the model two tools under
  the same name, and SHOULD say in their descriptions how they differ.

## Secrets

- `PIC_AUTH_TOKEN` is a secret. A process MUST NOT log it, MUST NOT put it in a
  message to the model, a tool argument, a tool result, or a trace span, and MUST
  send it only to `PIC_URL` and `PIC_TOKENS_URL`.
- A host MAY substitute a placeholder for the real token in the environment and
  add the real value only on outbound requests to its own hosts. A process MUST
  treat the variable's value as opaque and send it as it is.
- Secrets that an `mcp` stdio requirement names ([file-format.md](file-format.md)
  §5.1) are supplied by the host at launch; their values are never in the agent
  file. No host supports stdio requirements yet (file-format.md §5.1,
  "Implementation status"), so no host supplies them today.

## Host extensions

A host MAY offer more to an agent process than this contract requires, as long as
the agent process does not need it to start and serve. Agency's extensions (a
trace relay for agent spans, guest commands for RT and for the agent folders,
and a skill it writes for entrypoint agents) are in
[agency.md](agency.md#the-agent-process).

## Compatibility with existing agents

| PIC identifier | Earlier identifier |
| --- | --- |
| `PIC_VERSION` | `AGRT_VERSION` |
| `PIC_TOKENS_URL` | `TOKENS_URL` |
| `PIC_URL` | `RT_URL` |
| `PIC_AUTH_TOKEN` | `AGRT_AUTH_TOKEN` |
| MCP metadata prefix `pic/` | `agrt/`, then `agency.rt/` |
| Portal card profile `pic/v1` | `agrt/v1` |

- **Launch.** Hosts MUST keep supplying the earlier settings for existing
  agents and SHOULD supply PIC settings alongside them. Both names MUST
  carry the same value. A host MAY supply only the earlier credential key
  to preserve a single secret mount or protect agents that strip only that
  key from child environments. The same secret rules apply to both names.
- **Reading settings.** Agents MUST accept either name. Ignore empty values
  and reject conflicting credentials or endpoints before making a request.
  Use the earliest valid [compatibility date](#runtime-version) across all
  declarations. The date alone does not identify which names are available.
- **Metadata.** Hosts SHOULD mirror keys under the earlier prefixes. All
  copies MUST agree. Read the first non-null value in the order shown in
  the table and count each field once, including approvals and grants.
- **Cards.** Clients that understand PIC SHOULD accept both identifiers.
  Agents targeting older clients SHOULD emit the earlier identifier.
