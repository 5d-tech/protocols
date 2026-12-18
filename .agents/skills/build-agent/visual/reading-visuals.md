# Reading visuals into a brief

Go through each image in this order. Write what you see, then what it means
for the build.

## 1. First impression (5 seconds)

Before details: what is this place, who would be here, what mood? Write
three to five adjectives. This becomes "Personality in one paragraph".

## 2. Layout

- The regions and their proportions (a third for the character, two thirds
  for content).
- Where the eye goes first, second, third.
- What is fixed and what scrolls or changes.
- What would have to move or shrink at 390px wide.

## 3. Colour

Get exact hex values (design tool or eyedropper). Then:
- Which colour is the background, which the text, which the one accent?
- Is there a light source (warm left light, cool top light)? Gradients?
- Is anything pure white or pure black? (Usually not, in illustrated work.)
- Contrast: will text be readable on these colours? Note fixes.

## 4. Type

- Serif, sans, rounded, hand-drawn, pixel? Approximate with system fonts or
  name a bundled font (`@fontsource/*` packages work in scenes; web font
  links do not).
- Sizes relative to each other (a scale), weights, case, letter spacing.

## 5. Shape and texture

Corner radius, outlines vs fills, shadows vs flat, texture (paper grain,
noise, pixels), illustration style, icon style.

## 6. Components

For each repeated element (button, card, chip, panel, message bubble): what
it shows and every state it needs: idle, hover, pressed, disabled,
**thinking**, done, error. Images rarely show all states; propose the
missing ones in the same style.

## 7. Character

- Proportions (head-to-body), silhouette, palette by part (hair, skin,
  clothes) with exact hex values.
- Poses and expressions shown; ones still needed (idle, listening, thinking,
  talking, happy, surprised).
- What the character does while the agent works.
- If the image is cropped (legs cut off), say what must be invented to match.

## 8. Motion in stills

Even a still implies motion: what would breathe, sway, glow? Note it for
the Motion section.

## Video and slides

- Describe beats, not frames. Merge frames that are one moment.
- Note speed and easing in words: "snaps in", "drifts", "springs, one
  overshoot", "slow 2 s fade".
- Note sound when there is any: music mood, effects, voice.
- Mark each beat **scene** (plays alone, in code) or **agent** (waits on a
  model turn). Scripted openings that must play instantly need code, not a
  model call (a code-driven scene, tier 3).
- Slides: speaker notes often hold the real intent. Quote them.

## Tensions

When two sources disagree (an icon looks young, the persona text says
fifty), do not pick silently. Write one line: "Look follows icon.png;
personality follows SOUL.md; the mismatch is intentional / to discuss."
