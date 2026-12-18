// The scene API types, copied from @portal-protocol/core's
// src/v1/scene-bridge.ts (SceneWindowApi), in 5d-tech/packages.
// Copied, not imported: the host injects `window.scene` at run time, so
// nothing from the SDK is bundled into the scene.

export type JsonValue =
  | null
  | boolean
  | number
  | string
  | JsonValue[]
  | { [key: string]: JsonValue };

export type SceneMode = "replay" | "readOnly" | "live";

export interface SceneStatus {
  mode: SceneMode;
  busy: boolean;
  visible: boolean;
}

/** How far the host's overlay covers each edge of the scene, in CSS pixels. */
export interface SceneSafeAreaInsets {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

/** Facts about the host's user interface around the scene. */
export interface SceneHostUi {
  safeAreaInsets: SceneSafeAreaInsets;
}

/** What the host tells the scene about its surroundings. */
export interface SceneHostContext {
  ui: SceneHostUi;
}

/** The part of a Portal event a scene reads. */
export interface AgentEvent {
  sessionId?: string;
  sequence?: number;
  /** Set on the echo of the scene's own `send`. */
  commandId?: string;
  payload: {
    type: string;
    sceneId?: string;
    name?: string;
    data?: JsonValue;
    /** Set on an `echoCommand` event: the input the scene sent. */
    command?: { name: string; data: JsonValue };
  };
}

export interface SceneWindowApi {
  onInit(fn: (initialState: JsonValue) => void): void;
  onEvent(fn: (event: AgentEvent, replay: boolean) => void): void;
  onStatus(fn: (status: SceneStatus) => void): void;
  /** All zeros before `init`. An older host leaves it undefined. */
  readonly hostContext: SceneHostContext;
  /** Called after each change, not for `init`. */
  onHostContextChanged(fn: (hostContext: SceneHostContext) => void): void;
  send(name: string, data: JsonValue): Promise<{ sequence: number }>;
  saveFile(
    name: string,
    bytes: ArrayBuffer | ArrayBufferView,
  ): Promise<{ name: string }>;
  minimize(): Promise<void>;
  openLink(url: string): Promise<void>;
}

declare global {
  interface Window {
    scene?: SceneWindowApi;
  }
}
