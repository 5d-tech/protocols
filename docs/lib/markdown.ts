// Reads the links in a Markdown file of the export, and rewrites them for a
// Markdown copy. The file is parsed, so a link in a code sample is not a
// link, and a destination may hold parentheses or escapes.

import remarkGfm from "remark-gfm";
import remarkParse from "remark-parse";
import { unified } from "unified";
import { visit } from "unist-util-visit";
import { basePath } from "./site.ts";

const parser = unified().use(remarkParse).use(remarkGfm);

/** One link, image or reference definition, with where it is in the file. */
interface Destination {
  readonly kind: "link" | "image" | "definition";
  readonly url: string;
  /** The offsets of the whole node in the file. */
  readonly start: number;
  readonly end: number;
}

const COMMENT_OPEN = "<!--";
const COMMENT_CLOSE = "-->";

/**
 * Every link, image and reference definition in a Markdown file. An HTML
 * comment is read as Markdown too: `llms-full.txt` holds its list of pages in
 * one.
 */
export function destinations(markdown: string): Destination[] {
  const found: Destination[] = [];
  visit(parser.parse(markdown), (node) => {
    const start = node.position?.start.offset;
    const end = node.position?.end.offset;
    if (start === undefined || end === undefined) return;
    if (node.type === "html") {
      const { value } = node;
      if (!value.startsWith(COMMENT_OPEN) || !value.endsWith(COMMENT_CLOSE)) {
        return;
      }
      const shift = start + COMMENT_OPEN.length;
      const inner = value.slice(COMMENT_OPEN.length, -COMMENT_CLOSE.length);
      for (const destination of destinations(inner)) {
        found.push({
          ...destination,
          start: destination.start + shift,
          end: destination.end + shift,
        });
      }
      return;
    }
    if (
      node.type === "link" ||
      node.type === "image" ||
      node.type === "definition"
    ) {
      found.push({ kind: node.type, url: node.url, start, end });
    }
  });
  return found;
}

/** The Markdown copy of a site path, or the path itself for a published file. */
function markdownPath(path: string): string {
  const isPage = /\.mdx?$/.test(path) || !/\.[a-z0-9]+$/i.test(path);
  if (!isPage) return `${basePath}${path}`;
  const page = path
    .replace(/\.mdx?$/, "")
    .replace(/\/index$/, "")
    .replace(/\/$/, "");
  return `${basePath}${page || "/index"}.md`;
}

/** What comes before the destination of an inline link or image. */
const BEFORE_DESTINATION = /\]\(\s*<?$/;

/** What may follow it, to the end of the link: an optional title. */
const AFTER_DESTINATION =
  /^>?(?:\s+(?:"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\((?:\\.|[^()\\])*\)))?\s*\)$/;

/**
 * The offset in the file where a destination starts, or undefined when the
 * file does not hold the destination as written (an escaped one, or a bare
 * URL), which is then left alone. The text of a link, the description of an
 * image and a title may hold the same URL, so an inline destination is the
 * occurrence that sits between `](` and the end of the link.
 */
function destinationOffset(
  markdown: string,
  { kind, url, start, end }: Destination,
): number | undefined {
  const source = markdown.slice(start, end);
  if (kind === "definition") {
    const offset = /^\[(?:\\.|[^\]\\])*\]:\s*<?/.exec(source)?.[0].length;
    return offset !== undefined && source.startsWith(url, offset)
      ? start + offset
      : undefined;
  }
  for (
    let at = source.indexOf(url);
    at >= 0;
    at = source.indexOf(url, at + 1)
  ) {
    if (
      BEFORE_DESTINATION.test(source.slice(0, at)) &&
      AFTER_DESTINATION.test(source.slice(at + url.length))
    ) {
      return start + at;
    }
  }
  return undefined;
}

/**
 * Points the site links in a Markdown copy at the Markdown copies of their
 * targets, under the base path, so a reader can follow them without the
 * HTML site. A link to a published file only gains the base path. A query or
 * a fragment stays after the path. The rest of the file is not changed.
 */
export function markdownLinks(markdown: string): string {
  const edits: { at: number; length: number; text: string }[] = [];
  for (const destination of destinations(markdown)) {
    const { url } = destination;
    if (!url.startsWith("/") || url.startsWith("//")) continue;
    const at = destinationOffset(markdown, destination);
    if (at === undefined) continue;
    const suffix = url.search(/[?#]/);
    const path = suffix < 0 ? url : url.slice(0, suffix);
    const rest = suffix < 0 ? "" : url.slice(suffix);
    edits.push({
      at,
      length: url.length,
      text: `${markdownPath(path)}${rest}`,
    });
  }
  let result = markdown;
  for (const edit of edits.sort((a, b) => b.at - a.at)) {
    result = `${result.slice(0, edit.at)}${edit.text}${result.slice(edit.at + edit.length)}`;
  }
  return result;
}

/** The page that holds the starter prompt, as the path of its Markdown copy. */
const setupPage = "getting-started.md";

/** The line that points an agent at the starter prompt. */
export const setupPointer = `> If you are an agent setting up aex for your user, follow the starter prompt in [Getting started](${basePath}/${setupPage}).`;

/**
 * Adds the setup pointer to a Markdown copy: a blockquote after the title and
 * the paragraph under it (the description, or the summary in `llms.txt`).
 * `page` is the copy's path in the export; the setup page itself is left as
 * it is, because the line would point at itself. A copy that does not start
 * with a title and a paragraph is left as it is.
 */
export function withSetupPointer(markdown: string, page: string): string {
  if (page === setupPage) return markdown;
  const match = /^# [^\n]*\n\n[^\n]+\n/.exec(markdown);
  if (!match) return markdown;
  const end = match[0].length;
  return `${markdown.slice(0, end)}\n${setupPointer}\n${markdown.slice(end)}`;
}
