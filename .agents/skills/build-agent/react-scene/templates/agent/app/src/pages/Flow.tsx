// The experience. Renders only what the agent sent (useScene().state) and
// sends decisions with send(). Replace this placeholder with the real screens.
import { send } from "../scene/bridge";
import { PICK } from "../scene/contract";
import { useScene } from "../store";

export function Flow() {
  const { state, thinking, canAct } = useScene();
  return (
    <main className="flow" aria-busy={thinking}>
      <p className="say">{state.say.text || "…"}</p>
      <div className="options">
        {state.options.map((o) => (
          <button
            type="button"
            key={o.id}
            disabled={!canAct}
            aria-pressed={state.picked === o.id}
            onClick={() => send(PICK, { optionId: o.id })}
          >
            <strong>{o.label}</strong>
            <small>{o.detail}</small>
          </button>
        ))}
      </div>
      {thinking && <p className="thinking">Thinking…</p>}
    </main>
  );
}
