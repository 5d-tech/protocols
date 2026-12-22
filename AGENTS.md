# Context for coding agents

This file tells a coding agent what is in this repository and how the parts
fit together. To install the tools, follow [INSTALL.md](INSTALL.md). The
rules for a change are in [CONTRIBUTING.md](CONTRIBUTING.md). `CLAUDE.md` is
a link to this file.

`docs/` has its own `AGENTS.md`. When you work there, that file adds to this
one and wins where they differ.

## What this repository is

Two open agent protocols, the tools for them, and their documentation. 5D
wrote them and intends to donate them to a governing body, so keep the
protocols and their docs neutral: Agency (5D's product) is one host and one
index among many, not the definition.

- **Portal** (`portal/`): the client to agent protocol. JSON over HTTP
  with Server-Sent Events: sessions, turns, an event log, HTML cards and
  scenes. It was called AgentRPC; the old root `/agentrpc.v1` is a
  deprecated alias (`portal/specs/Portal.md`, "Protocol root").
- **axe**, the Agent eXecution Environment (`axe/`): how an agent is
  described (`agent.json`), packed (the agent file), and run. **PIC** (Personal
  Intelligence and Context) comprises the model broker and runtime MCP
  profile (RT). The host configures access through the process environment.
  `agrt` is Agency's in-guest daemon for installing and launching agents.

The two meet in one place: a running axe agent serves Portal. A client does
not need to know how the agent is packed or hosted.

Two other repositories build on this one:

- [5d-tech/packages](https://github.com/5d-tech/packages) holds the
  TypeScript SDKs, published to npm: `@portal-protocol/core`, `@axe-protocol/core`,
  `@5d-tech/agent-core`, `@5d-tech/scene-loop` and `@pic-protocol/core`. It
  also holds `aex` (folder `cli/`, npm `@5d-tech/aex-cli`). It expects this
  repository cloned beside it, at `../protocols`; its tests run the
  conformance vectors from there.
- [5d-tech/agents](https://github.com/5d-tech/agents) holds the example
  agents, one folder each at its root.

### Words used in this repository

- **Agent file**: the packed, distributable agent, a zip with the extension
  `.axe` (`axe/specs/file-format.md`).
- **Bundle**: the files inside an agent file once extracted. The folder they
  are extracted into is the **bundle root**. In the source tree, the folder
  that is packed is the **bundle folder** (often `bundle/` in the agent's
  folder).
- **Manifest**: `agent.json`, at the bundle root.
- **The person**: whoever you are working for. Use it in docs and comments
  instead of "the user".

## Where things are

| Path | Contents |
|---|---|
| `portal/specs/` | Portal spec (`Portal.md`), TypeSpec schema, the HTML snippets guide, conformance vectors |
| `axe/specs/` | `agent.json` and the agent file format; PIC and the process contract; vectors. [`axe/specs/README.md`](axe/specs/README.md) is the index |
| `axe/packages/rust/` | Rust RT client (`mcp-client`) and test support (`agent-telemetry`) |
| `docs/` | The documentation site (Vocs) |
| `.agents/skills/build-agent/` | The one skill for coding agents (also linked at `.claude/skills/`): from a rough idea to a checked, packed agent. Start at its `SKILL.md` |
| `.agents/bundle-skills/` | Skills for an agent's own model, which an agent copies into its bundle |
| `scripts/`, `tools/oxlint/` | The anti-slop gate and its Oxlint rules |

The Bun workspaces are listed in the root `package.json`. The Cargo workspace
(`Cargo.toml`) holds the Rust crates. Tools are workspace packages named
`@agency/...`; do not rely on those names.

`aex` is in [5d-tech/packages](https://github.com/5d-tech/packages), in its
`cli/` folder.

Specs are the source of truth. Package READMEs and the docs site link to the
specs; they do not copy normative rules.

## Commands and checks

Use `bun` and `bunx` for TypeScript and `cargo` for Rust. Run these from the
repository root:

```
bun run format        # Biome writes fixes, then the anti-slop gate runs
bun run typecheck
bun run test
cargo fmt --all       # Rust only
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Also run `(cd docs && bun run build && bun run check-links)` when you change `docs/`.
CI uses `bun run format:check` instead of `bun run format`.

**Done means** `format` and `typecheck` pass, `test` passes for the package you
changed, and the Rust commands pass if you changed Rust. Say which checks you
ran, and which you could not run. [CONTRIBUTING.md](CONTRIBUTING.md) has the
full list.

## This repository is public

Anyone can read everything pushed here: code, comments, docs and tests, and
also branch names, commit messages, pull request titles and descriptions, and
review replies. Deleting something later doesn't take it back.

- Don't name private repositories, their paths or their code.
- Don't use internal ticket numbers (Linear issue IDs) or links to internal
  trackers, chat or documents, in a branch name either.
- Describe a change by what it does in this repository. When it was made for a
  private project, leave that reason out.

## Conventions

- **aex.** Its rules live with its code, in
  [`cli/AGENTS.md`](https://github.com/5d-tech/packages/blob/main/cli/AGENTS.md)
  in 5d-tech/packages.
- **One deflate.** This rule now lives in 5d-tech/packages: agent file bytes
  are written only through `packages/axe-protocol/src/bundle/deflate.ts`.
- **Specs and vectors change together.** A wire or format change updates its
  spec and its conformance vectors in the same change. The SDK side is made
  in 5d-tech/packages on a branch with the same name, so its CI tests the two
  together. The change here merges first.
- **Agent instructions.** Where a folder has instructions for coding agents,
  the file is `AGENTS.md` and `CLAUDE.md` is a symlink to it.
- **For agents (in 5d-tech/agents, or written from the skill):** never put
  contributor docs inside a bundle folder. `promptFiles` in `@5d-tech/agent-core/pi`
  loads a bundle's `AGENTS.md` as the agent's system prompt, and `aex pack`
  ships every file the `files` allowlist admits; keep notes beside the bundle
  folder. Every agent has an `entrypoint`: a manifest without one does not
  parse (`axe/specs/file-format.md` §5.1).
