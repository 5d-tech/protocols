# Scene check

Part of the build-agent skill ([SKILL.md](../SKILL.md)). Limits and sandbox rules: [platform-facts.md](../platform-facts.md).

Go through it before every `aex pack`, publish or demo. Each item is a
mistake that has cost a wasted release in more than one agent.

## How to run it

1. Open [checklist.md](checklist.md). Work through every section, in order,
   against the agent folder. Each item says how to check it (a command to
   run, or a file to read).
2. Record the result per item: pass, fail, or "warning judged safe" with the
   reason. `[E]` items must pass. `[W]` items are questions: a
   `new Function` inside a library is fine if that code path never runs.
3. Fix the failures, rebuild the scene, and check those items again.

## The order matters

- **Build first.** `aex pack` ships whatever is on disk; a stale `dist/` is
  a common failure.
- **Static checks before running.** Most failures (allowlist, size, file
  types, remote assets, path vs dir) show up by reading files.
- **Then run it:** `aex run <agent-dir> --web`, confirm `scene.v1` in the
  agent card, and walk the journeys.
- **Then look at it.** Open every screen at 1280 and 390 px wide and look:
  clipped text, overlapping controls, unreadable contrast, a missing
  "thinking" state, anything unfinished. Take screenshots if the review will
  be shared.

## If a scene does not appear

1. Is `scene.v1` in the agent card? The agent's own server writes the card:
   a Pi agent lists it unless `scenes: false`.
2. Does the install line give `show_scene` `path` a folder with an
   `index.html`, relative to the agent folder? Is `dist/agent.js` fresh?
3. Did the person approve it? Every install asks once.
4. In `aex chat`, press Ctrl+] to open the scene. If Chromium is missing,
   run `aex scenes install` and retry. For a terminal without Kitty graphics,
   try `--scene-renderer window` on a desktop or use `aex run --web`.
5. Port conflict: did `aex run` report "ready" on a port another agent holds?

## If the scene loads blank

1. Open the browser console for the scene frame: blocked requests show the
   remote asset or absolute path.
2. Check the handlers are registered before async work (replay can be missed).
3. Check the bundle has exactly one `.html` and only allowed file types.

## Done means

- Every `[E]` item passes; every `[W]` item has a recorded reason.
- `aex pack` and `aex check` pass (or say why they were not run).
- The scene was seen working in `aex run --web`, including a reload and a
  declined scene.
- `version` is bumped if this version was published before.

Platform rules behind each item: [platform-facts.md](../platform-facts.md).
