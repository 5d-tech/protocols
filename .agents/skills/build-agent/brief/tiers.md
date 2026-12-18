# Archetype and tier

Decide the tier **before** building. Three agents (a blackboard, a kitchen,
an onboarding) each moved from a model-driven scene to a code-driven one
mid-project, for the same reasons. Asking these questions first avoids that
migration.

## Archetypes (what the person feels)

| The person says | Archetype | Who owns the UI | Usual tier |
|---|---|---|---|
| "Just talk to it" | Persona chat | no one | 1 |
| "It shows me things" (tables, charts, cards) | Show-and-tell | the agent, with HTML cards | 1 |
| "I pick, fill in, arrange" | Guided flow / workspace | a scene the agent drives | 2 |
| "I play it" | Game | a scene, with logic in code | 3 |
| "It performs for me" (a cinematic, a live drawing) | Show | a scene, timed by code | 3 |
| "It makes things with me" (a builder, a studio) | Studio | a scene + files | 2 or 3 |

## Tiers

| Tier | Shape | You write |
|---|---|---|
| 1 | Pi agent (`createAxeAgent`) | a small `src/server.ts`, SOUL, SYSTEM, skills, maybe `bin/` scripts |
| 2 | Pi agent + scene | the above + a scene the model drives with `show_scene` / `update_scene` |
| 3 | Code-driven scene (a Pi module with `ownInput`, `sceneApp()`, `@5d-tech/scene-loop`, or your own Portal server) | code that owns the scene's input, and when the model is called |

## The questions

The five questions that pick the tier are in [SKILL.md](../SKILL.md)
section 1. Answer each in D-002. **Any "yes" to 1–3 means tier 3.**

## Costs

- Every tier has a build step. Tier 3 adds code for each input, tests with
  a fake broker, and more maintenance. It is worth it only when the
  questions say so.
- Tier 2 is fastest to iterate: change SYSTEM.md, rebuild, rerun.
- Any tier must work in chat alone: the scene can be declined, and some
  clients show no scenes.

## Scaffold choice

| The experience is mostly… | Start with |
|---|---|
| a website or app | a technical scaffold: a React/Vite app of rough components |
| a game or 3D world | a technical scaffold: a game engine build (e.g. Bevy → wasm) |
| a look and a personality | a visual scaffold: images (Illustrator, Figma, concept art), then a clickable mockup |
| motion, timing, a sequence | a visual scaffold: video or slides, then a clickable mockup |
| unclear | a clickable HTML mockup with 2–3 directions, then decide |
