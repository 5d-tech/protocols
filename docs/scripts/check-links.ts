// Checks every internal link in the built docs site.
//
// `bun run build` writes a static export to `out/`, served under the `/docs`
// base path. The Vocs build does not check links, because some of them name
// files that only the export holds: the spec files and the Markdown copy of
// each page. This script reads the export and fails when an `<a href>` names
// a page or an anchor that the export does not contain, or when a link in a
// Markdown file names a file that it does not contain. In a Markdown file the
// link may be absolute or relative, and its anchor is not checked.
//
// Usage, from `docs/` after `bun run build`:
//   bun scripts/check-links.ts           check ./out
//   bun scripts/check-links.ts <dir>     check another export directory

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { destinations } from "../lib/markdown.ts";
import { basePath } from "../lib/site.ts";

/** Every internal URL starts with the base path. */
const BASE_PATH = basePath;

/**
 * The fragment of the "skip to content" link that Vocs puts on every page.
 * Vocs 2.14.1 writes that link without the base path and corrects it in the
 * browser.
 */
const SKIP_LINK = "#vocs-content";

/** One link that does not resolve, with the page that contains it. */
interface BrokenLink {
  readonly page: string;
  readonly href: string;
  readonly reason: string;
}

/** Lists every file with an extension under a directory, recursively. */
function filesWith(dir: string, extension: string): string[] {
  const files: string[] = [];
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) {
      files.push(...filesWith(path, extension));
    } else if (entry.endsWith(extension)) {
      files.push(path);
    }
  }
  return files;
}

/** Decodes the HTML entities that can occur in an attribute value. */
function decodeEntities(value: string): string {
  return value
    .replace(/&amp;/g, "&")
    .replace(/&quot;/g, '"')
    .replace(/&#x27;/g, "'")
    .replace(/&#39;/g, "'")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">");
}

/** Returns the `href` of every `<a>` element in a page. */
function anchorHrefs(html: string): string[] {
  const hrefs: string[] = [];
  for (const match of html.matchAll(/<a\b[^>]*?\shref="([^"]*)"/g)) {
    const href = match[1];
    if (href !== undefined) hrefs.push(decodeEntities(href));
  }
  return hrefs;
}

/** Returns every element `id` in a page, the targets of `#fragment` links. */
function elementIds(html: string): Set<string> {
  const ids = new Set<string>();
  for (const match of html.matchAll(/\sid="([^"]*)"/g)) {
    const id = match[1];
    if (id !== undefined) ids.add(decodeEntities(id));
  }
  return ids;
}

/** Converts an export file path to the URL path the server serves it at. */
function urlPathOf(outDir: string, file: string): string {
  const rel = relative(outDir, file).split(sep).join("/");
  if (rel === "index.html") return `${BASE_PATH}/`;
  if (rel.endsWith("/index.html")) {
    return `${BASE_PATH}/${rel.slice(0, -"index.html".length)}`;
  }
  return `${BASE_PATH}/${rel}`;
}

/**
 * Maps a URL path under the base path to the export file that serves it, or
 * returns undefined when no file serves it. A page is `<path>/index.html`.
 */
function fileFor(outDir: string, urlPath: string): string | undefined {
  if (urlPath !== BASE_PATH && !urlPath.startsWith(`${BASE_PATH}/`)) {
    return undefined;
  }
  const rest = urlPath.slice(BASE_PATH.length).replace(/^\//, "");
  const candidates =
    rest === "" || rest.endsWith("/")
      ? [join(outDir, rest, "index.html")]
      : [join(outDir, rest), join(outDir, rest, "index.html")];
  return candidates.find(
    (candidate) => existsSync(candidate) && statSync(candidate).isFile(),
  );
}

/** True for a link that leaves the site, which this script does not check. */
function isExternal(href: string): boolean {
  return /^[a-z][a-z0-9+.-]*:/i.test(href) || href.startsWith("//");
}

/** Checks one export directory and returns every link that does not resolve. */
export function checkLinks(outDir: string): {
  pages: number;
  links: number;
  broken: BrokenLink[];
} {
  const files = filesWith(outDir, ".html");
  const idCache = new Map<string, Set<string>>();
  const idsOf = (file: string): Set<string> => {
    let ids = idCache.get(file);
    if (ids === undefined) {
      ids = elementIds(readFileSync(file, "utf8"));
      idCache.set(file, ids);
    }
    return ids;
  };

  const broken: BrokenLink[] = [];
  let links = 0;
  for (const file of files) {
    const pagePath = urlPathOf(outDir, file);
    for (const href of anchorHrefs(readFileSync(file, "utf8"))) {
      if (href === "" || isExternal(href) || href.endsWith(SKIP_LINK)) {
        continue;
      }
      links += 1;
      const url = new URL(href, `http://site${pagePath}`);
      const target = fileFor(outDir, decodeURIComponent(url.pathname));
      if (target === undefined) {
        broken.push({ page: pagePath, href, reason: "no such page" });
        continue;
      }
      const fragment = decodeURIComponent(url.hash.replace(/^#/, ""));
      if (fragment !== "" && !idsOf(target).has(fragment)) {
        broken.push({ page: pagePath, href, reason: "no such anchor" });
      }
    }
  }
  // A Markdown file is read without the site, so only the file that a link
  // names is checked, not the anchor in it.
  for (const file of filesWith(outDir, ".md")) {
    const page = `${BASE_PATH}/${relative(outDir, file).split(sep).join("/")}`;
    for (const { url: href } of destinations(readFileSync(file, "utf8"))) {
      if (isExternal(href) || href.startsWith("#")) continue;
      links += 1;
      const url = new URL(href, `http://site${page}`);
      if (fileFor(outDir, decodeURIComponent(url.pathname)) === undefined) {
        broken.push({ page, href, reason: "no such file" });
      }
    }
  }
  return { pages: files.length, links, broken };
}

/** Runs the check and sets a failing exit code when any link is broken. */
function main(): void {
  const outDir = process.argv[2] ?? join(import.meta.dirname, "..", "out");
  if (!existsSync(outDir)) {
    console.error(`${outDir} does not exist. Run \`bun run build\` first.`);
    process.exitCode = 1;
    return;
  }
  const { pages, links, broken } = checkLinks(outDir);
  for (const link of broken) {
    console.error(`${link.page}: ${link.href} (${link.reason})`);
  }
  console.log(
    `Checked ${links} internal links on ${pages} pages: ${broken.length} broken.`,
  );
  if (broken.length > 0) process.exitCode = 1;
}

if (import.meta.main) main();
