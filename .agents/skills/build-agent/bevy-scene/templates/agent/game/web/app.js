// The scene page: talks to the agent through the bridge, renders the HUD in
// HTML, and tells the game (Bevy, game.js) what to show. The game answers
// through window.gameEvent. The agent is never in the frame loop.
//
// scene-bridge.js is imported first, so the host's handlers are registered
// before the (slow) wasm load starts. Nothing here waits for the game to
// render state: the HUD works while the world is still loading.

import { PICK, STATE } from "./contract.js";
import init, { gameCommand } from "./game.js";
import { canAct, isWaiting, onAgent, onStatus, send } from "./scene-bridge.js";

const $ = (id) => document.getElementById(id);
let state = null;
let gameReady = false;
let told = {}; // what the game was last told, so commands are sent only on change

onAgent((name, data) => {
  if (name === STATE && data instanceof Object && !Array.isArray(data)) {
    state = data;
    render();
  }
});
onStatus(() => render());

window.gameEvent = (json) => {
  const event = JSON.parse(json);
  if (event.type === "ready") {
    gameReady = true;
    told = {};
    $("loading").hidden = true;
    render();
  }
};

function render() {
  const thinking = isWaiting() || !state;
  $("say").textContent = state?.say?.text ?? "";
  $("thinking").hidden = !thinking;
  const options = Array.isArray(state?.options) ? state.options : [];
  $("options").replaceChildren(
    ...options.map((o) => {
      const b = document.createElement("button");
      b.innerHTML = `<span></span><small></small>`;
      b.firstChild.textContent = o.label ?? "";
      b.lastChild.textContent = o.detail ?? "";
      b.disabled = !canAct();
      b.setAttribute("aria-pressed", String(state.picked === o.id));
      b.onclick = () => send(PICK, { optionId: o.id });
      return b;
    }),
  );
  const picked = options.findIndex((o) => o.id === state?.picked);
  tell("options", `options:${options.length}`);
  tell("pick", picked >= 0 ? `pick:${picked}` : "pick:none");
  tell("mode", thinking ? "mode:thinking" : "mode:clear");
}

/** Sends a game command when its value changed (commands are idempotent). */
function tell(key, command) {
  if (!gameReady || told[key] === command) return;
  told[key] = command;
  if (key === "options") delete told.pick; // a new layout needs the highlight again
  gameCommand(command);
}

// The wasm ships gzipped, so the scene loads faster, under a .wasm name,
// because .gz is not a scene file type.
async function wasm() {
  const response = await fetch("./game_bg.gz.wasm");
  const body = response.body.pipeThrough(new DecompressionStream("gzip"));
  return new Response(body, {
    headers: { "Content-Type": "application/wasm" },
  });
}

// Bevy's winit loop throws a control-flow "exception" on the web by design.
init({ module_or_path: wasm() }).catch((error) => {
  if (!String(error).includes("Using exceptions for control flow")) {
    $("loading").textContent = "The 3D view could not start on this device.";
    console.error(error);
  }
});
render();
