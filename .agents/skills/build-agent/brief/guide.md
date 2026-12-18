# Experience brief

Part of the build-agent skill ([SKILL.md](../SKILL.md)). Limits and sandbox rules: [platform-facts.md](../platform-facts.md).

Experience before architecture. The brief decides what gets built; the
harness, contract and code follow it.

## 1. Draw the idea out

Read what the creator already has (notes, images, an icon, a mockup, a past
version) before asking anything. Then ask only for what is missing, a few
questions at a time, in their words:

- **What** does it do, in one sentence? **For whom**, in what situation?
- **The vibe:** three to five words; references (a film, a place, a game).
  What must it never feel like?
- **The moment it must nail:** the one scene someone would tell a friend about.
- **What they leave with:** a plan, a file, a decision, a feeling.
- **Where it runs:** must it work on a phone? In chat alone?

Offer a concrete guess for each question ("It sounds like a calm, storybook
feel — like a picture book read aloud?") so the creator reacts instead of
starting from blank. Stop asking once the vision can be written; open
questions go in the doc.

## 2. Write the docs

Copy `templates/docs/` to `<agent-dir>/docs/` (do not overwrite an existing
`docs/`; add only what is missing). Replace `{{TITLE}}`, `{{DATE}}` (today,
YYYY-MM-DD) and `{{JOURNEY}}` (the main journey's name). Then fill in, in
order:

1. **`00-vision.md`**: replace every TODO. Short, concrete, in the creator's
   voice. The "moment it must nail" is a scene, not a feature list.
2. **`journeys/J-01.md`**: the main path, turn by turn: what the person does,
   what the agent says, what the scene shows, how it feels. Mark every wait
   and what fills it. Copy it to `J-02-<slug>.md`… for other paths (declined
   scene, comes back later).
3. **`decisions/D-002.md`**: the tier. Ask the five questions in
   [SKILL.md](../SKILL.md) section 1 explicitly; any "yes" to 1–3 means a
   code-driven scene (tier 3). [tiers.md](tiers.md) maps the tiers to
   archetypes.
4. **The shape** section of the vision: archetype, tier, scaffold, and how it
   works without the scene.

Later, new decisions and proposals take the next number (`D-003-<slug>.md`,
`P-001-<slug>.md`, from `proposals/P-000-template.md`); numbers never
restart. Feedback rounds are `feedback/YYYY-MM-DD.md`. Add a dated line to
`log.md` whenever work happens.

## 3. Choose the scaffold

Use the "Scaffold choice" table in [tiers.md](tiers.md): a
technical scaffold (React app, game build) when the experience is mostly a
site, app or game; a visual scaffold (images, video, slides) when it is
mostly a look or a motion; a clickable HTML mockup with 2–3 directions when
it is unclear. Write the choice in the vision's "The shape".

## A brief is done when

- Someone who has never heard the idea can read the vision in two minutes and
  describe the agent back.
- J-01 can be acted out turn by turn, including the waits.
- D-002 names the tier and why, with the five questions answered.
- The open questions are written down, not hidden.

For a team proposal, the same docs work: present the vision, J-01 and any
mockup, and list the decisions you need from the team as P- files.
