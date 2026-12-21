// Remark plugins that let the pages keep plain Markdown conventions: a title
// in the front matter, links and images written as relative file paths, and
// a spec file pulled in whole with <include>.

import { readFileSync } from "node:fs";
import { dirname, relative, resolve } from "node:path";
import type { Program } from "estree";
import type {
  Definition,
  Heading,
  Link,
  Paragraph,
  Root,
  RootContent,
} from "mdast";
import type {
  MdxJsxAttribute,
  MdxJsxFlowElement,
  MdxJsxTextElement,
  MdxjsEsm,
} from "mdast-util-mdx";
import type {} from "mdast-util-to-hast";
import { toString as textOf } from "mdast-util-to-string";
import remarkGfm from "remark-gfm";
import remarkParse from "remark-parse";
import { unified } from "unified";
import { SKIP, visit } from "unist-util-visit";
import type { VFile } from "vfile";
import { includes, parseFrontmatter, routeOf } from "./pages.ts";
import { specDirs, specFileUrl } from "./site.ts";

declare module "mdast" {
  /** The file a link was written in, when that is not the page. */
  interface LinkData {
    sourceFile?: string;
  }
  interface DefinitionData {
    sourceFile?: string;
  }
}

const markdownParser = unified().use(remarkParse);
const gfmParser = unified().use(remarkParse).use(remarkGfm);

/**
 * The attribute that Vocs styles select. Vocs marks every node with it
 * before these plugins run, so what they add has to be marked here.
 */
const scope: MdxJsxAttribute = {
  type: "mdxJsxAttribute",
  name: "data-v",
  value: "",
};

/** Marks the nodes that the plugins above added, as Vocs marks its own. */
export function remarkScope() {
  return (tree: Root) => {
    visit(tree, (node) => {
      node.data = {
        ...node.data,
        hProperties: { ...node.data?.hProperties, "data-v": "" },
      };
    });
  };
}

/** A first column whose longest cell has at most this many characters stays on one line. */
const titleColumnLimit = 36;
/** As `titleColumnLimit`, for the other columns: a status, a type, a name. */
const sideColumnLimit = 24;
/** What a column's padding takes, in characters. */
const columnPadding = 3;
/**
 * The most characters that the one-line columns of a table may hold between
 * them. It is about half of the text column, so the columns that wrap keep
 * the other half.
 */
const oneLineBudget = 52;
/** About how many characters of table text fit across the text column. */
const tableCapacity = 80;

/** The length of the longest word in a text: the least width it can wrap to. */
function longestWord(text: string): number {
  return Math.max(0, ...text.split(/\s+/).map((word) => word.length));
}

/**
 * Marks the short columns of each table with `data-nowrap`, and `_root.css`
 * keeps those on one line. The browser's own table layout gives a long
 * description column nearly all the width and breaks a short title column
 * beside it at every space. The first column is counted first; then the
 * other columns, shortest first, while the budget lasts. A column is not
 * marked when the table would then be wider than the page: the other
 * columns still need room for their headings and their longest words.
 */
export function remarkTableColumns() {
  return (tree: Root) => {
    visit(tree, "table", (table) => {
      const [header, ...body] = table.children;
      if (!header) return;
      // Per column: the longest cell, and the least width it can wrap to. A
      // heading never wraps, so it counts whole.
      const columns = header.children.map((heading, column) => {
        const cells = body.map((row) => textOf(row.children[column]));
        const title = textOf(heading).length;
        return {
          column,
          width: Math.max(title, ...cells.map((cell) => cell.length)),
          least: Math.max(title, ...cells.map(longestWord)),
        };
      });
      const leastTotal = columns.reduce(
        (sum, { least }) => sum + least + columnPadding,
        0,
      );
      const titleFirst = [...columns].sort((a, b) => {
        if (a.column === 0) return -1;
        if (b.column === 0) return 1;
        return a.width - b.width;
      });
      const oneLine = new Set<number>();
      let used = 0;
      let extra = 0;
      for (const { column, width, least } of titleFirst) {
        const limit = column === 0 ? titleColumnLimit : sideColumnLimit;
        const cost = width + columnPadding;
        const grows = width - least;
        if (width > limit) continue;
        if (used + cost > oneLineBudget) continue;
        if (leastTotal + extra + grows > tableCapacity) continue;
        used += cost;
        extra += grows;
        oneLine.add(column);
      }
      for (const row of table.children) {
        row.children.forEach((cell, column) => {
          if (!oneLine.has(column)) return;
          cell.data = {
            ...cell.data,
            hProperties: { ...cell.data?.hProperties, "data-nowrap": "" },
          };
        });
      }
    });
  };
}

