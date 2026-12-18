# {{TITLE}}: design brief

_Sources: list every file this brief was made from, with what each one is
the source of truth for._

| Source | Truth for |
|---|---|
| `design/<file>.png` | how the main screen looks |
| `SOUL.md` | personality and voice |

**When sources disagree:** the image decides appearance, SOUL.md decides
personality. Note each tension here in one line instead of resolving it
silently.

## Personality in one paragraph

How it should feel to be in this scene, in plain words. Then three to five
adjectives, each with what it means *here* ("warm: soft light from the left,
round corners, nothing pure white").

## Never

Things that would break the feel (e.g. "no corporate blue", "no flat grey
UI chrome", "never silent while waiting").

## Palette

Exact values (from the design tool or an eyedropper), named by role. Every colour in the scene comes from
here (see tokens.json).

| Token | Hex | Where |
|---|---|---|
| bg | #000000 | page background |
| surface | | cards, panels |
| ink | | body text |
| muted | | secondary text |
| accent | | the main action, highlights |

Check contrast: ink on bg and accent-ink on accent at least 4.5:1.

## Type

Families (system fonts or bundled files; no web font links), sizes as a
scale, weights, letter case, line height.

## Shape and space

Corner radius, borders vs shadows, spacing unit, density (airy or packed),
illustration style (flat, painted, pixel, 3D), icon style.

## Layout

Regions of the main screen and what lives where, at desktop and at 390px
wide. A rough ASCII sketch is fine:

```
┌─────────────── header / presence ───────────────┐
│                                                  │
│            main stage (the thing itself)         │
│                                                  │
├──────── what the agent says (1–2 lines) ────────┤
│  [ main action ]            secondary            │
└──────────────────────────────────────────────────┘
```

## Components

Each repeated element: name, what it shows, its states (idle, hover,
pressed, disabled, thinking, done), and which image shows it.

## Character (if any)

Look (shapes, proportions, palette by part), poses and expressions needed,
how it moves, when it reacts. What it does while the agent thinks.

## Motion

Speeds, easing, what enters how, what loops while waiting. Link beats.md if
a motion scaffold exists. Respect reduced motion.

## The wait

What the person sees and hears during a 3–60 s model turn. This is part of
the design, not an afterthought.
