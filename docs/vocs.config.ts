// Configures the documentation site: a static export mounted at /docs.

import { defineConfig } from "vocs/config";
import { markdown as starterPromptButton } from "./components/StarterPromptButton.tsx";
import { darkByDefault, logoOpensSiteRoot } from "./lib/head-scripts.ts";
import { sidebar } from "./lib/pages.ts";
import {
  remarkFileLinks,
  remarkImageImports,
  remarkInclude,
  remarkScope,
  remarkTableColumns,
  remarkTitle,
} from "./lib/remark.ts";
import { appDescription, appName, basePath, publicOrigin } from "./lib/site.ts";

/** The font files that `content/pages/_root.css` loads from `public/fonts`. */
const fontFiles = ["rubik.woff2", "spline-sans-mono.woff2"];

export default defineConfig({
  title: appName,
  description: appDescription,
  titleTemplate: `%s | ${appName}`,
  basePath,
  srcDir: "content",
  renderStrategy: "full-static",
  // The cream A on the dark ground: the site is dark unless the reader
  // chooses light (`darkByDefault`).
  iconUrl: "/icon-dark.png",
  // The link preview: the dark "Agency | Developers" card, the same picture
  // as the developer site's. Vocs adds no image to a static export unless
  // this names one.
  ogImageUrl: `${publicOrigin}${basePath}/og.png`,
  // The Agency wordmark from the Agency app's AgencyLogo component, in
  // ink on the light theme and cream on the dark one.
  logoUrl: { light: "/logo-light.svg", dark: "/logo-dark.svg" },
  // The browser finds a font only after it reads `_root.css`, and until the
  // font arrives it draws the text in the fallback font. A preload starts the
  // download with the page. The URLs must equal the ones the built CSS names
  // (`_root.css` plus the base path), or the browser downloads each font twice.
  head: {
    link: fontFiles.map((file) => ({
      rel: "preload",
      as: "font",
      type: "font/woff2",
      href: `${basePath}/fonts/${file}`,
      crossorigin: "anonymous",
    })),
    script: [{ innerHTML: darkByDefault }, { innerHTML: logoOpensSiteRoot }],
  },
  // `bun run check-links` checks the export, which also holds the spec files
  // and the Markdown copies that are not pages.
  checkDeadlinks: false,
  sidebar: sidebar(),
  markdown: {
    remarkPlugins: [
      remarkInclude,
      remarkTitle,
      remarkFileLinks,
      remarkImageImports,
      remarkTableColumns,
      remarkScope,
    ],
    output: {
      validation: "fail",
      // Vocs loads a component's `markdown` export through Node loader hooks,
      // which fail under Bun (the Docker build runs `vocs build` there) and
      // leave the component without a renderer. A config renderer is used
      // before that load, so name each component here. The renderer is still
      // the component file's own `markdown` export.
      components: [
        {
          module: "./components/StarterPromptButton.tsx",
          export: "StarterPromptButton",
          render: starterPromptButton.StarterPromptButton,
        },
      ],
    },
  },
  codeHighlight: {
    themes: { light: "github-light", dark: "github-dark" },
  },
});
