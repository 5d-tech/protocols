# Mockup review checklist

Go through this before showing a mockup to anyone. Look at screenshots, not
only at the code.

## Experience

- [ ] The first screen makes the next action obvious within 3 seconds.
- [ ] Every screen has one main action. Secondary actions look secondary.
- [ ] The wait is designed: at 8 s think time, something on screen says the
      agent is working, and the screen still feels alive.
- [ ] Input is disabled (and looks disabled) while the agent works.
- [ ] Text is the real length. The longest realistic `say` line still fits.
- [ ] There is an end: a result, a summary, a "done" that returns to chat.
- [ ] The person could finish in chat alone if they declined the scene.
- [ ] Each click that would reach the agent is a real decision, not a toggle.

## Look

- [ ] Works at 390px: nothing clipped, tap targets at least 44px.
- [ ] Contrast is readable in every variant (light and dark).
- [ ] Motion has a purpose, and `prefers-reduced-motion` turns it down.
- [ ] Variants differ in personality, not only in colour.

## Scene-ready

- [ ] One file. No `<script src="http…">`, no remote fonts or images
      (use inline SVG, `data:` URLs, or system fonts).
- [ ] No `localStorage`, cookies, `<form>`, `eval`. Workers use `blob:` URLs only.
- [ ] Hash links only for in-page navigation.
- [ ] States are plain JSON in the shape the contract will use.

## Presentable

- [ ] `#autoplay&fast` tells the whole story without touching anything.
- [ ] Every important state has a `#state=` name.
- [ ] `#nodemo` hides the panel for screenshots.
