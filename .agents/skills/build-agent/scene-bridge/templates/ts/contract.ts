// The event contract between the agent and this scene.
// Mirrored in SYSTEM.md (the scene section): change both together.
//
// Agent → scene (update_scene name):
//   "demo.state"  data: State   the whole snapshot; the scene renders only this
// Scene → agent (scene.send name):
//   "demo.pick"   { optionId }  the person picked an option
//
// Rename "demo" to the agent's own short namespace everywhere.

export const STATE = "demo.state";
export const PICK = "demo.pick";

// Types, not interfaces, so a State is assignable to JsonValue.
export type Option = {
  id: string;
  label: string; // at most 40 characters
  detail: string; // at most 60 characters
};

export type State = {
  step: "start" | "pick" | "done";
  /** What the agent says now. A new id for every new line. */
  say: { id: string; text: string };
  options: Option[]; // 2-4 items
  picked: string | null;
};

export const EMPTY_STATE: State = {
  step: "start",
  say: { id: "say-0", text: "" },
  options: [],
  picked: null,
};

/** Keep every update under this (the platform limit is 64 KiB). */
export const MAX_STATE_BYTES = 60_000;
