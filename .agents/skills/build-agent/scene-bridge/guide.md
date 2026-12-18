# Scene bridge

Part of the build-agent skill ([SKILL.md](../SKILL.md)). Limits and sandbox rules: [platform-facts.md](../platform-facts.md).

Every scene needs the same connection to its agent. Copy it from here; do not
re-write it.

## Files to copy into the scene

| Scene type | Copy | Into |
|---|---|---|
| TypeScript (React, Vite) | `templates/ts/` (types, bridge, devStub, mock, contract) | `src/scene/` |
| Plain JS (HTML, canvas, a game page) | `templates/js/` (scene-bridge, mock, contract) | next to the entry HTML |

Import the bridge **first**: before React renders, before wasm loads. It
registers the host handlers at load time and keeps every event, so code that
subscribes later still gets the full replay.

## The contract

1. Edit the contract file (`contract.ts` or `contract.js`): rename the
   `demo` namespace, then write the full-state shape, its empty value, and
   the scene inputs. Put length caps in comments.
2. Copy `templates/system-scene-section.md` into the agent's `SYSTEM.md` and
   fill it in with the **same** names, fields and caps.
3. Whenever one changes, change the other in the same edit. Both files say
   so at the top.

Read [contract-rules.md](contract-rules.md) before designing the state.

## Using the bridge

```ts
import { onAgent, onStatus, send, canAct, isWaiting } from "./scene/bridge";
onAgent((name, data, replay) => { if (name === STATE) render(data); });
onStatus(() => setInputsEnabled(canAct()));     // also fires when an input starts/ends waiting
button.onclick = () => send(PICK, { optionId }); // false = not live, or one already waiting
```

- Show "thinking" whenever `isWaiting()` or `status.busy`. Real turns take
  3–60 seconds; the scene must never look frozen.
- Never act during replay: no sends, no sounds, no speech. `replay` is passed
  to every listener for this.
- Fill `mock.ts` / `mock.js` with replies that feel like the real agent
  (real text lengths). The dev stub uses it.

## Try it without an agent

Open the scene with no host (`vite dev`, or the HTML file served locally):
the bridge finds no `window.scene` and runs the dev stub, which answers with
the mock after a short "thinking" delay. In the browser console,
`__dev.emit(name, data)` sends any state, and `__dev.readOnly()`,
`__dev.hide()`, `__dev.show()` try the other host states.
`__dev.insets({ bottom: 85 })` draws a stand-in host bar over the bottom
edge and reports it as the safe-area insets, so you can check that no
control sits under it.

The dev stub does not apply the sandbox. Test the real thing with
`aex run <agent-dir> --web`, including a reload (replay) and declining the
scene once.

## Rules the agent side must follow

They are in the SYSTEM.md section template; keep them.

- Install once per conversation. Update with `update_scene`, never a second `show_scene`.
- One full-state update per input, as the last action of the turn. The scene replaces, never merges.
- Every input costs a model turn: send decisions, not keystrokes. Keep local UI (tabs, hovers) local.
- The agent works in chat alone when the scene is declined or the client has no scenes.

Platform limits and the `window.scene` API: [platform-facts.md](../platform-facts.md).
