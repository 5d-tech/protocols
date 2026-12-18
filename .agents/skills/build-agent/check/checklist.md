# Pre-ship checklist, with how to check each item

`[E]` = must fix before packing. `[W]` = look at it; it can be fine.

## Manifest (`agent.json`)

- [E] `name`, `version` (x.y.z) and `manifestVersion: 1` are present.
- [E] `version` is bumped if this version was published before (versions
  are immutable).
- [W] `about` has no TODO text left.
- [W] No MCP has `required: true` unless the agent cannot work without it
  (it blocks launch until connected).
- [E] `visuals.icon` exists and is in `files`.
- [E] No `env.target`, unless the bundle ships x86-64 Linux binaries. Check:
  `aex pack --verbose .` lists each file and whether it ships; run `file` on
  any binary that ships and look for `ELF 64-bit ... x86-64`.

## What ships (`files`)

Check: `aex pack --verbose .` lists every include and exclude decision.

- [E] There is a `files` allowlist. Without one, pack ships everything
  (source, docs, `target/`). This happened to one agent.
- [W] Nothing like `app/`, `src/`, `game/`, `docs/`, `dev/`, `tests/`,
  `scripts/`, source maps, lockfiles or `*.axe` ships by accident.
- [E] No dot-files ship (`find scene -name '.*'`). A `.DS_Store` can
  invalidate a scene bundle.
- [E] `AGENTS.md` does not ship: `promptFiles` loads it in place of
  SYSTEM.md. Coding notes go in `CLAUDE.md`, also kept out of `files`.
- [E] `agent.json` has an `entrypoint`, and the file it starts
  (`dist/agent.js`) exists, is fresh, and is in `files`.
- [E] SOUL.md and SYSTEM.md (or the files the server reads) exist and ship.
- [E] If the agent has skills, `files` includes `.agents/**`.

## Scene install

Check: read the `show_scene` lines in SYSTEM.md and OPENING.md.

- [E] Pi's `show_scene` `path` points to a **folder** with an `index.html`,
  relative to the agent's `cwd`.
- [E] That file or folder exists and is in `files`.

## Scene size and files

Check: `du -sh <scene>`, `find <scene> -type f | wc -l`, `ls -R <scene>`.

- [E] At most 512 files, and at most 1 MiB of inline text in the bundle.
  Which files go inline depends on the agent's server. Pi's `show_scene`
  (with session files on) sends text files of 64 KiB or less inline, and
  binaries and larger text files as session files. A hand-written server
  chooses for itself: some put every text file inline. With one of those,
  keep the total of the text files under the 1 MiB limit.
- [W] Under ~8 MiB in all, so the scene loads quickly.
- [E] No `{ base64 }` bundle entries and no base64 bytes in `custom` data:
  a host rejects such a scene with `bundle-unsupported`.
- [E] Only one `.html` file in a bundle (its entry).
- [E] Only allowed extensions: html, js, mjs, css, json, map, txt, csv, svg,
  png, jpg, jpeg, gif, webp, avif, ico, woff, woff2, ttf, otf, mp3, wav, ogg,
  mp4, webm, wasm. (No `.glb`, `.riv`, `.gz`.)
- [E] File paths use only `A-Z a-z 0-9 . _ -` and `/`.

## Sandbox

Check: search the built scene, e.g.
`grep -rnE 'https?://|localStorage|<form|new Worker|eval\(' <scene>`.

- [E] No remote scripts, stylesheets, fonts, CSS imports or `url()` assets.
  (Plain `<a href="https://…">` links are fine; the host asks the person.)
- [E] No root-absolute URLs (`src="/assets/…"`). Use relative paths (Vite
  `base: "./"`).
- [W] `eval` / `new Function`: blocked when they run. Fine if inside a
  library on a path that never runs.
- [W] `localStorage`, IndexedDB, cookies: they fail. Fine only if guarded.
- [W] `<form>`: submission is blocked. Use buttons.
- [W] Start dedicated workers only from `blob:` URLs. Avoid shared memory.
- [W] `fetch` to the internet: blocked unless `setScene` declares the
  origin in `csp` (Pi's `show_scene` declares none).
- [W] `crossorigin` on loaded scripts or styles: can turn same-bundle loads
  into CORS requests. Strip it at build time.
- [E] The entry registers `scene.onInit` / `onEvent` / `onStatus` in its
  first script, before anything async.

## Build freshness

- [E] The scene was built after the last change to its source (compare
  modification times, or simply rebuild). `aex pack` does not build.

## Running agent

- [E] The agent card lists `scene.v1`:
  `curl -s localhost:<port>/portal.v1/ | grep scene.v1`. If not, check
  that the server turns scenes on; a stale guest image can also lack them:
  update `aex`, or rerun with a newer `--image`.
- [E] `aex pack . && aex check <name>.axe` both pass.

## Seen working

- [E] The opening, one full journey, a reload (replay draws, nothing is
  re-sent), and a declined scene (the agent finishes in chat).
- [W] Every screen at 1280 and 390 px width, looked at, not assumed.
