# Protocol documentation site

This [Vocs](https://vocs.dev) site holds the developer guides for the two
protocols in this repository, Portal and axe, for the PIC runtime APIs, and
for the `aex` CLI. It builds as a static site with the base path `/docs`. Any
web server can serve the `out/` directory at `/docs`. Agency currently serves
a copy at `https://app.agency/docs`.

The specifications in `portal/specs/` and `axe/specs/` are the source of
truth. The guides explain them and link to them.

## Run locally

Install the dependencies from the repository root:

```bash
bun install
```

Start the documentation app on port 3001:

```bash
bun --filter protocols-docs dev
```

Open <http://localhost:3001/docs>.

## Check the app

```bash
bun --filter protocols-docs typecheck
bun --filter protocols-docs build
bun --filter protocols-docs check-links
```

`build` runs Vocs, then `scripts/export.ts` writes the static export to
`out/`. `check-links` reads that export and fails when an internal link names
a page, an anchor or a file that does not exist. In the Markdown copies and
the spec files it checks that the file a link names exists, and not the
anchor in it. CI runs all three.

## Edit content

Guides are in `content/pages`. Root and folder `meta.json` files control the
navigation order (`lib/pages.ts` turns them into the Vocs sidebar). A page's
heading comes from the `title` and `description` in its front matter.

The export also serves `/docs/llms.txt`, `/docs/llms-full.txt`, and each page
as Markdown at its URL plus `.md` (`/docs/tutorials/first-agent.md`; the home
page is `/docs/index.md`). Vocs produces the Markdown from the same source as
the HTML pages. The spec files are served as they are below
`/docs/markdown/`, in the layout of `portal/specs` and `axe/specs`, so links
between them resolve.

Write links to other pages as relative file paths, such as
`[Scenes](./scenes.mdx)` or `[Approvals](../axe/approvals.mdx#follow-a-gated-call)`.
Do not start a link with `/docs`: the base path is added for you.

The site name is one constant, `appName` in `lib/site.ts`.

## Known limitations

- `bun --filter protocols-docs dev` does not serve the spec files below
  `/docs/markdown/`. Only the export has them.
