# Bundle skills

Skills for an agent's own model, not for the coding agent that builds it.
An agent copies the ones it needs into its bundle, and its model reads them
at run time. The skill for building an agent is
[`.agents/skills/build-agent`](../skills/build-agent/SKILL.md).

| Skill | What the model learns |
|---|---|
| [`scenes`](scenes/SKILL.md) | Show HTML cards and scenes with the `@portal-protocol/core/pi` tools (`show_html`, `show_scene`, `update_scene`, `scene_view`, `remove_scene`), and refer to session files with `files:<path>`. For a Pi agent that keeps all of those tools. |
| [`artifacts`](artifacts/SKILL.md) | Save files the person keeps (reports, plans, images, data) as session files, versioned and never overwritten, and remember them across chats. |

## Add one to an agent

1. Copy the skill folder into the agent's `.agents/skills/`, for example
   `.agents/skills/scenes/`. Copy it in the agent's build, as
   `angie/scripts/build.ts` in [5d-tech/agents](https://github.com/5d-tech/agents)
   does, so the copy stays current.
2. Pass that folder in the agent's `skillPaths` (`createAxeAgent` in
   `@5d-tech/agent-core/pi`). Pi lists each skill's name and description to the
   model on every request, and the model reads a skill's body when it needs
   it.
3. Make sure `agent.json` `files` ships it: add `.agents/**`.

Install only the skills the agent uses: each one costs prompt space on every
request. A skill that names a tool the agent removed misleads the model, so
leave `scenes` out of an agent that turns scene tools off (`morphy` in
5d-tech/agents ships its own `cards` skill for that reason).
