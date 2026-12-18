// A stand-in for the host AND the agent, used only when there is no
// `window.scene` (vite dev, a plain browser). It keeps a small event log,
// replays it on load, reports busy while it "thinks", and answers inputs with
// the replies in ./mock.ts, so the whole flow can be clicked through.
// It starts with zero safe-area insets; __dev.insets({ bottom: 85 }) draws a
// stand-in host bar over the bottom edge and reports it, as a host would.
// It does not enforce the sandbox: test that with the dev host or `aex run`.
import { mock } from "./mock";
import type {
  AgentEvent,
  JsonValue,
  SceneHostContext,
  SceneSafeAreaInsets,
  SceneStatus,
  SceneWindowApi,
} from "./types";

declare global {
  interface Window {
    /** Console helpers for trying states, set only by the dev stub. */
    __dev?: object;
  }
}

/** Builds the stand-in host. */
export function createDevStub(): SceneWindowApi {
  const eventFns: ((event: AgentEvent, replay: boolean) => void)[] = [];
  const statusFns: ((s: SceneStatus) => void)[] = [];
  let status: SceneStatus = { mode: "replay", busy: true, visible: true };
  let sequence = 0;
  const log: AgentEvent[] = [];

  const setStatus = (next: Partial<SceneStatus>) => {
    status = { ...status, ...next };
    for (const fn of statusFns) fn(status);
  };

  // The safe area: a stand-in host bar, the four CSS custom properties, and
  // `hostContextChanged` handlers, all zero until __dev.insets() is called.
  const hostFns: ((hostContext: SceneHostContext) => void)[] = [];
  let hostContext: SceneHostContext = {
    ui: { safeAreaInsets: { top: 0, right: 0, bottom: 0, left: 0 } },
  };
  const bar = document.createElement("div");
  bar.style.cssText =
    "position:fixed;left:0;right:0;bottom:0;height:0;z-index:2147483647;" +
    "background:rgb(0 0 0 / 0.35)";
  document.documentElement.append(bar);
  const applyInsets = (insets: SceneSafeAreaInsets) => {
    for (const side of ["top", "right", "bottom", "left"] as const)
      document.documentElement.style.setProperty(
        `--scene-safe-area-inset-${side}`,
        `${insets[side]}px`,
      );
    bar.style.height = `${insets.bottom}px`;
  };
  const setInsets = (next: Partial<SceneSafeAreaInsets>) => {
    hostContext = {
      ui: { safeAreaInsets: { top: 0, right: 0, bottom: 0, left: 0, ...next } },
    };
    applyInsets(hostContext.ui.safeAreaInsets);
    for (const fn of hostFns) fn(hostContext);
  };
  applyInsets(hostContext.ui.safeAreaInsets);
  const record = (
    payload: AgentEvent["payload"],
    commandId?: string,
  ): AgentEvent => {
    const event: AgentEvent = { sequence: ++sequence, payload };
    if (commandId) event.commandId = commandId;
    log.push(event);
    for (const fn of eventFns) fn(event, false);
    return event;
  };
  const emit = (name: string, data: JsonValue) =>
    record({ type: "custom", sceneId: "dev", name, data });

  // The opening, as the agent's first turn would send it.
  for (const out of mock.opening())
    log.push({
      sequence: ++sequence,
      payload: { type: "custom", sceneId: "dev", ...out },
    });
  setTimeout(() => setStatus({ mode: "live", busy: false }), 0);

  // Console helpers for trying states: __dev.emit("ns.state", {...}), __dev.readOnly()
  window.__dev = {
    emit,
    readOnly: () => setStatus({ mode: "readOnly" }),
    hide: () => setStatus({ visible: false }),
    show: () => setStatus({ visible: true }),
    insets: setInsets,
    log,
  };

  return {
    onInit: (fn) => fn(mock.initialState ?? null),
    onEvent: (fn) => {
      eventFns.push(fn);
      for (const event of log) fn(event, true);
    },
    onStatus: (fn) => {
      statusFns.push(fn);
      fn(status);
    },
    get hostContext() {
      return hostContext;
    },
    onHostContextChanged: (fn) => {
      hostFns.push(fn);
    },
    send: async (name, data) => {
      if (status.mode !== "live" || status.busy)
        throw new Error("not-ready-or-busy");
      if (!status.visible) throw new Error("not-visible");
      const echo = record(
        { type: "echoCommand", command: { name, data } },
        `cmd-${sequence + 1}`,
      );
      setStatus({ busy: true });
      setTimeout(async () => {
        for (const out of await mock.respond(name, data))
          emit(out.name, out.data);
        setStatus({ busy: false });
      }, mock.thinkMs);
      return { sequence: echo.sequence ?? 0 };
    },
    saveFile: async (name, bytes) => {
      const a = document.createElement("a");
      // SAFETY: scene bytes come from ordinary ArrayBuffers, never a
      // SharedArrayBuffer, which is the only case BlobPart excludes.
      a.href = URL.createObjectURL(new Blob([bytes as BlobPart]));
      a.download = name;
      a.click();
      return { name };
    },
    openLink: async (url) => {
      window.open(url, "_blank", "noopener,noreferrer");
    },
    minimize: async () => console.info("scene.minimize() (dev stub)"),
  };
}
