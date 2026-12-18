# {{TITLE}}: notes for coding agents

This file is for Claude Code, Codex and other coding agents working in this
folder. It is NOT part of the agent: keep it out of `agent.json` `files`.
(Do not rename it to `AGENTS.md` inside the agent folder: `promptFiles` would
load that file in place of SYSTEM.md.)

## Hard rules

- **Reference checkouts are read-only:** the protocols repository, and any
  other repository you were given to read. Read and copy from them; never
  write, commit, or run installs inside them.
  Platform gaps go in `docs/` as a gap log.
- Do not publish (`aex publish`), go public, sign in, or enter credentials.
  Stop and ask.
- Do not commit unless asked. Leave work in the working tree.
- Ask before deleting files you did not create.

## What this is

{{SUMMARY}}

- Vision and journeys: `docs/00-vision.md`, `docs/journeys/`
- Design: `docs/design/brief.md`, `docs/design/tokens.json`
- Mockups (the experience reference): `docs/mockups/`
- Decisions: `docs/decisions/` (read D-002 for the harness tier)

## Architecture

{{ARCHITECTURE}}

## Scene rules (sandbox)

- No network, no storage, no forms, no eval. Only blob URLs for workers. Relative URLs,
  hash routes. 512 files; 1 MiB of inline text (binaries and text files over
  64 KiB go as session files); 64 KiB per update. One `.html` per bundle.
- Register `window.scene` handlers before anything async (import the bridge
  first). Replay draws, never sends.
- The contract has one source: {{CONTRACT}}. Regenerate after editing it;
  never edit generated files or the generated SYSTEM.md section.
- The agent must also work in chat alone (declined scene, iOS).

## Commands

{{COMMANDS}}

## Done means

- Build, typecheck and tests pass.
- `aex pack` and `aex check` pass, with only intended files in the bundle.
- Screenshots at 1280 and 390 px were looked at.
- `docs/log.md` has a dated line for the work.
