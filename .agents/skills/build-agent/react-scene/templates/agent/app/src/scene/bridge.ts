// The one connection between this scene and its agent.
//
// Import this module FIRST (before React, before wasm). It registers the
// host's handlers at load time and keeps every event, so code that subscribes
// later still gets the full replay. Without a host (`vite dev`, a plain
// browser) it uses the dev stub, so the scene can be clicked through alone.
//
// Rules it enforces:
// - Replay draws but never sends.
// - Sends only when live, idle and visible, one input at a time.
// - The scene's own echoes (events with a commandId) are not agent output.
import { createDevStub } from "./devStub";
import type {
  AgentEvent,
  JsonValue,
  SceneStatus,
  SceneWindowApi,
} from "./types";

export const isDevHost = !window.scene;
export const scene: SceneWindowApi = window.scene ?? createDevStub();

type AgentListener = (
  name: string,
  data: JsonValue,
  replay: boolean,
  event: AgentEvent,
) => void;
type StatusListener = (status: SceneStatus) => void;

let initialState: JsonValue = null;
let status: SceneStatus = { mode: "replay", busy: true, visible: true };
const seen: { event: AgentEvent; replay: boolean }[] = [];
const agentListeners = new Set<AgentListener>();
const statusListeners = new Set<StatusListener>();

// One input at a time: queued → in flight → accepted, waiting for its echo.
let outbox: { name: string; data: JsonValue } | null = null;
let inflight = false;
let echoSequence: number | null = null;
let lastSequence = 0;

scene.onInit((state) => {
  initialState = state;
});

scene.onEvent((event, replay) => {
  lastSequence = Math.max(lastSequence, event.sequence ?? 0);
  if (echoSequence !== null && lastSequence >= echoSequence)
    echoSequence = null;
  seen.push({ event, replay });
  deliver(event, replay);
  if (!replay) pump();
});

scene.onStatus((next) => {
  status = next;
  notify();
  pump();
});

function deliver(event: AgentEvent, replay: boolean, only?: AgentListener) {
  const p = event.payload;
  if (p.type !== "custom" || event.commandId || p.name === undefined) return;
  const targets = only ? [only] : agentListeners;
  for (const fn of targets) fn(p.name, p.data ?? null, replay, event);
}

/** Tells every status listener the current status. */
function notify() {
  for (const fn of statusListeners) fn(status);
}

/** The `initial_state` the agent installed the scene with (null if none). */
export function getInitialState(): JsonValue {
  return initialState;
}

/** Agent output (`update_scene` name + data). Replays everything seen so far
 * to the new listener first, flagged `replay: true`. Returns an unsubscribe. */
export function onAgent(fn: AgentListener): () => void {
  for (const { event } of seen) deliver(event, true, fn);
  agentListeners.add(fn);
  return () => agentListeners.delete(fn);
}

/** Host status changes. Called at once with the current status. */
export function onStatus(fn: StatusListener): () => void {
  statusListeners.add(fn);
  fn(status);
  return () => statusListeners.delete(fn);
}

/** The host status now. */
export function getStatus(): SceneStatus {
  return status;
}

/** True while an input is queued, in flight, or waiting for its echo. Show
 * "thinking" and disable inputs while this or `status.busy` is true. */
export function isWaiting(): boolean {
  return Boolean(outbox || inflight || echoSequence !== null);
}

/** True when the person can act now. */
export function canAct(): boolean {
  return (
    status.mode === "live" && !status.busy && status.visible && !isWaiting()
  );
}

/** Queues one input for the agent. Returns false (and sends nothing) when the
 * scene is not live or an input is already waiting. Send decisions, not
 * keystrokes: every input costs the agent a model turn. */
export function send(name: string, data: JsonValue): boolean {
  if (status.mode !== "live" || isWaiting()) return false;
  outbox = { name, data };
  pump();
  notify();
  return true;
}

/** Sends the queued input when the host can take it. */
function pump() {
  if (!outbox || inflight || echoSequence !== null) return;
  if (status.mode !== "live" || status.busy || !status.visible) return;
  const { name, data } = outbox;
  inflight = true;
  scene.send(name, data).then(
    (result) => {
      inflight = false;
      outbox = null;
      echoSequence = result.sequence > lastSequence ? result.sequence : null;
      notify();
    },
    (error) => {
      inflight = false;
      const code = error instanceof Error ? error.message : String(error);
      // Busy or hidden for a moment: keep the input and try again.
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
