# React scene scaffold

Part of the build-agent skill ([SKILL.md](../SKILL.md)). Limits and sandbox rules: [platform-facts.md](../platform-facts.md).

The technical scaffold for web-like scenes. The creator roughs out
components; this template makes sure the rough work is scene-ready from day
one, so integration is wiring, not a rewrite.

## 1. Start from the template

Copy `templates/agent/` into the new agent folder. Its `package.json`
names the SDK packages at fixed npm versions: run `aex sdk update` in the
new folder to move them to the versions this `aex` pins, then `bun install`
(at the root of a clone of 5d-tech/agents when the agent lives there). Then:

- Rename `gitignore` to `.gitignore` (`mv gitignore .gitignore`). npm drops
  files named `.gitignore`, so the template ships it without the dot.
- Replace `{{NAME}}` (a lower-case slug) and `{{TITLE}}` everywhere.
- Rename the `demo` namespace in `app/src/scene/contract.ts`,
  `app/src/scene/mock.ts`, `SYSTEM.md` and `OPENING.md`.
- Choose the build mode in `app/vite.config.ts` (`SCENE_MODE`):
  - `single` (default): one self-contained `scene/index.html`, installed
    with `show_scene` `path` = `scene`. Best for most scenes.
  - `dir`: a `scene/dist/` folder, installed with `show_scene` `path` =
    `scene/dist`. For big assets (video, wasm, many images) or when one file
    passes ~5 MB.
  Then make `agent.json` `files` and the install line in `SYSTEM.md` match.
- Copy `.agents/bundle-skills/scenes` into the agent's `.agents/skills/`, so the
  model knows the scene tools.
- Replace `icon.png`.

Then install the agent's packages, and `cd app && pnpm install && pnpm
dev`. With no host, the bridge runs the dev stub, so the flow can be clicked
through at once.

## 2. Shape

```
agent.json  SOUL.md  SYSTEM.md  OPENING.md  icon.png  .gitignore
package.json  tsconfig.json
src/server.ts              the agent: createAxeAgent, the prompts, the scene tools
scripts/build.ts           bun run build → dist/agent.js (the entrypoint)
app/
  src/main.tsx             imports scene/bridge FIRST, then React
  src/scene/               bridge, dev stub, mock, types, contract
  src/store.ts             useScene(): state, status, thinking, canAct, replaying
  src/pages/Flow.tsx       #/         the experience (placeholder)
  src/pages/Gallery.tsx    #/gallery  every component alone, sample data
  src/components/          one folder per component (see its README)
  src/theme/tokens.css     design tokens
scene/                     build output: the only scene files that ship
```

## 3. Work in this order

1. **Contract first.** Edit `src/scene/contract.ts` to the real state and
   inputs, and the scene section of `SYSTEM.md` to match: same names, fields
   and caps. Fix type errors in `Flow.tsx` after.
2. **Tokens.** Put the design's colours, type and spacing in
   `theme/tokens.css`. Components use the variables only.
3. **Components in the gallery.** Build each in `components/<name>/`, show it
   in `#/gallery` with sample data, check it at 390px. Components take props;
   they never import the bridge or store.
4. **Mock.** Make `src/scene/mock.ts` answer like the real agent, with real
   text lengths. Click the whole flow through in `pnpm dev`.
5. **Flow.** Put the components together in `pages/Flow.tsx`, driven by
   `useScene()`. Disable inputs unless `canAct`; show thinking whenever
   `thinking`.
6. **Build.** `pnpm build`. Delete any dot-files from `scene/` (a
   `.DS_Store` can invalidate a bundle) and check its size against the limits.
7. **Agent.** Write `SOUL.md`, the top of `SYSTEM.md` and `OPENING.md`, fill
   `agent.json` `about` and `runtime`. `bun run build`, then
   `aex run . --web`: try the opening, a full path, a reload (replay),
   and declining the scene.

## Rules the template already follows

- `base: "./"`, no sourcemaps, no `crossorigin`, no module preload, no
  `public/` folder. Import assets so Vite ships them with the scene.
- Hash routes only. No `<form>` (use buttons), no `localStorage`, no CDN
  fonts or scripts (install fonts as packages, e.g. `@fontsource/*`).
- Handlers register before React. The store marks replayed state, so speech
  and entrance animations can skip it (`replaying`).
- `agent.json` `files` lists the prompts, `dist/**`, `.agents/**` and the
  built scene, never `app/` or `src/`.

Limits, the `window.scene` API and the agent loop:
[platform-facts.md](../platform-facts.md).
