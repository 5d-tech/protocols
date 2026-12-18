// A to-do list with an assistant, in one file: the smallest useful scene
// app on @5d-tech/scene-loop (see scene-app.md beside this file).
//
//   - Adding, ticking and removing are events: code, answered at once, never
//     the model.
//   - The list is a view. The scene draws it, and the model reads it too
//     (`model`), so it always knows what is on the list.
//   - "Ask" is the one event that is a model turn. The model can add and tick
//     items itself: those events are its tools.
//
// Build: bun build scene-app-todo.ts --target bun --outfile dist/agent.js
// agent.json: "entrypoint": "bun dist/agent.js", "files": ["dist/**"], and a
// "default" llm alias with "capabilities": ["tool_use"].

import { sceneApp, serveApp } from "@5d-tech/scene-loop";
import { type Static, Type } from "typebox";

const Todo = Type.Object({
  id: Type.String(),
  text: Type.String(),
  done: Type.Boolean(),
});
type Todo = Static<typeof Todo>;
/** The app's state: one list, shared by every chat. */
type TodoList = { todos: Todo[] };

// The scene. Its frame cannot submit forms: a button and the Enter key.
const HTML = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>To do</title>
<style>
  body { font: 15px system-ui; margin: 16px; max-width: 560px; }
  .row { display: flex; gap: 8px; margin: 8px 0; }
  input[type=text] { flex: 1; font: inherit; }
  ul { list-style: none; padding: 0; }
  li { display: flex; gap: 8px; align-items: center; padding: 3px 0; }
  li span { flex: 1; }
  .done span { text-decoration: line-through; opacity: .6; }
  #answer { color: #555; }
</style></head><body>
<div class="row"><input type="text" id="item" placeholder="Add a to-do"><button type="button" id="add">Add</button></div>
<ul id="list"></ul>
<div class="row"><input type="text" id="question" placeholder="Ask about your list"><button type="button" id="ask">Ask</button></div>
<p id="busy" hidden>Thinking…</p>
<p id="answer"></p>
<script>
  const $ = (id) => document.getElementById(id);
  const onEnter = (input, go) => {
    $(input).onkeydown = (event) => { if (event.key === "Enter") go(); };
  };

  // The view: drawn now, and again whenever the list changes.
  kit.view("todos", (todos) => {
    $("list").replaceChildren(...todos.map((todo) => {
      const li = document.createElement("li");
      li.className = todo.done ? "done" : "";
      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = todo.done;
      box.onchange = () => kit.send("todo.done", { id: todo.id, done: box.checked });
      const text = document.createElement("span");
      text.textContent = todo.text;
      const remove = document.createElement("button");
      remove.type = "button";
      remove.textContent = "×";
      remove.onclick = () => kit.send("todo.remove", { id: todo.id });
      li.append(box, text, remove);
      return li;
    }));
  });

  // Events: code answers them at once, even while the model is busy.
  const add = () => {
    const text = $("item").value.trim();
    if (!text) return;
    kit.send("todo.add", { text });
    $("item").value = "";
  };
  $("add").onclick = add;
  onEnter("item", add);

  // The one input that is a model turn.
  const ask = () => {
    const question = $("question").value.trim();
    if (!question) return;
    kit.send("ask", { question });
    $("question").value = "";
  };
  $("ask").onclick = ask;
  onEnter("question", ask);
  kit.onTurn((turn) => { $("busy").hidden = !turn.active; });
  kit.onAnswer((text) => { $("answer").textContent = text; });
</script>
</body></html>`;

export const todoApp = sceneApp({
  title: "To do",
  description: "A to-do list you keep with an assistant.",
  html: HTML,
  // One list for the app, shared by every chat. Kept in memory here; save it
  // with `save(app)` (to a file under STATE_ROOT) to keep it across restarts.
  state: { app: { load: (): TodoList => ({ todos: [] }) } },
  views: {
    todos: {
      of: ({ app }) => app.todos,
      // The model reads the list too: in full at a turn's start, and what
      // changed before each later step.
      model: true,
    },
  },
  events: (on) => ({
    "todo.add": on({
      description: "Adds a to-do. Returns its id.",
      args: Type.Object({ text: Type.String({ minLength: 1 }) }),
      run: ({ args, app }) => {
        const id = crypto.randomUUID().slice(0, 8);
        app.todos.push({ id, text: args.text, done: false });
        return id;
      },
    }),
    "todo.done": on({
      description: "Ticks a to-do off, or back on with done: false.",
      args: Type.Object({ id: Type.String(), done: Type.Boolean() }),
      run: ({ args, app }) => {
        const todo = app.todos.find((item) => item.id === args.id);
        if (!todo) throw new Error(`there is no to-do ${args.id}`);
        todo.done = args.done;
      },
    }),
    "todo.remove": on({
      args: Type.Object({ id: Type.String() }),
      run: ({ args, app }, loop) => {
        const todo = app.todos.find((item) => item.id === args.id);
        if (!todo) return;
        app.todos = app.todos.filter((item) => item !== todo);
        // The model hears of it at its next turn; no turn starts now.
        loop.note(`The person removed "${todo.text}".`);
      },
    }),
    ask: on({
      args: Type.Object({ question: Type.String({ minLength: 1 }) }),
      run: ({ args }, loop) => {
        loop.turn(args.question); // queued; the handler returns at once
      },
    }),
  }),
  turns: {
    model: "default",
    system:
      "You help the person with their to-do list. Answer in one or two sentences. Use the tools to change the list when they ask you to.",
    // Removing stays the person's: it is not one of the model's tools.
    tools: ["todo.add", "todo.done"],
  },
});

// Run only as the entry point, so a test can import `todoApp`.
if (import.meta.main) {
  const agent = await serveApp(todoApp, {
    // The bundle is dist/agent.js; agent.json is one folder up.
    manifestPath: new URL("../agent.json", import.meta.url).pathname,
  });
  Bun.serve({
    hostname: process.env.HOST,
    port: Number(process.env.PORT ?? 8080),
    fetch: agent.fetch,
    idleTimeout: 255,
  });
  console.log(`to do: serving on port ${process.env.PORT ?? 8080}`);
}
