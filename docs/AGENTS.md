# Protocol documentation site

This app is the documentation site for the Portal and axe protocols, the
PIC runtime APIs, and the `aex` CLI. It uses [Vocs](https://vocs.dev), and
it exports a static site mounted at `/docs`.

Vocs 2 differs from Vocs 1 and changes quickly. Read
<https://vocs.dev/llms.txt> before you change `vocs.config.ts` or use a Vocs
feature.

## Content

- Put guides in `content/pages`. Each page has a `title` and a `description`
  in its front matter, and no first-level heading: the site adds it. A
  `meta.json` in each folder gives the navigation order. A name in it can
  be a path into a subfolder (`specification/Portal`): the page then shows
  in this folder's group, and the subfolder gets no group and no
  `meta.json`. Keep the sidebar at two levels this way. A name in it can
  be a path into a subfolder (`specification/Portal`): the page then shows
  in this folder's group, and the subfolder gets no group and no
  `meta.json`. Keep the sidebar at two levels this way.
- `<include>path</include>` pulls a Markdown file into a page whole, with the
  path relative to the page. The specification pages use it. The site search
  indexes the text of the included file.
- The site is neutral protocol documentation. Agency is one host and index.
  When a page describes what Agency does, mark it as host behavior, not as
  protocol.
- The specifications (`portal/specs/`, `axe/specs/`) are the source of
  truth. Explain them and link to the spec section. Do not copy long
  normative text: a copy drifts. Every guide page links to its spec.
- Write links to other pages as relative file paths (`./scenes.mdx`), and
  name an image by its relative path too. Do not start a link with `/docs`:
  the base path is added for you. `bun run check-links` checks the links
  after a build.
- Keep the site name in `appName` (`lib/site.ts`) only.

## How the pages become a site

`vocs.config.ts` builds the sidebar from the `meta.json` files
(`lib/pages.ts`) and adds the remark plugins in `lib/remark.ts`. They add the
page heading, expand `<include>`, and turn a relative file link into a site
path. `scripts/export.ts` then writes `out/` from the Vocs build in
`dist/public`. It adds the Markdown copy of each page at the page's URL plus
`.md`, and the spec files under `markdown/`. It also makes the ids in the
search index relative to `docs/` (`lib/search-index.ts`): Vocs names them
after the absolute path of the page, and the index is published. The export
fails when a page has no search entry.

## Commands

Run these commands from the repository root:

```bash
bun --filter protocols-docs dev
bun --filter protocols-docs typecheck
bun --filter protocols-docs build
bun --filter protocols-docs check-links
```

Local `dev` listens on port 3001. `check-links` needs a finished `build`.

## Versions

`waku` is pinned to the version that the Vocs template names. Vocs reaches
into Waku's unstable exports, and a newer Waku can remove one. Change the two
together.

The site needs one installed copy of Waku. A dependency of this package that
Vite also takes as an optional peer (`yaml` is one) can make Bun install a
second Vite and with it a second Waku. The build still passes, and every
page then renders blank with "Missing Router" in the console. After you
change the dependencies, open a built page in a browser.