/** True for a URL that is not a relative file path. */
function isSitePathOrUrl(url: string): boolean {
  return /^([a-z][a-z0-9+.-]*:|\/|#)/i.test(url);
}

/**
 * The `<include>` element that a top-level node is, if it is one. The page
 * build reads the tag on a line of its own as a block. The build of the
 * Markdown copy reads it as a paragraph that holds one element.
 */
function includeTag(
  node: RootContent,
): MdxJsxFlowElement | MdxJsxTextElement | undefined {
  const [only, ...rest] = node.type === "paragraph" ? node.children : [node];
  if (rest.length > 0) return undefined;
  const isElement =
    only?.type === "mdxJsxFlowElement" || only?.type === "mdxJsxTextElement";
  return isElement && only.name === "include" ? only : undefined;
}

/**
 * Replaces `<include>path</include>` with the Markdown file at `path`, which
 * is relative to the page. The file's comments are left out, and each of its
 * links remembers the file, so the link is resolved from there. The search
 * indexer strips the tags before this runs and leaves a paragraph that holds
 * the path, so there a known include path is replaced too.
 */
export function remarkInclude() {
  const known = includes();
  /** The file an include names. Vocs gives no page path when it writes the
   * Markdown copy of a page, so there the path must name one file wherever
   * it is written. */
  const fileOf = (path: string, page: string | undefined): string => {
    if (page) return resolve(dirname(page), path);
    const files = new Set(
      known.filter((include) => include.path === path).map((i) => i.file),
    );
    const [file] = files;
    if (files.size !== 1 || !file) {
      throw new Error(`<include>${path}</include> does not name one file`);
    }
    return file;
  };
  return (tree: Root, file: VFile) => {
    tree.children = tree.children.flatMap((node): RootContent[] => {
      const tag = includeTag(node);
      const stripped =
        !file.path &&
        node.type === "paragraph" &&
        known.some((include) => include.path === textOf(node).trim());
      if (!tag && !stripped) return [node];
      const source = fileOf(textOf(tag ?? node).trim(), file.path);
      // The page is rendered and indexed with GFM. Its Markdown copy, which
      // still has the tag, is written without, and there a table stays text,
      // as the tables of the page itself do.
      const parser = tag && !file.path ? markdownParser : gfmParser;
      const included = parser.parse(readFileSync(source, "utf8"));
      visit(included, "html", (comment, index, parent) => {
        if (!parent || index === undefined) return;
        if (!comment.value.startsWith("<!--")) return;
        parent.children.splice(index, 1);
        return [SKIP, index];
      });
      const remember = (link: Link | Definition) => {
        link.data = { ...link.data, sourceFile: source };
      };
      visit(included, "link", remember);
      visit(included, "definition", remember);
      return included.children;
    });
  };
}

/**
 * Adds the page heading from the front matter's title and description. A
 * page that already has a first-level heading, as an included spec does,
 * keeps its own. For the search indexer, which gives no path, the title and
 * description of such a page follow that heading, so that both are indexed.
 */
export function remarkTitle() {
  return (tree: Root, file: VFile) => {
    const own = tree.children.findIndex(
      (n) => n.type === "heading" && n.depth === 1,
    );
    if (own !== -1) {
      const front = tree.children.find((node) => node.type === "yaml");
      if (file.path || !front) return;
      const { title, description } = parseFrontmatter(front.value);
      const inHeading = title && textOf(tree.children[own]).includes(title);
      const value = [inHeading ? undefined : title, description]
        .filter(Boolean)
        .join(". ");
      if (!value) return;
      tree.children.splice(own + 1, 0, {
        type: "paragraph",
        children: [{ type: "text", value }],
      });
      return;
    }
    // The Markdown copy has no front matter node by now: Vocs has moved it
    // to the file's data.
    const yaml = tree.children.find((node) => node.type === "yaml");
    const frontmatter = yaml
      ? parseFrontmatter(yaml.value)
      : parseFrontmatter(JSON.stringify(file.data.frontmatter ?? {}));
    if (!frontmatter.title) return;
    const heading: Heading = {
      type: "heading",
      depth: 1,
      children: [{ type: "text", value: frontmatter.title }],
    };
    const description: Paragraph | undefined = frontmatter.description
      ? {
          type: "paragraph",
          children: [{ type: "text", value: frontmatter.description }],
        }
      : undefined;
    const start = tree.children.findIndex(
      (node) => node.type !== "yaml" && node.type !== "mdxjsEsm",
    );
    const at = start === -1 ? tree.children.length : start;
    if (!yaml || !description || !file.path) {
      tree.children.splice(
        at,
        0,
        heading,
        ...(description ? [description] : []),
      );
      return;
    }
    // The rendered page groups the two as Vocs does for
    // `# Title [Description]`. The search indexer runs the plugins without a
    // path and only sees top-level headings, so there the two stay ungrouped.
    const group: MdxJsxFlowElement = {
      type: "mdxJsxFlowElement",
      name: "hgroup",
      attributes: [scope],
      children: [heading, description],
    };
    tree.children.splice(at, 0, group);
  };
}

/**
 * Turns a link written as a relative file path into a site path: the route
 * of a page, the page that shows a spec, or the published copy of another
 * spec file. Other links are left as they are.
 */
export function remarkFileLinks() {
  const included = new Map(includes().map((i) => [i.file, i.route]));
  return (tree: Root, file: VFile) => {
    const resolveLink = (link: Link | Definition) => {
      if (isSitePathOrUrl(link.url)) return;
      // Without a page path, Vocs resolves the page's own links itself.
      const source = link.data?.sourceFile ?? file.path;
      if (!source) return;
      const [path = "", hash = ""] = link.url.split(/(?=#)/);
      const target = resolve(dirname(source), decodeURIComponent(path));
      const route = included.get(target) ?? routeOf(target);
      if (route) {
        link.url = `${route}${hash}`;
        return;
      }
      for (const [family, dir] of Object.entries(specDirs)) {
        if (dirname(target) === dir) {
          link.url = `${specFileUrl(family, relative(dir, target))}${hash}`;
        }
      }
    };
    visit(tree, "link", resolveLink);
    visit(tree, "definition", resolveLink);
  };
}

/** The syntax tree of a reference to one identifier. */
function identifier(name: string): Program {
  return {
    type: "Program",
    sourceType: "module",
    body: [
      { type: "ExpressionStatement", expression: { type: "Identifier", name } },
    ],
  };
}

/**
 * Imports each image that a page names by a relative path, so the build
 * publishes the file. The Markdown copy of a page keeps the plain image.
 */
export function remarkImageImports() {
  return (tree: Root, file: VFile) => {
    if (!file.path) return;
    const imports: MdxjsEsm[] = [];
    visit(tree, "image", (image, index, parent) => {
      if (!parent || index === undefined || isSitePathOrUrl(image.url)) return;
      const name = `image${imports.length}`;
      const source = image.url.startsWith(".") ? image.url : `./${image.url}`;
      imports.push({
        type: "mdxjsEsm",
        value: "",
        data: {
          estree: {
            type: "Program",
            sourceType: "module",
            body: [
              {
                type: "ImportDeclaration",
                attributes: [],
                specifiers: [
                  {
                    type: "ImportDefaultSpecifier",
                    local: { type: "Identifier", name },
                  },
                ],
                source: { type: "Literal", value: source },
              },
            ],
          },
        },
      });
      const element: MdxJsxTextElement = {
        type: "mdxJsxTextElement",
        name: "img",
        children: [],
        attributes: [
          scope,
          { type: "mdxJsxAttribute", name: "alt", value: image.alt ?? "" },
          {
            type: "mdxJsxAttribute",
            name: "src",
            value: {
              type: "mdxJsxAttributeValueExpression",
              value: name,
              data: { estree: identifier(name) },
            },
          },
        ],
      };
      parent.children[index] = element;
    });
    tree.children.unshift(...imports);
  };
}
