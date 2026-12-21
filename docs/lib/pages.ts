// Reads the pages folder: routes, front matter, includes and navigation.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { load } from "js-yaml";
import { Type } from "typebox";
import { Value } from "typebox/value";
import { pagesDir } from "./site.ts";

const Frontmatter = Type.Object({
  title: Type.Optional(Type.String()),
  description: Type.Optional(Type.String()),
});

const Meta = Type.Object({
  title: Type.Optional(Type.String()),
  pages: Type.Optional(Type.Array(Type.String())),
});

export type Frontmatter = Type.Static<typeof Frontmatter>;

/** Checks front matter that a YAML parser returned. */
export function parseFrontmatter(yaml: string): Frontmatter {
  return Value.Parse(Frontmatter, load(yaml) ?? {});
}

function readMeta(dir: string): Type.Static<typeof Meta> {
  return Value.Parse(
    Meta,
    JSON.parse(readFileSync(join(dir, "meta.json"), "utf8")),
  );
}

type SidebarItem = {
  text: string;
  link?: string;
  collapsed?: boolean;
  items?: SidebarItem[];
};

const pageExtension = /\.mdx?$/;
const includeTag = /<include>([^<]+)<\/include>/g;

/** The route of a page file, or undefined for a file outside the pages. */
export function routeOf(file: string): string | undefined {
  const path = relative(pagesDir, file);
  if (path.startsWith("..") || !pageExtension.test(path)) return undefined;
  const route = path
    .split(sep)
    .join("/")
    .replace(pageExtension, "")
    .replace(/(^|\/)index$/, "");
  return `/${route}`.replace(/(.)\/$/, "$1");
}

/** The front matter of a page's source text. */
export function frontmatterOf(source: string): Frontmatter {
  const match = /^---\r?\n([\s\S]*?)\r?\n---/.exec(source);
  return parseFrontmatter(match?.[1] ?? "");
}

/** Every page file under `dir`, at any depth. */
export function pageFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return pageFiles(path);
    return pageExtension.test(entry.name) ? [path] : [];
  });
}

/** One `<include>` in a page. */
export type Include = {
  /** The path as the page writes it. */
  path: string;
  /** The file that the path names. */
  file: string;
  /** The route of the page that includes it. */
  route: string;
};

/** Every `<include>` in the pages. */
export function includes(): Include[] {
  return pageFiles(pagesDir).flatMap((page) => {
    const route = routeOf(page);
    if (!route) return [];
    return Array.from(
      readFileSync(page, "utf8").matchAll(includeTag),
      (match) => {
        const path = (match[1] ?? "").trim();
        return { path, file: resolve(dirname(page), path), route };
      },
    );
  });
}

function pageFile(dir: string, name: string): string | undefined {
  return [".mdx", ".md"]
    .map((extension) => join(dir, `${name}${extension}`))
    .find((file) => pageFiles(dir).includes(file));
}

function titleOf(file: string): string {
  const { title } = frontmatterOf(readFileSync(file, "utf8"));
  if (!title) throw new Error(`${file} has no title in its front matter`);
  return title;
}

function sidebarItems(dir: string): SidebarItem[] {
  return (readMeta(dir).pages ?? []).map((name) => {
    const file = pageFile(dir, name);
    if (file) return { text: titleOf(file), link: routeOf(file) };
    const folder = join(dir, name);
    const { title } = readMeta(folder);
    if (!title) throw new Error(`${folder}/meta.json has no title`);
    return { text: title, collapsed: true, items: sidebarItems(folder) };
  });
}

/**
 * The sidebar, in the order that each folder's meta.json gives. Every folder
 * group, at every level, starts collapsed. Vocs opens a collapsed group on its
 * own when the current page is inside it.
 */
export function sidebar(): SidebarItem[] {
  return sidebarItems(pagesDir);
}
