# HTML mockup

Part of the build-agent skill ([SKILL.md](../SKILL.md)). Limits and sandbox rules: [platform-facts.md](../platform-facts.md).

Try the experience before committing to build it. A mockup is cheap to throw
away and quick to change, and it shows problems a written plan hides: how the
wait feels, how much text fits on a phone, whether the first screen invites
action.

## 1. Start from the template

Copy `templates/mockup.html` to `docs/mockups/<name>/mockup.html` (and
`templates/compare.html` beside it when comparing directions). Replace
`{{TITLE}}`. Then edit, in this order:

1. **`VARIANTS` + the `body[data-variant]` CSS blocks.** One block per design
   direction: tokens only (colours, radius, font). If the project has a
   design brief or tokens, copy them into variant `a`.
2. **`STATES`**: named full states, in the same shape the real contract will
   use (`say`, the step, the content). One per screen worth presenting.
3. **`render(state, ui)`**: how one state looks. `ui.thinking`, `ui.canAct`,
   `ui.replay` are given. Keep it one function; split into helpers as it grows.
4. **`reply(name, data, state)`**: how the fake agent answers an input.
   Return the next full state.
5. **`SCRIPT`**: the story autoplay tells, as timed inputs.

## 2. Make it feel real

- **Real waits.** Default think time is 1.8 s; real turns take 3–60 s. Try
  the slider at 8 s: if the screen feels dead, the design needs a better
  waiting state (motion, progress text, something to do).
- **Real text.** Write `say` lines and content at the length the model will
  actually produce. Lorem ipsum hides layout problems.
- **Phone first.** Check every state at 390px (`compare.html` shows both).
- **One decision per input.** Each click the person makes is a model turn in
  the real agent. If a screen needs many clicks, keep them local (no `input()`)
  and send one decision at the end.

## 3. Present it

| Link | Use |
|---|---|
| `mockup.html#state=pick` | jump to a screen in a meeting |
| `mockup.html#autoplay&fast` | a hands-free walk-through |
| `mockup.html#variant=b` | one direction |
| `mockup.html#nodemo` | clean screenshots or a screen recording |
| `compare.html#autoplay&fast` | all directions playing side by side |

Open every state at desktop and 390px width (`#state=<name>&nodemo`) and look
at it before showing anyone; take screenshots for the record. Record a
walk-through by screen-recording `#autoplay&nodemo`.

## 4. After the mockup

- Write down what was decided (direction, screens, waits) in the project's
  decision log. Keep the mockup in `docs/mockups/` as the reference.
- To build the real scene: the `STATES` shapes become the scene's contract,
  the chosen variant's tokens become the scene's tokens, and `render()`
  becomes components, or the mockup's HTML is kept as a plain scene.
- The mockup also runs as a real scene as-is (it renders any full-state event
  with a `say` field), which is enough for a quick `show_scene` test.

[checklist.md](checklist.md) has the review checklist. Sandbox rules:
[platform-facts.md](../platform-facts.md).
