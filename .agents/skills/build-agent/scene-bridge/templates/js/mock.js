// Canned agent behaviour for the dev stub and the dev host. Replace these
// with replies that feel like the real agent: real text lengths, real waits.
// Keep them in step with the contract file: until `aex run`, this IS the agent.
import { EMPTY_STATE, PICK, STATE } from "./contract.js";

let state = structuredClone(EMPTY_STATE);
let line = 0;
const say = (text) => ({ id: `say-${++line}`, text });
const full = () => ({ name: STATE, data: state });

export const mock = {
  /** `initial_state` passed to show_scene, if the agent uses one. */
  initialState: null,
  /** How long the fake agent "thinks" per input, in ms. Real turns take 3-60 s. */
  thinkMs: 1100,
  /** What the opening turn sends (OPENING.md, the agent's openingPrompt). */
  opening() {
    state = {
      ...EMPTY_STATE,
      step: "pick",
      say: say("Hi! Here are two ideas. Pick the one that feels right."),
      options: [
        { id: "a", label: "Short and sweet", detail: "Ten minutes" },
        { id: "b", label: "The long way", detail: "An hour" },
      ],
    };
    return [full()];
  },
  /** The agent's reply to one scene input: usually one full-state update. */
  async respond(name, data) {
    if (name === PICK) {
      const option = state.options.find((o) => o.id === data.optionId);
      state = {
        ...state,
        step: "done",
        picked: data.optionId,
        say: say(`${option?.label ?? "That one"} it is. Good choice.`),
      };
    }
    return [full()];
  },
};
