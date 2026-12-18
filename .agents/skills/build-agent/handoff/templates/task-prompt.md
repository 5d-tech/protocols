# Task: {{TASK}}

<context>
What the agent is, in two or three sentences, and where this task fits.
The repo and stack: folder, framework, package manager, what exists already
(name the files), what is a stub.
You are building **v{{N}}**: small, solid, easy to extend. A few things done
well, not everything.
</context>

<scope_rules>
- Create and modify files only inside `<folder>/`. Do not touch
  `<files that must not change>`.
- Never touch the reference checkouts (the protocols repository).
- Do not sign in, publish, or enter credentials. If something needs that,
  stop and tell me.
- Do not commit. Leave everything in the working tree.
</scope_rules>

<read_first>
Look at these yourself before planning. Your Read tool renders images.
1. `<image>`: the **visual source of truth** for how it looks.
2. `SOUL.md`: the source of truth for **personality**.
3. `docs/design/brief.md` and `tokens.json`: the design rules, in words and numbers.
4. `docs/mockups/<name>/mockup.html`: the experience to match (open `#autoplay`).
5. `<contract file>`: the scene ↔ agent contract.
</read_first>

<what_to_build>
The behaviour, screen by screen or system by system. Tables for anything
with states, fields or timings. Exact values (hex, px, ms) where they
matter. Say what is placeholder and may stay rough.
</what_to_build>

<constraints>
Platform rules that apply (scene sandbox, size budget, no model turn per
click, works at 390px, reduced motion). Performance targets if any.
</constraints>

<verification>
How to prove it works, as commands and things to look at:
- `<build>` and `<test>` pass.
- `aex pack . && aex check <name>.axe` pass; the bundle holds only what should ship.
- Screenshots at 1280 and 390 of: <states>. Compare side by side with
  `<source image>`; match shapes, palette and proportions.
</verification>

<deliverables>
- The files, where they go.
- A short report: what was built, what was left rough, any tension between
  sources (one line each), and open questions.
</deliverables>

<working_style>
Plan briefly, then build in small steps and check each one. Prefer the
simplest thing that matches the mockup. When unsure about the experience,
choose what the mockup shows and note the question; do not stop.
</working_style>
