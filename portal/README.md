# Portal

Portal (`portal.v1`) is the HTTP protocol a client uses to talk to an
agent. The client opens a resumable session, sends prompts and controls as
commands, and reads an ordered stream of typed events over Server-Sent Events.
A chat UI, a terminal client and another agent all speak it the same way.

The protocol does not care how the agent works inside. Any program that serves
the endpoints and the event stream is a Portal agent.

## Specs

| File | What it is |
|---|---|
| [specs/Portal.md](specs/Portal.md) | The normative spec: sessions, commands, events, replay, errors, scenes. |
| [specs/main.tsp](specs/main.tsp) | The wire schema in TypeSpec ([how to compile it](specs/README.md)). |
| [specs/HTML_SNIPPETS.md](specs/HTML_SNIPPETS.md) | HTML snippets: inert display cards an agent can send. |
| `specs/*.json` | Conformance vectors that every implementation must pass. |

## Implementations

| Package | Language | Contents |
|---|---|---|
| [`@portal-protocol/core`](https://github.com/5d-tech/packages/tree/main/packages/portal-protocol) | TypeScript | Client, server, conformance suite and scene helpers. On npm. |
| [`@portal-protocol/core/pi`](https://github.com/5d-tech/packages/tree/main/packages/portal-protocol/src/pi) | TypeScript | An entry point of the SDK that serves a [Pi](https://github.com/earendil-works/pi) agent over Portal: one Pi session per Portal session, rebuilt from the log when needed. |

The TypeScript SDK lives in [5d-tech/packages](https://github.com/5d-tech/packages),
which expects this repository cloned beside it. It runs every vector file in
[specs](specs). It also has a black-box conformance suite that checks a live
server over HTTP.

Runnable agents are in [5d-tech/agents](https://github.com/5d-tech/agents).
