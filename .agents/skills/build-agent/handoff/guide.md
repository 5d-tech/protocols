# Scaffold hand-off

Part of the build-agent skill ([SKILL.md](../SKILL.md)). Limits and sandbox rules: [platform-facts.md](../platform-facts.md).

When the scaffold is dense, coding agents build it with little trouble. This
guide makes the scaffold dense **and readable**: every source of truth named,
every placeholder marked, every rule written down.

## 1. Inventory the scaffold

Copy `templates/inventory.md` to `docs/handoff/inventory.md`. List the
project's files under each heading (skip `node_modules`, `target`, `.git`).
Search the text files for `TODO`, `placeholder`, `lorem` and `FIXME`, and
mark those files. Then **go through it with the creator** and set each
Status: real, rough, placeholder, frozen, generated. Fill in "Sources of
truth" (which image decides the look, which file decides personality, which
mockup decides the experience) and "Commands" (from `package.json` scripts
and build files).

## 2. Write the project CLAUDE.md

Copy `templates/CLAUDE.md` to the agent folder and fill the `{{…}}` parts:
summary, architecture (tier, harness, where the scene lives, how it is
built), contract location, and the real commands. Keep the hard rules as
they are: reference repos read-only, no publishing or credentials, no commits
unless asked. Never name it `AGENTS.md` inside the agent folder:
`promptFiles` would load it in place of SYSTEM.md.

## 3. Write task prompts

One prompt per piece of work that a coding agent can finish in one session
(the scene skeleton, a character, a screen, the agent prompts). Copy
`templates/task-prompt.md` to `docs/handoff/prompts/<NN>-<task>.md` and fill
each section. What makes them work, from [prompt-patterns.md](prompt-patterns.md):

- **`<read_first>` names files and says what each is the truth for.** The
  coding agent opens images itself; say "look at it", not "here is a summary".
- **Exact values where they matter:** hex colours, px, ms, field caps. Words
  where judgement is wanted.
- **Scope rules first:** which folder, which files are frozen, no publishing.
- **Verification it can run:** commands, screenshots to take, what to
  compare them with.
- **Say what may stay rough.** Otherwise effort goes to the wrong places.

## 4. Start the build plan

Copy `templates/build-plan.md` to `docs/handoff/build-plan.md`. Adjust the
phases to the project. The coding agent ticks boxes and adds log lines as it
goes, so the creator can see progress and step in at "Where the creator is
needed".

## 5. Hand it over

Give the coding agent: "Read CLAUDE.md, docs/handoff/inventory.md and
docs/handoff/build-plan.md, then do docs/handoff/prompts/01-….md." For a
second opinion, give the same prompt to a second agent (Claude and Codex)
and compare the results against the mockup.

## While it builds

The creator stays on design: answer questions at "Where the creator is
needed", review screenshots against the mockup, and record decisions in the
project's decision log. When the build drifts, fix the prompt or the brief,
not only the code, so the next session does not drift again.
