# Prompt patterns for coding agents

Patterns from task prompts that produced good first passes on agents,
and the failures that taught them.

## Structure

XML-tagged sections, in this order: `context`, `scope_rules`, `read_first`,
then the substance (`what_to_build`, or specific sections such as
`character_design`, `rig`, `animations`, `runtime_contract`,
`scene_integration`), then `constraints`, `verification`, `deliverables`,
`working_style`. Tags make each part easy to find and refer back to ("as in
`<scope_rules>`").

## Sources of truth

- Name one source per question. "`icon.png` is the visual source of truth.
  `SOUL.md` is the source of truth for personality."
- Say how to use it: "Compare your result side by side with `icon.png` and
  match shapes, palette and proportions." "Redraw as original vector parts;
  do not auto-trace or embed the PNG."
- Pre-empt the conflict you can see: "The persona reads older than the icon.
  Do not redesign her. The icon governs appearance. Mention the tension in one
  line in your report."

## Exact where it matters

- Colours as hex with roles ("hair base `#ffb500`, highlight `#f9c44f`").
- Sizes and timings as numbers. Field caps as numbers ("at most 40
  characters").
- Tables for anything with states: animations (name, trigger, loop?,
  duration), contract fields (name, type, cap, meaning), screens (state,
  what shows, what is enabled).

## Scope

- Folder boundaries and frozen files, up front.
- "Do not commit. Leave everything in the working tree."
- "Do not sign in, publish or enter credentials. If something needs that,
  stop and tell me."
- "Never touch the reference repos." Agents have otherwise "fixed" platform
  code to make their own code work.

## v1, not everything

"You are building v1: small, solid, easy to extend. A few things done well."
Then list what may stay rough. Without this, effort spreads thin.

## Verification that is checkable

- Commands: build, typecheck, tests, `aex pack` + `aex check`.
- Screenshots: which states, which widths, compared with which source.
- A report: what was built, what is rough, tensions, open questions.

## Failures to prevent

| Failure | Prevention in the prompt |
|---|---|
| Model copies prompt examples line for line, capping quality | Give one example, label it "shape only", and describe the range wanted |
| Model drifts into another language | State the language rule explicitly, in the agent's SYSTEM.md too |
| Model guesses dates or facts | "Never assume the date; read it from <source>." Add a canary rule to test whether the prompt was followed |
| Contract drift between scene and SYSTEM.md | One contract file; generated outputs; "never edit generated files" |
| HTML cards used where a scene was meant | "Scenes, not HTML cards", and which tool installs the scene |
| Rebuilding what exists | `read_first` lists existing files; "extend X, do not replace it" |
| Following the prompt but not enforcing it | Put hard rules in code (validation, clamps) and say so: "the model proposes, the code decides" |

## Second opinions

Give the same prompt to two coding agents (Claude, Codex) when the work is
mostly taste (a character, a screen). Compare both against the mockup and
keep the better parts. The prompt, not the agent, is the reusable asset.
