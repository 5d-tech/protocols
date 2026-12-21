# Portal specifications

This folder holds the specification of `portal.v1`, the protocol that
clients use to hold resumable sessions with agents over HTTP, JSON, and
Server-Sent Events. The TypeScript SDK, `@portal-protocol/core` in
[5d-tech/packages](https://github.com/5d-tech/packages), implements these
documents; it is not normative.

| File | Status | Contents |
| --- | --- | --- |
| [`Portal.md`](Portal.md) | Normative | The specification: wire format, the agent card, sessions, replay, hydration, checkpoints, cut seeds, time-ordered IDs, session files, transcript projection, scenes, HTML snippets, security, and conformance. |
| [`main.tsp`](main.tsp) | Normative | The machine-readable schema (TypeSpec). It is maintained with `Portal.md`; if the two disagree, that is a defect, and `Portal.md` decides. |
| [`HTML_SNIPPETS.md`](HTML_SNIPPETS.md) | Informative | A guide to HTML snippets for agent authors and host implementers. |
| [`canonical-json-vectors.json`](canonical-json-vectors.json) | Test vectors | Canonical JSON encodings and command digests. |
| [`canonical-json-rejections.json`](canonical-json-rejections.json) | Test vectors | JSON a canonical encoder must reject. |
| [`scene-wire-vectors.json`](scene-wire-vectors.json) | Test vectors | Valid and invalid scene events and scene commands. |
| [`auth-vectors.json`](auth-vectors.json) | Test vectors | Sign-in: challenges, protocol roots, metadata URLs, the resource check, the card's sign-in methods and the deprecated flat `auth`, `authorization` payloads, and session IDs. |
| [`card-vectors.json`](card-vectors.json) | Test vectors | Agent cards in the block shape, the deprecated flat shape and both, and the card a client reads from each. |
| [`transcript-vectors.json`](transcript-vectors.json) | Test vectors | Event logs and the model transcripts they project to. |
| [`file-reference-vectors.json`](file-reference-vectors.json) | Test vectors | Session files: file paths, `files:` references and their canonical form, references in plain text, resolution over a log, and upload names. |
| [`block-vectors.json`](block-vectors.json) | Test vectors | `blocked` events, and the approval payload (with its card) a client reads from each. |
| [`file-session-vectors.json`](file-session-vectors.json) | Test vectors | Session files: uploads, file commands, and reads as steps, with the answer to each. |

`Portal.md`, "Conformance vectors", says what each vector file pins. The
TypeScript SDK runs every vector file in its tests.

## Compiling the schema

```bash
bunx --bun @typespec/compiler compile portal/specs --emit @typespec/openapi3   # from the repo root
```

TypeSpec is not yet a package dependency; the command fetches it with `bunx`.
OpenAPI cannot type SSE frames, so `subscribe` is modeled as a
`text/event-stream` string body; its `data:` payloads are `AgentEvent` JSON as
`main.tsp` defines them.

Checking in the generated OpenAPI document, and a CI check for breaking
changes (`oasdiff` against the previous commit), are planned before the first
external consumer.

## Keeping the SDK in step

The hand-written TypeScript types (`packages/portal-protocol/src/v1/types.ts`
in 5d-tech/packages) follow `main.tsp` by review, and the shared vectors and
the conformance suite check real wire traffic. A change to the protocol starts
in `Portal.md`, `main.tsp` and the vectors here. 5d-tech/packages implements it in the SDK, on a branch with the same
name so its CI runs the new vectors.
