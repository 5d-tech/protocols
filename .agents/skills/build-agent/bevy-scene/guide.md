# Bevy scene scaffold

Part of the build-agent skill ([SKILL.md](../SKILL.md)). Limits and sandbox rules: [platform-facts.md](../platform-facts.md).

The technical scaffold for game scenes. The creator builds the world in Rust;
the page around it owns the agent. The agent is never in the frame loop.

## 1. Start from the template

Copy `templates/agent/` into the new agent folder. Its `package.json`
names the SDK packages at fixed npm versions: run `aex sdk update` in the
new folder to move them to the versions this `aex` pins, then `bun install`
(at the root of a clone of 5d-tech/agents when the agent lives there). Then:

- Rename `gitignore` to `.gitignore` (`mv gitignore .gitignore`). npm drops
  files named `.gitignore`, so the template ships it without the dot.
- Replace `{{NAME}}` (a lower-case slug) and `{{TITLE}}` everywhere.
- Rename the `demo` namespace in `game/web/contract.js`, `game/web/mock.js`,
  `SYSTEM.md` and `OPENING.md` to the agent's own short namespace.
- Copy `.agents/bundle-skills/scenes` into the agent's `.agents/skills/`, so the
  model knows the scene tools.
- Replace `icon.png` with the real icon.

**Keep the crate inside the agent folder** (`game/`). Never build inside a
reference checkout such as the protocols repository: work there is easily
lost.

`cargo run` in `game/` opens a native window: the fastest loop for the world
itself (the bridge does nothing natively). For the scene, follow
[build.md](build.md) step by step.

## 2. Shape

```
agent.json  SOUL.md  SYSTEM.md  OPENING.md  icon.png
package.json  tsconfig.json
src/server.ts           the agent: createAxeAgent, the prompts, the scene tools
scripts/build.ts        bun run build → dist/agent.js (the entrypoint)
game/
  Cargo.toml            trimmed Bevy features; release profile for size
  src/main.rs           the world (placeholder: one pillar per option)
  src/bridge.rs         page → game commands (thread-local queue → Inbox resource); game → page events
  web/index.html        entry FRAGMENT: canvas#bevy + HTML HUD
  web/app.js            bridge first, then wasm load; HUD; tells the game what to show
  web/scene-bridge.js   scene ↔ agent bridge with a dev stub
  web/contract.js       event names and the empty state; mirrored in SYSTEM.md
  web/mock.js           fake agent replies for the dev stub
scene/dist/             build output (the only scene files that ship)
```

## 3. The split that works

- **Page owns the protocol.** `app.js` imports the bridge before the wasm
  loads, folds agent state, renders the HUD in HTML, and sends inputs.
- **Game owns the world.** It gets short, idempotent commands
  (`gameCommand("options:3")`) and reports with `window.gameEvent(json)`.
  Send a command only when its value changes.
- **HUD in HTML, not Bevy UI.** Bevy's text stack costs too many bytes; HTML
  text is sharper and accessible.
- **Never freeze.** While the agent thinks (3–60 s), the world keeps moving
  and shows it: a sky tint, faster motion, traffic, music.
- **Deterministic.** Seed randomness from state the agent sent, so replay
  and reload draw the same world.

## 4. The contract

`web/contract.js` and the scene section of `SYSTEM.md` describe the same
events. Change both in the same edit. The agent sends one full state per
input; the page replaces, never merges. Every scene input costs a model turn,
so send decisions, not steering.

## 5. Grow it

Add a command: parse it in `Inbox::read`, test it in the `bridge.rs` tests
(`cargo test`), handle it in a system, send it from `app.js`. Add a Bevy
feature only when needed, rebuild, and watch the size. Read
[traps.md](traps.md) before adding assets, audio, text or logging.

Platform limits and the `window.scene` API: [platform-facts.md](../platform-facts.md).
