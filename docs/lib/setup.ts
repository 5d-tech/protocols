// The one source of the first-time setup text for aex: the install command,
// the oldest version the prompt keeps, the three setup steps, the line for
// people who bring their own model, and the starter prompt a person pastes into
// a coding agent. The docs Getting started page and Agency's developer site both
// show this prompt, and Agency's other setup lists take their commands from
// here.
//
// Keep this file plain TypeScript with no imports: Agency's Vite builds load
// it through the `protocols-docs/setup` export in `package.json`. Hand-kept
// copies that cannot import it (`INSTALL.md`, the build-agent skill, the own-model
// line on Getting started) are checked against it by `setup.test.ts`.

/** The npm package that holds the `aex` command. */
export const AEX_PACKAGE = "@5d-tech/aex-cli";

/**
 * The oldest aex version the setup prompt keeps; it updates older ones.
 * 0.1.6 is the first version that can run an agent by its URL and that says
 * when a newer aex is on npm.
 */
export const AEX_MIN_VERSION = "0.1.6";

/** The command that installs aex from npm. */
export const AEX_INSTALL_COMMAND = `npm install --global ${AEX_PACKAGE}`;

/**
 * The first-time setup, in order, as commands to run by hand: install aex,
 * link the build-agent skill for the coding agent, and sign in to Agency.
 */
export const SETUP_STEPS = [
  AEX_INSTALL_COMMAND,
  "aex skills install",
  "aex login",
] as const;

/** The line that follows the setup steps, for people who use their own model. */
export const OWN_MODEL_LINE =
  "Using your own model instead? See Choose a PIC profile";

/** The docs page and heading `OWN_MODEL_LINE` links to, relative to `docs/content/pages/`. */
export const OWN_MODEL_DOCS_PATH = "cli/aex.mdx#choose-a-pic-profile";

/**
 * The starter prompt: text a person pastes into their coding agent (Claude
 * Code, Codex, Cursor) to set up aex and then run or build an agent on Agency.
 *
 * It first asks "run, or build?", then does the setup both paths share: Node
 * 22 or later, the aex command from npm, and sign-in (unless the person wants
 * their own model endpoint). The aex kit is deprecated, but some people were
 * onboarded with it, so the prompt looks for an existing aex first and asks
 * before it switches. The build path adds the build-agent skill and reads the
 * specs and guides from the hosted docs, not from a clone of the protocols
 * repository.
 *
 * `origin` is the origin of the page that offers the prompt (for example
 * `https://dev.app.agency`); the agents list and the docs link are built on it.
 */
export function starterPrompt({ origin }: { origin: string }): string {
  return `Help me run or build an agent with aex. First ask me which one I want, and wait for my answer.

Setup, for both:
1. Check that Node is version 22 or later (\`node --version\`). If it is older, tell me and stop.
2. Check for aex: run \`aex --version\` and \`which -a aex\`, then:
   - An "aex kit" version line, or more than one aex on my PATH: tell me which aex runs and where it comes from (the old aex kit links ~/.local/bin/aex to ~/.aex/aex/aex.mjs). Ask me before you switch to npm. If I say yes: for each path \`which -a aex\` lists, check where it points (\`readlink\`). Remove only the ones that point to a file ending in aex/aex.mjs; that is the old kit. Never remove the aex that npm installed. Then run \`${AEX_INSTALL_COMMAND}\`. If AEX_HOME is set, find the line that sets it in my shell profile, show it to me, and ask before removing it; then unset it for this session.
   - No aex: run \`${AEX_INSTALL_COMMAND}\`.
   - An older version from npm, and the only aex on my PATH: tell me a newer aex is available, then run \`${AEX_INSTALL_COMMAND}\` to update it.
   - Version ${AEX_MIN_VERSION} or later, from npm, and the only aex on my PATH: keep it.
   - If an install fails, show me the error and stop.
   - Then run \`aex --version\` and \`which -a aex\` again: one aex from npm should remain.
3. Run \`aex login\`, unless I want to use my own model endpoint. It opens a browser. Wait for me to finish.

If I want to run an agent:
- Help me pick one at ${origin}/agents. Open it on https://app.agency, or run it here.
- To run it here: this works on an Apple silicon Mac only. First run \`aex doctor\` and tell me about every problem it shows. Fix what it reports where you can. Then run \`aex run @handle/name --web\`. It opens the chat in my browser and keeps running until it is stopped, so start it in the background and leave it running. If the browser does not open, give me the \`web:\` link from its output.

If I want to build an agent:
- Run \`aex skills install\`.
- Run \`bun --version\`. Some agent shapes build with Bun 1.3 or later; if it is missing or older, tell me and ask before you install it.
- Read the specs and guides in the docs at ${origin}/docs.
- When you first run an agent here (\`aex run . --web\`, or \`--tui\` in the terminal), run \`aex doctor\` first and fix what it reports. The terminal chat and desktop scenes need Chromium: if it is missing, run \`aex scenes install\` and retry. \`--web\` does not need it.
- Then use the build-agent skill and ask me what to build.`;
}
