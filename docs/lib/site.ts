// Names and paths that the config, the Markdown plugins and the scripts share.

import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const appName = "Agent Protocols";
export const appDescription =
  "Build agents with aex and learn the Portal and axe protocols.";

/** Where the site is mounted on the origin that serves it. */
export const basePath = "/docs";

/**
 * The origin that serves the site in production. A link preview needs the
 * absolute URL of its image, so only the Open Graph image uses it.
 */
export const publicOrigin = "https://dev.app.agency";

export const docsDir = dirname(dirname(fileURLToPath(import.meta.url)));
export const repoDir = dirname(docsDir);
export const pagesDir = join(docsDir, "content", "pages");

/** The spec folders whose files the site publishes as they are. */
export const specDirs = {
  portal: join(repoDir, "portal", "specs"),
  axe: join(repoDir, "axe", "specs"),
} as const;

/** The site path of a published spec file, without the base path. */
export function specFileUrl(family: string, file: string): string {
  return `/markdown/${family}/specs/${file}`;
}
