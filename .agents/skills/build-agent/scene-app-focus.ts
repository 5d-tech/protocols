// A focus timer with a coach, in one file: time and background work in a
// scene app on @5d-tech/scene-loop (see scene-app.md beside this file).
//
//   - The timer is derived from state: while a session runs, `timers` says
//     when it ends. No setTimeout, and a restart needs no scheduling code.
//   - When it ends, an internal event logs it, plays a chime in every open
//     scene (a cue), and starts a task.
//   - The task makes one model call (a worker) for a short summary of the
//     day, then emits an event that stores it. Tasks never change state.
//   - The model can start and stop a session from the chat: those events are
//     its tools.
//
// Build: bun build scene-app-focus.ts --target bun --outfile dist/agent.js
// agent.json: "entrypoint": "bun dist/agent.js", "files": ["dist/**"], and a
// "default" llm alias with "capabilities": ["tool_use"].

import { defineWorker, sceneApp, serveApp } from "@5d-tech/scene-loop";
import { Type } from "typebox";

type Focus = {
  /** The running session, or null. */
  current: { label: string; minutes: number; endsAt: number } | null;
  done: { label: string; minutes: number; endedAt: number }[];
  summary: string;
};

const HTML = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Focus</title>
<style>
  body { font: 15px system-ui; margin: 16px; max-width: 560px; }
  #clock { font-size: 56px; font-variant-numeric: tabular-nums; margin: 8px 0; }
  .row { display: flex; gap: 8px; margin: 8px 0; }
  input { font: inherit; }
  #label { flex: 1; }
  #minutes { width: 4em; }
  ul { padding-left: 18px; color: #555; }
  #summary { white-space: pre-wrap; }
  #toast { position: fixed; top: 12px; right: 12px; padding: 10px 14px; border-radius: 8px; background: #fd4; color: #000; }
</style></head><body>
<div id="clock">--:--</div>
<div id="now"></div>
<div class="row">
  <input id="label" placeholder="What are you working on?">
  <input id="minutes" type="number" min="1" value="25">
  <button type="button" id="start">Start</button>
  <button type="button" id="stop">Stop</button>
</div>
<h3>Done today</h3>
<ul id="done"></ul>
<p id="summary"></p>
<ul id="tasks"></ul>
<div id="toast" hidden></div>
<script>
  const $ = (id) => document.getElementById(id);
  let endsAt = null;

  // The countdown is drawn from the view; only the ticking is local.
  kit.view("current", (current) => {
    endsAt = current ? current.endsAt : null;
    $("now").textContent = current ? current.label : "Not focusing.";
  });
  setInterval(() => {
    if (endsAt === null) { $("clock").textContent = "--:--"; return; }
    const left = Math.max(0, Math.round((endsAt - Date.now()) / 1000));
    $("clock").textContent = String(Math.floor(left / 60)).padStart(2, "0") + ":" + String(left % 60).padStart(2, "0");
  }, 250);
  kit.view("done", (done) => {
    $("done").replaceChildren(...done.map((item) => {
      const li = document.createElement("li");
      li.textContent = item.label + " (" + item.minutes + " min)";
      return li;
    }));
  });
  kit.view("summary", (text) => { $("summary").textContent = text; });

  // Events.
  const start = () => {
    const label = $("label").value.trim() || "Focus";
    kit.send("focus.start", { label, minutes: Number($("minutes").value) || 25 });
  };
  $("start").onclick = start;
  $("label").onkeydown = (event) => { if (event.key === "Enter") start(); };
  $("stop").onclick = () => kit.send("focus.stop");

  // Background work, with Cancel; and the chime, live only.
  kit.onTask((tasks) => {
    $("tasks").replaceChildren(...tasks.filter((task) => task.status === "running").map((task) => {
      const li = document.createElement("li");
      li.textContent = task.label + (task.progress ? ": " + task.progress : "");
      const cancel = document.createElement("button");
      cancel.type = "button";
      cancel.textContent = "Cancel";
      cancel.onclick = () => kit.cancelTask(task.id);
      li.append(" ", cancel);
      return li;
    }));
  });
  kit.onCue("chime", ({ label }) => {
    $("toast").textContent = "Done: " + label;
    $("toast").hidden = false;
    setTimeout(() => { $("toast").hidden = true; }, 6000);
  });
</script>
</body></html>`;

/** One model call with a fixed role, run in a task. Its text is the result. */
const summarize = defineWorker({
  model: "default",
  system:
    "You coach someone through a day of focused work. In two short sentences, sum up what they did and suggest what to do next.",
});

export const focusApp = sceneApp({
  title: "Focus",
  description: "A focus timer with a coach.",
  html: HTML,
  // Kept in memory here; give `save(app)` to keep it across restarts.
  state: {
    app: {
      load: (): Focus => ({ current: null, done: [], summary: "" }),
    },
  },
  views: {
    // The model reads what is running now, but not the whole log.
    current: { of: ({ app }) => app.current, model: true },
    done: {
      of: ({ app }) => app.done,
      model: (done) => `${Array.isArray(done) ? done.length : 0} sessions`,
    },
    summary: { of: ({ app }) => app.summary },
  },
  events: (on) => ({
    "focus.start": on({
      description: "Starts a focus session. Replaces one that is running.",
      args: Type.Object({
        label: Type.String({ minLength: 1 }),
        minutes: Type.Integer({ minimum: 1, maximum: 180 }),
      }),
      run: ({ args, app }) => {
        app.current = {
          label: args.label,
          minutes: args.minutes,
          endsAt: Date.now() + args.minutes * 60_000,
        };
      },
    }),
    "focus.stop": on({
      description: "Stops the running focus session early, without logging it.",
      run: ({ app }) => {
        app.current = null;
      },
    }),
    // Raised by the timer below, never by the scene or the model.
    "focus.end": on({
      internal: true,
      run: ({ app }, loop) => {
        const ended = app.current;
        if (!ended) return;
        app.current = null;
        app.done.push({ ...ended, endedAt: Date.now() });
        // The timer fires in each open chat; the first run does the work,
        // and tells every chat.
        loop.cue("chime", { label: ended.label }, { to: "all" });
        loop.note(`The focus session "${ended.label}" ended.`, { to: "all" });
        const done = app.done.map(
          (item) => `${item.label} (${item.minutes} min)`,
        );
        // Background work: it reads, calls the model, and emits the result.
        loop.task(
          "Writing the summary",
          async (task) => {
            task.progress("asking the coach");
            const text = await task.run(summarize, done.join("\n"));
            await task.emit("summary.set", { text });
          },
          { key: "summary" },
        );
      },
    }),
    "summary.set": on({
      internal: true,
      args: Type.Object({ text: Type.String() }),
      run: ({ args, app }) => {
        app.summary = args.text;
      },
    }),
    ask: on({
      args: Type.Object({ question: Type.String({ minLength: 1 }) }),
      run: ({ args }, loop) => {
        loop.turn(args.question);
      },
    }),
  }),
  // While a session runs, its end is a timer. Worked out again after every
  // event: stopping the session removes it.
  timers: {
    "focus.end": ({ app }) => (app.current ? [{ at: app.current.endsAt }] : []),
  },
  turns: {
    model: "default",
    system:
      "You coach the person through focused work. Answer in one or two sentences. Start or stop a session when they ask.",
    tools: ["focus.start", "focus.stop"],
  },
});

if (import.meta.main) {
  const agent = await serveApp(focusApp, {
    manifestPath: new URL("../agent.json", import.meta.url).pathname,
  });
  Bun.serve({
    hostname: process.env.HOST,
    port: Number(process.env.PORT ?? 8080),
    fetch: agent.fetch,
    idleTimeout: 255,
  });
  console.log(`focus: serving on port ${process.env.PORT ?? 8080}`);
}
