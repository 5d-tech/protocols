# Contract rules, and why

## One full-state event per scene

Send the whole state under one name (`<ns>.state`) and let the scene replace
what it has. Do not send patches.

- Replay is then trivial: the scene draws the last state it saw.
- A model that forgets a field cannot corrupt the scene silently: the scene
  shows exactly what the model sent, and the bug is visible.
- Cost: each update repeats unchanged fields. Keep state small (under 60 KB;
  the hard limit is 64 KiB per update) and move big, static content into the
  scene's own files.

Extra events (`<ns>.say`, `<ns>.toast`) are fine for things that are not
state: a line to speak once, a sound to play. Give each a unique `id` so the
scene can act on it once and skip it during replay.

## Scene inputs are decisions

When the model drives the scene, every `scene.send` becomes a model turn
(seconds to a minute).

- Send when the person decides: picks, submits a step, confirms.
- Keep everything else in the scene: tabs, toggles, hovers, drafts, previews.
- Put everything the agent needs in the input's data. Do not rely on the
  agent remembering what the scene showed.
- If input must be handled with no model turn (games, instant commands), the
  agent needs code that answers it (`ownInput`, `sceneApp()` calls), not the
  model.

## Echoes and replay

- The scene's own sends come back as events with a `commandId`. They are not
  agent output. The bridge drops them.
- On load, the host replays the whole log with `replay: true`. Draw, never act.
- `scene.send` resolves on acceptance, not on reply. The bridge waits for the
  echo before it allows the next input.

## Names

`<namespace>.<thing>`, lower case: `trip.state`, `trip.choose`. The namespace
is short and unique to the agent. Bump a version number in the contract when a
change would break old logs, and make the scene accept the old shape for one
version.

## Values

- JSON only. `undefined` in scene data fails the whole turn with an error that
  does not name the field: use `null`.
- Plain text, never HTML, in every field the model writes.
- Give caps for model-written text in the field notes ("1-2 short sentences",
  "at most 40 characters"). Models respect a stated cap far better than an
  implied one.
- Validate in the scene: an unknown `step` falls back to a safe screen, a
  missing list is an empty list. Never crash on model output.

## The declined path

Every contract says what the agent does when the person declines the scene,
or the client cannot show scenes: usually the same steps in
chat, with `ask_user` buttons for choices. Test it once per release.
