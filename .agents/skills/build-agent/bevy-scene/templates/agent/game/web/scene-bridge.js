// The one connection between this scene and its agent (plain JS, no build).
// Same behaviour as the TypeScript bridge (templates/ts/bridge.ts):
//
// - Load it as the FIRST module script. It registers the host's handlers at
//   load time and keeps every event, so later subscribers get the replay.
// - Without a host (a plain browser) it runs a dev stub that answers with
//   ./mock.js, so the scene can be clicked through alone.
// - Replay draws but never sends. One input at a time, only when live, idle
//   and visible. The scene's own echoes are not agent output.
import { mock } from "./mock.js";

export const isDevHost = !window.scene;
export const scene = window.scene ?? createDevStub();

let initialState = null;
let status = { mode: "replay", busy: true, visible: true };
const seen = [];
const agentListeners = new Set();
const statusListeners = new Set();
let outbox = null;
let inflight = false;
let echoSequence = null;
let lastSequence = 0;

scene.onInit((state) => {
  initialState = state;
});
scene.onEvent((event, replay) => {
  lastSequence = Math.max(lastSequence, event.sequence ?? 0);
  if (echoSequence !== null && lastSequence >= echoSequence)
    echoSequence = null;
  seen.push(event);
  deliver(event, replay);
  if (!replay) pump();
});
scene.onStatus((next) => {
  status = next;
  notify();
  pump();
});

function deliver(event, replay, only) {
  const p = event.payload;
  if (p?.type !== "custom" || event.commandId || !p.name) return;
  for (const fn of only ? [only] : agentListeners)
    fn(p.name, p.data ?? null, replay, event);
}
const notify = () => {
  for (const fn of statusListeners) fn(status);
};

/** The `initial_state` the scene was installed with (null if none). */
export const getInitialState = () => initialState;

/** fn(name, data, replay, event) for agent output. Replays what was seen first. */
export function onAgent(fn) {
  for (const event of seen) deliver(event, true, fn);
  agentListeners.add(fn);
  return () => agentListeners.delete(fn);
}

/** fn(status) now and on every change (also when an input starts or ends waiting). */
export function onStatus(fn) {
  statusListeners.add(fn);
  fn(status);
  return () => statusListeners.delete(fn);
}

export const getStatus = () => status;
/** An input is queued, in flight, or waiting for its echo: show "thinking". */
export const isWaiting = () =>
  Boolean(outbox || inflight || echoSequence !== null);
/** The person can act now. */
export const canAct = () =>
  status.mode === "live" && !status.busy && status.visible && !isWaiting();

/** Queues one input. False if not live or one is already waiting. Every
 * input costs the agent a model turn: send decisions, not keystrokes. */
export function send(name, data) {
  if (status.mode !== "live" || isWaiting()) return false;
  outbox = { name, data };
  pump();
  notify();
  return true;
}

function pump() {
  if (!outbox || inflight || echoSequence !== null) return;
  if (status.mode !== "live" || status.busy || !status.visible) return;
  const { name, data } = outbox;
  inflight = true;
  scene.send(name, data).then(
    (result) => {
      inflight = false;
      outbox = null;
      echoSequence =
        Number.isFinite(result?.sequence) && result.sequence > lastSequence
          ? result.sequence
          : null;
      notify();
    },
    (error) => {
      inflight = false;
      const code = String(error?.message ?? error);
      if (/busy|not-ready|turn-in-progress|not-visible/.test(code))
        setTimeout(pump, 1000);
      else {
        outbox = null;
        console.warn(`scene.send(${name}) refused: ${code}`);
      }
      notify();
    },
  );
}

// ---- Dev stub: host + agent stand-in, only without window.scene ----
function createDevStub() {
  const THINK_MS = 1100;
  const eventFns = [];
  const statusFns = [];
  const log = [];
  let st = { mode: "replay", busy: true, visible: true };
  let seq = 0;
  const setSt = (next) => {
    st = { ...st, ...next };
    for (const fn of statusFns) fn(st);
  };
  // Safe area: zero insets, the four CSS custom properties, and a stand-in
  // host bar that __dev.insets({ bottom: 85 }) draws and reports.
  const hostFns = [];
  let hostContext = {
    ui: { safeAreaInsets: { top: 0, right: 0, bottom: 0, left: 0 } },
  };
  const bar = document.createElement("div");
  bar.style.cssText =
    "position:fixed;left:0;right:0;bottom:0;height:0;z-index:2147483647;" +
    "background:rgb(0 0 0 / 0.35)";
  document.documentElement.append(bar);
  const applyInsets = (insets) => {
    for (const side of ["top", "right", "bottom", "left"])
      document.documentElement.style.setProperty(
        `--scene-safe-area-inset-${side}`,
        `${insets[side]}px`,
      );
    bar.style.height = `${insets.bottom}px`;
  };
  const setInsets = (next) => {
    hostContext = {
      ui: { safeAreaInsets: { top: 0, right: 0, bottom: 0, left: 0, ...next } },
    };
    applyInsets(hostContext.ui.safeAreaInsets);
    for (const fn of hostFns) fn(hostContext);
  };
  applyInsets(hostContext.ui.safeAreaInsets);
  const record = (payload, commandId) => {
    const event = { sequence: ++seq, payload };
    if (commandId) event.commandId = commandId;
    log.push(event);
    for (const fn of eventFns) fn(event, false);
    return event;
  };
  const emit = (name, data) =>
    record({ type: "custom", sceneId: "dev", name, data });
  for (const out of mock.opening())
    log.push({
      sequence: ++seq,
      payload: { type: "custom", sceneId: "dev", ...out },
    });
  setTimeout(() => setSt({ mode: "live", busy: false }), 0);
  window.__dev = {
    emit,
    log,
    readOnly: () => setSt({ mode: "readOnly" }),
    hide: () => setSt({ visible: false }),
    show: () => setSt({ visible: true }),
    insets: setInsets,
  };
  return {
    onInit: (fn) => fn(mock.initialState ?? null),
    onEvent: (fn) => {
      eventFns.push(fn);
      for (const event of log) fn(event, true);
    },
    onStatus: (fn) => {
      statusFns.push(fn);
      fn(st);
    },
    get hostContext() {
      return hostContext;
    },
    onHostContextChanged: (fn) => {
      hostFns.push(fn);
    },
    send: async (name, data) => {
      if (st.mode !== "live" || st.busy) throw new Error("not-ready-or-busy");
      if (!st.visible) throw new Error("not-visible");
      const echo = record(
        { type: "echoCommand", command: { name, data } },
        `cmd-${seq + 1}`,
      );
      setSt({ busy: true });
      setTimeout(async () => {
        for (const out of await mock.respond(name, data))
          emit(out.name, out.data);
        setSt({ busy: false });
      }, mock.thinkMs ?? THINK_MS);
      return { sequence: echo.sequence };
    },
    saveFile: async (name, bytes) => {
      const a = document.createElement("a");
      a.href = URL.createObjectURL(new Blob([bytes]));
      a.download = name;
      a.click();
      return { name };
    },
    openLink: async (url) =>
      void window.open(url, "_blank", "noopener,noreferrer"),
    minimize: async () => console.info("scene.minimize() (dev stub)"),
  };
}
