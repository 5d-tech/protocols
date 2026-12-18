// The scene's state as React sees it: the agent's last full state, plus the
// host status. Built only from agent events (see scene/bridge.ts).
import { useSyncExternalStore } from "react";
import {
  canAct,
  getStatus,
  isWaiting,
  onAgent,
  onStatus,
} from "./scene/bridge";
import { EMPTY_STATE, STATE, type State } from "./scene/contract";
import type { SceneStatus } from "./scene/types";

export interface Snapshot {
  state: State;
  status: SceneStatus;
  /** True while the agent works on the person's last input. */
  thinking: boolean;
  /** True when the person can act. */
  canAct: boolean;
  /** True while the host replays history (never speak or animate entrances). */
  replaying: boolean;
}

let snapshot: Snapshot = {
  state: EMPTY_STATE,
  status: getStatus(),
  thinking: true,
  canAct: false,
  replaying: true,
};
const listeners = new Set<() => void>();

/** Rebuilds the snapshot and tells React. */
function refresh(next: Partial<Snapshot> = {}) {
  const status = getStatus();
  snapshot = {
    ...snapshot,
    ...next,
    status,
    thinking: isWaiting() || status.busy,
    canAct: canAct(),
  };
  for (const l of listeners) l();
}

onAgent((name, data, replay) => {
  if (name !== STATE || !(data instanceof Object) || Array.isArray(data))
    return;
  // Fill missing fields from EMPTY_STATE so model slips never crash the UI.
  // SAFETY: the agent sends a State under this name (contract.ts); fields it
  // leaves out come from EMPTY_STATE.
  refresh({
    state: { ...EMPTY_STATE, ...(data as Partial<State>) },
    replaying: replay,
  });
});
onStatus((status) => refresh({ replaying: status.mode === "replay" }));

/** The current snapshot, re-rendering on every change. */
export function useScene(): Snapshot {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => snapshot,
  );
}
