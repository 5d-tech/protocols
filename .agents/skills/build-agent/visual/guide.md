# Visual scaffold

Part of the build-agent skill ([SKILL.md](../SKILL.md)). Limits and sandbox rules: [platform-facts.md](../platform-facts.md).

A visual scaffold only helps if the builder reads it correctly. This guide
turns pictures and motion into words, numbers and rules.

## 1. Find out what each file is

Do not trust the extension. Check the type (`file <path>`, or the first
bytes):

| Bytes / type | What it is | What to do |
|---|---|---|
| PNG, JPEG, WebP, SVG | an image | look at it directly |
| `PK` zip containing `agent.json` | **a packed agent file** (`.axe`), not artwork | ignore for visual work. It may carry another extension |
| PDF (`%PDF`) named `.ai` | Illustrator, PDF-compatible | convert a page to PNG, or ask for exports |
| `8BPS` | Photoshop | ask for PNG exports of the artboards |
| `\x00\xffKA` | Affinity | ask for PNG/SVG exports |
| `fig-kiwi` | Figma file | ask for PNG/SVG exports of the frames |
| MP4 / MOV | motion | see step 3 |
| zip with `ppt/` | PowerPoint | see step 3 |

Project files (`.psd`, `.af`, `.fig`, `.prproj`, `.aep`) cannot be read.
Ask the creator once for exactly the exports you need: PNG for stills, MP4
for motion, PDF or PNG for slides.

## 2. Read stills

Look at every image yourself, following [reading-visuals.md](reading-visuals.md):
first impression, layout, colour, type, shape, components and their states,
character, implied motion.

**Colours must be exact.** Ask the creator for the hex values from their
design tool, or measure them with any eyedropper. Never estimate hex from a
glance. Name each by role: bg, surface, ink, muted, accent.

## 3. Read motion

- **Video:** take key frames, for example
  `ffmpeg -i in.mp4 -vf "select='gt(scene,0.3)'" -fps_mode vfr frames/%03d.png`
  (or ask for exported stills of each key moment). Look at them in order.
- **Slides:** ask for a PDF or PNG export of the deck, and for the speaker
  notes; the notes often hold the real intent.

Fill in `templates/beats.md`: per beat, what is on screen, how it moves, the
sound, the feel, and whether the **scene** plays it on its own or it waits
for the **agent**. Every agent-driven beat needs a designed wait (3–60 s).

## 4. Write the brief

Copy the templates into `docs/design/`: `brief.md`, `tokens.json`, and
`beats.md` when there is motion. Replace `{{TITLE}}`. Fill every section;
delete the ones that truly do not apply (no character → delete Character).

- **Name the source of truth** for each thing: "this PNG for the look;
  SOUL.md for the personality." When they disagree, write the tension in one
  line; do not redesign silently.
- **Words that build.** "Warm" is not enough; "soft light from the left,
  14px corners, cream not white, nothing pure black" is.
- **Design the wait.** What the person sees and hears during a model turn.
- **Phone too.** Say what changes at 390px wide.

## 5. Check it

Give the brief and tokens, without the images, to someone (or a fresh
session) and ask them to sketch the main screen. If the sketch does not feel
like the source, the brief is missing something: fix the brief.
