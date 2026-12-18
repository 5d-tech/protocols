# Components

One folder per component: `components/<name>/{<Name>.tsx, <name>.css, README.md}`.

- A component takes props and renders. It never imports the bridge or the
  store: pages pass state down and callbacks up. This keeps every component
  usable in `#/gallery` with sample data.
- No imports between component folders.
  Shared pieces go in `components/ui/`.
- Colours, spacing and type come from `theme/tokens.css` variables only.
- Each README has a one-line purpose, the props, and a usage snippet.
- Narrow screen first: check every component at 390px wide.
