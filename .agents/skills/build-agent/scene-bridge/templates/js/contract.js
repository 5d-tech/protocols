// The event contract between the agent and this scene.
// Mirrored in SYSTEM.md (the scene section): change both together.
//
// Agent → scene (update_scene name):
//   "demo.state"  data: { step, say: { id, text }, options: [{ id, label, detail }], picked }
// Scene → agent (scene.send name):
//   "demo.pick"   { optionId }  the person picked an option
//
// Rename "demo" to the agent's own short namespace everywhere.

export const STATE = "demo.state";
export const PICK = "demo.pick";

export const EMPTY_STATE = {
  step: "start", // "start" | "pick" | "done"
  say: { id: "say-0", text: "" }, // a new id for every new line
  options: [], // 2-4 of { id, label (≤40 chars), detail (≤60 chars) }
  picked: null, // option id or null
};

/** Keep every update under this (the platform limit is 64 KiB). */
export const MAX_STATE_BYTES = 60_000;
