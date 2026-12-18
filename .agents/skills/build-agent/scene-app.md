# Build a scene app with scene-loop

A scene app is an agent with an event loop. The scene, the chat, the model's
tools, timers and background tasks all raise **events**, and code handles
each one in milliseconds. The model is the one slow, costly call in the
loop: a handler schedules a **turn** and never waits for it.

`@5d-tech/scene-loop` (on npm; source in
[5d-tech/packages](https://github.com/5d-tech/packages/tree/main/packages/scene-loop))
is that loop, on the scene
kit in `@5d-tech/agent-core` and the Portal server in `@portal-protocol/core`. Its
README has the full API; this guide is how to use it well. It needs its own
entry point (not a Pi agent). For the agent file,
`aex` and the sandbox in general, see [SKILL.md](SKILL.md).

Copy an example as a start. Two are single files beside this one, with
the scene's HTML inline:

| File | Shows |
|---|---|
| [scene-app-todo.ts](scene-app-todo.ts) | the core: state, a view the model reads, events, a question that is a turn, the events as the model's tools |
| [scene-app-focus.ts](scene-app-focus.ts) | time and background work: a timer derived from state, an internal event, a cue, a task with a worker that emits its result |

Each exports its app (for tests) and serves it when run as the entry point.
Put it in an agent folder as `src/main.ts`, add `agent.json` (section 7) and
a `package.json` with `@5d-tech/scene-loop` and `typebox`, then bundle it.
`packages/scene-loop/tests/skill-examples.test.ts` in 5d-tech/packages tests
both.

Larger ones, with the scene in its own file, are in
[5d-tech/agents](https://github.com/5d-tech/agents):

| Example | Start from it for |
|---|---|
| `tally` | the smallest app: one view, events, a model that uses the events as tools, a shell |
| `assistant` | saved state, background model calls (workers), timers from state, the runtime's tools in a task, cues |
| `cube` | the scene's keys and the model's tools as the same events; a shell for choreographies |
| `triage` | free text routed by a decision model: code acts when it is sure, the model answers the rest |
| `croaker` | a three.js character; a large library as a scene asset (`assets`), so the scene draws before the agent answers |

## 1. Design first: which piece does each input need

Write down every input the app takes, then give each one a row. This table
is the architecture; the code follows from it.

| The input… | Write |
|---|---|
| changes data the scene shows (add, tick, delete, move, settings) | an event whose handler changes state; a view shows it |
| needs judgment, language or knowledge (ask, summarize, plan) | an event that calls `loop.turn` |
| is something the model should know, but not answer now | `loop.note` |
| takes more than a second (a model call, a fetch, an import) | `loop.task`; the task emits an event when done |
| is something the model may also do from the chat | list the event in `turns.tools` |
| is free text that is sometimes an action, sometimes a question | a `prompt` handler that routes with `loop.decide` (`triage`) |
| happens at a time the app knows (a reminder, a daily briefing) | `timers`, derived from state |
| repeats or waits on a schedule the person asks for in words | `turns.shell`: the model starts a command that raises events |
| needs the scene's browser (measure, run code, operate an app) | `loop.request`, answered by `kit.handle` in the scene |
| is a sound, an animation or a toast | `loop.cue` |

Rules the shape enforces. Do not work around them:

- **Default to code.** An event that does not call `loop.turn` never costs
  a model call. A button is never a turn.
- **A handler never waits for the model.** `turn` returns an id; the answer
  is the agent's chat message and a `turn.end` event. The one model call a
  handler may wait for is `loop.decide`, a short typed decision.
- **Tasks never change state.** A task computes, then `task.emit`s an event
  whose handler changes state. Every state change runs in a handler, one at
  a time, so no locks.
- **Views are derived, never written.** The scene draws views; the loop
  runs them after every event and sends what changed to every open scene. A
  reloaded scene, a second chat and a restart all see the same thing.

## 2. The app

One `sceneApp({...})` call. A minimal one:

```ts
import { sceneApp } from "@5d-tech/scene-loop";
import { Type } from "typebox";
import scene from "./scene.html" with { type: "text" };

export const app = sceneApp({
  title: "Tally",
  description: "A tally you keep with the agent.",
  html: String(scene), // Bun's types call every .html a bundle: String() it
  state: { app: { load: () => ({ count: 0 }) } },
  views: { count: { of: ({ app }) => app.count, model: true } },
  events: (on) => ({
    add: on({
      description: "Adds to the tally; a negative number takes away.",
      args: Type.Object({ by: Type.Integer() }),
      run: ({ args, app }) => {
        app.count += args.by;
        return app.count; // the reply: to the scene, or the tool result
      },
    }),
    ask: on({
      args: Type.Object({ question: Type.String({ minLength: 1 }) }),
      run: ({ args }, loop) => {
        loop.turn(args.question); // queued; returns at once
      },
    }),
  }),
  turns: {
    model: "default", // an llm alias in agent.json
    system: "You keep a tally with the person. Answer in one or two sentences.",
    tools: ["add"],
  },
});
```

### State

- `state.app` is shared by every chat: `load()` once at start, `save(app)`
  after every event that ran. The loop does not persist it: write it where
  the agent keeps data (a file under `STATE_ROOT` in the sandbox).
- `state.session()` is per chat, in memory: a restart starts it again.
  Keep anything that must survive in `state.app`, keyed by what it is.
- Check a loaded file against its schema (`mismatch(schema, value)`) and
  start empty when it does not fit.

### Events

- Wrap each one in `on({...})`. That is what types `args` in `run`; a plain
  object leaves them `unknown`.
- `args` is a TypeBox schema; arguments that do not fit are refused before
  the handler runs. Validate in the handler before changing state: a
  handler that throws keeps the changes it made.
- `description` is what the model reads when the event is a tool. Write it
  for the model.
- `internal: true` for events only code raises (timers, tasks): the scene
  cannot send them and the model cannot call them.
- Names may have dots (`todo.add`); the model's tool is `todo_add`.
- The return value is the reply. Return what the caller needs next (the new
  count, the new item's id), not a status message.

### Views

- `of(scope)` is pure: state in, JSON out. It runs after every event.
- `family: true` returns a record; the scene gets one slot per key
  (`name:key`), and a key that goes away is set to null. Use it for many
  items that change one at a time (cards on a board, apps on a desktop).
- `model: true` makes the model read the view too: all of them at the start
  of a turn, and what changed before each later step of the same turn
  (whatever changed it: its own tools, a task, a timer). For a large view
  give a summary, `model: (todos) => \`${todos.length} open\``. Mark every
  view the model needs to act correctly; without it, the model guesses or
  burns steps looking.

### Turns

`turns` is the conversation model:

| Field | Meaning |
|---|---|
| `model` | an llm alias in `agent.json` |
| `system` | the system prompt; keep it stable (it is the cached prefix) |
| `context(scope)` | extra text read at each turn's start, for what is not a view |
| `tools` | event names the model may call |
| `runtime: true` | also the runtime's tools (`show_tools`, `use_tool`), for the person's connected services |
| `shell: true` | also `bash` and `bash_background`, when the host allows a shell (section 4) |
| `maxRounds` | tool steps per turn; default 8 |
| `run(turn)` | your own turn, in place of the default tool loop |

The model always has `view_scene` as well: every view and the background
tasks, now.

`loop.turn(input, options)` modes, for when the model is busy:

| Mode | Use for |
|---|---|
| `queue` (default) | a question; it runs after the running turn |
| `steer` | more input for the running turn (table talk in a game) |
| `replace` with `key` | the newest of a kind wins (a search box) |
| `interrupt` | urgent input: cancels the running turn |

Handle `turn.end` (`{ turnId, text, stopReason }`) to put the answer in a
view (the `assistant` example shows it in the scene).

### The chat box

Without `prompt`, every chat message is a turn. With it, code decides:

```ts
prompt: async ({ text, app }, loop) => {
  const said = await route(text, app, loop);
  return said; // a string: the agent's reply, no model call
               // undefined: route called loop.turn, the model answers
},
```

A `loop.turn` inside `prompt` runs in the prompt's own turn.

### Routing with a decision model

`loop.decide(alias, state, questions)` asks a `systemone` alias (Jev) and
returns typed answers with probabilities. Act in code only when it is sure;
hand the rest to the model:

```ts
const answer = await loop.decide("triage", `Input: ${text}`, TRIAGE);
const sure = (answer.kind.probabilities[answer.kind.choice] ?? 0) >= 0.75;
if (sure && answer.kind.choice === "todo") {
  await loop.emit("todo.add", { text });
  return `Added "${text}".`;
}
loop.turn(text, { mode: answer.urgent.score >= 2.5 ? "interrupt" : "queue" });
```

Make the options the data itself (a `choice` question whose criteria are the
open to-dos by id), never match text in code. Declare the questions `as
const` so the answers are typed. Jev is served only through the platform
broker; outside it, `serveApp({ decideWith: "default" })` lets an llm alias
stand in, uncalibrated.

## 3. Background work, timers and the runtime

**Tasks.** `loop.task(label, async (task) => {...}, { key })` returns at
once; the chat's scene lists it with progress and a Cancel button
(`kit.onTask`). The task belongs to the session of the event that starts it:
the loop sets it, and the app never names a session. It stops when that chat
closes. Inside:

- `task.run(worker, input)`: one model call with a fixed role. Declare it
  with `defineWorker({ model, system, result })`; with a `result` schema the
  model answers in JSON and the result is checked.
- `task.progress(text)`, `task.signal` (cancelled), `task.state()` (a copy).
- `task.emit(event, args)` to change state, through a handler.
- `task.runtime?.tools()` and `.use(name, args)`: the runtime's tools. A call
  that needs the owner's approval shows the task as waiting, and is a block
  in the task's chat on the wire (the card lists `blocks`); the host's
  `recheck` retries it at once. When the wait budget runs out (2 min per
  task), `use` returns an error result that says the call still waits:
  handle `isError`.

With a `key`, a running task of that key is returned instead of a second
one (a refresh button pressed twice).

**Timers** are derived from state, like views, and worked out again after
every event:

```ts
timers: {
  "reminder.due": ({ app }) =>
    app.reminders.map((r) => ({ at: r.at, args: { id: r.id } })),
  "briefing.refresh": () => [{ daily: "07:30" }],
},
```

A spec is `{ at }`, `{ every: ms }` or `{ daily: "HH:MM" }` (local time).
Removing the item removes its timer, and a restart needs no scheduling code.

**Each chat has its own timers.** The loop works out `timers` for each open
chat (`scope` has its `session` state and `sessionId`) and fires each timer
into that chat, so a task the timer's event starts, and an approval that
task waits for, stay there. A chat gets its timers when it opens, and they
stop when it closes. A timer from a chat's `session` state is that chat's
only; a timer from `app` state is in every open chat, so do its work once
(the reminder above is gone after the first run; the briefing's task has a
`key`).

**Long timers wake a sleeping sandbox.** An `at` or `daily` timer two
minutes or more away is also stored in the runtime as a scheduled resume,
so it fires while the sandbox sleeps; the app writes nothing for it. Add
`"schedule": ["resume"]` to `runtime` in `agent.json`, or the first one asks
the owner. Keep such a timer in `app` state: `session` state is gone after a
restart. See "Long timers wake a sleeping sandbox" in the scene-loop README.

## 4. A shell, for what the person asks to repeat

With `turns.shell: true`, the model gets `bash` (waits, 30 s by default) and
`bash_background` (keeps running as a task the person sees and can cancel).
A command raises an event by printing one line:

```
__EVENT={"event":"add","args":{"by":3}}
```

So "add the Fibonacci numbers every 5 seconds" is one model call: the model
writes a loop, and the loop drives the app. Only `turns.tools` events may be
raised. `serveApp` allows the shell only in a sandbox (the harness sets
`WORKSPACE_ROOT`); `dev.ts --allow-shell` allows it on your machine. The
tools tell the model which interpreters are installed, and tell it to end
its turn rather than wait. A background command stops when the agent
restarts. Commands get no credentials in their environment, but that is not
a security boundary in a sandbox; see the README.

## 5. The scene

The scene is one HTML document (`html`). It runs in a sandboxed frame with
`window.kit`:

```js
kit.view("count", (count, replay) => draw(count)); // now, and on change
kit.family("card", (key, card, replay) => drawCard(key, card)); // null: gone
await kit.send("add", { by: 1 });                  // resolves with the reply
kit.send("search", { q }, { latest: "search" });   // newest wins
kit.onTurn(({ active, queued }) => showThinking(active));
kit.onTask((tasks) => drawTasks(tasks));           // with kit.cancelTask(id)
kit.onAnswer((text) => showAnswer(text));          // the agent's messages
kit.onCue("chime", (data) => play(data));          // live only, never on replay
kit.handle("measure", async (data) => measure(data)); // answers loop.request
```

Rules:

- **No `<form>` submits**: the frame is `sandbox="allow-scripts"`. Use a
  `<button type="button">` and an Enter key handler on the input.
- Give `<html lang="en">` and `type="button"` on every button (Biome checks
  both).
- Draw only from views. Never keep a second copy of state in the scene,
  and never change the display before the reply: the view arrives at once.
- Send events, never chat text, for anything code answers.
- Show tasks (`kit.onTask`) whenever the app or the model can start one, so
  the person can see and cancel it.
- One scene per session: the loop installs it on the first turn.

## 6. Test without a server

```ts
import { firstStep, testApp } from "@5d-tech/scene-loop/testing";

const t = await testApp(app, {
  models: {
    complete: (alias, messages, tools) =>
      firstStep(messages) ? { calls: [{ name: "add", args: { by: 5 } }] } : "It is 5.",
    decide: () => ({ kind: { choice: "todo", probability: 0.9 }, urgent: 0 }),
  },
  now: "2026-11-05T09:00:00",
});
await t.send("add", { by: 3 });
expect(t.view("count")).toBe(3);
expect(t.completions()).toEqual([]); // a button cost no model call
await t.send("ask", { question: "Add five." });
expect(t.turns()).toEqual(["Add five."]);
await t.clock.advance("30m"); // fires timers on the way
console.log(t.explain());     // every event, who raises it, what it did
```

- `firstStep(messages)` is true at a turn's first step. Branch on it, not on
  "the last message is from the user": the loop adds a user message when
  the scene changed mid-turn.
- `t.send` waits until nothing runs. For a task that never ends, call
  `t.engine.dispatch(name, args, "scene", "s1")` and poll.
- `shell: true` in `testApp` runs real commands.
- `runtime` (a fake `RuntimeTools`) and `approvalWait` in `testApp` test a
  gated call: `t.blocks()` lists the task's block events, `t.recheck(id)`
  wakes the wait (`tests/approvals.test.ts` in `@5d-tech/scene-loop`'s
  source).
  `t.close(session)` closes a chat: its tasks and timers stop.
- Read `t.explain()` once: any event marked "turn" that should be code is a
  design error.
- For the wire, `serveApp` with `serveFetch` and `openScene` from
  `@5d-tech/agent-core/testing` (`tests/serve.test.ts` in `@5d-tech/scene-loop`'s
  source).

## 7. Serve, run and pack

`main.ts`, the entry point:

```ts
import { serveApp } from "@5d-tech/scene-loop";
import { app } from "./app.ts";

const agent = await serveApp(app, {
  // From src/main.ts and from the bundle in dist/, the manifest is one up.
  manifestPath: new URL("../agent.json", import.meta.url).pathname,
});
Bun.serve({
  hostname: process.env.HOST,
  port: Number(process.env.PORT ?? 8080),
  fetch: agent.fetch,
  idleTimeout: 255,
});
console.log(`serving on ${process.env.HOST ?? "localhost"}:${process.env.PORT ?? 8080}`);
```

`agent.json` (only the parts that matter here):

```json
{
  "manifestVersion": 1,
  "name": "tally",
  "version": "0.1.0",
  "about": { "summary": "A tally you keep with the agent." },
  "files": ["dist/**"],
  "runtime": {
    "model": {
      "default": { "recommended": ["deepseek/deepseek-v4-flash"], "capabilities": ["tool_use"] }
    },
    "mcp": {}
  },
  "entrypoint": "bun dist/agent.js",
  "env": { "requires": ["bun"] }
}
```

- The summary goes in `about.summary`; a top-level `description` fails
  `aex run`.
- A `systemone` alias (Jev) has `"type": "systemone"` and needs a model id
  the platform catalog has.
- Bundle, then run: `bun build src/main.ts --target bun --outfile
  dist/agent.js`, then `aex run . --web`. The HTML is bundled into
  `agent.js`, so `files` needs only `dist/**`.
- Locally, each example's `dev.ts` (`bun run dev`) serves the app in the
  local scene host (`tools/scene-host` in 5d-tech/agents) with a scripted model
  (`--fake-model`); `--model <id>` picks an OpenRouter model for the
  `default` alias.

## 8. When it goes wrong

| Symptom | Cause, and fix |
|---|---|
| "I ran out of steps" | The model polled or repeated tool calls. Mark the views it needs `model: true`; for repeating work, `turns.shell`; raise `maxRounds` only after that. |
| The model acts on stale numbers | The view is not `model: true`, so it saw the state only through `context` at the start. |
| A button feels slow | Its event calls `loop.turn` or waits in a handler. Make it code; move slow work to a task. |
| Every event waits for one | A handler awaits something slow (`request`, a fetch). Move it to a task. |
| The scene shows old data after a reload | Something writes the scene directly. Draw only from views. |
| A form does nothing | Forms never submit in the scene's frame: a button and Enter. |
| `args` is `unknown` in a handler | The event is not wrapped in `on({...})`. |
| A scripted test model loops | It branched on the last message's role: use `firstStep`. |
| `aex run` fails at once | `description` at the top of `agent.json`, a missing `dist/agent.js`, or a model id the catalog does not have. |
| "card did not respond" in `aex run` | The process crashed or never listened: run `bun dist/agent.js` with `PORT` set to see why, or check the `--port` is free. |

Before you finish: every input has a row in section 1, every view the model
needs says `model: true`, the tests cover a button (no completions), a turn
and any timer, and `explain()` reads the way you designed it.
