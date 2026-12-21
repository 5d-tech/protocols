// Covers `remarkInclude` and `remarkTitle` (lib/remark.ts), which pull a spec
// into its page and add a page's heading and description from its front
// matter.
//
// Everything is real: the plugins run on real syntax trees and VFiles, and
// read the includes of the site's own pages and the specs that they name.
//
// Accepts: a file with no path, as the search indexer gives, gets a top-level
// heading and description. A file with a path, as the page build gives, gets
// the two grouped in an `hgroup`. With no path, a paragraph that holds an
// include path is replaced by that file, tables read as tables; and a page
// with its own heading gets its title and description after it.
// Rejects: a title that the heading already holds is not repeated, and a file
// with a path keeps only the spec's heading.

import { describe, expect, test } from "bun:test";
import type { Root } from "mdast";
import { VFile } from "vfile";
import { includes } from "./pages.ts";
import { remarkInclude, remarkTitle } from "./remark.ts";

/**
 * The top-level nodes of a page after its front matter, as the search indexer
 * gives it: no path, and the include tag stripped down to its path.
 */
function indexed(include: string): Root["children"] {
  const tree: Root = {
    type: "root",
    children: [
      { type: "yaml", value: "title: Name" },
      { type: "paragraph", children: [{ type: "text", value: include }] },
    ],
  };
  const file = new VFile();
  remarkInclude()(tree, file);
  return tree.children.slice(1);
}

/** A page whose first-level heading comes from the spec that it includes. */
const specHeading: Root["children"][number] = {
  type: "heading",
  depth: 1,
  children: [{ type: "text", value: "Name v1" }],
};

/** The top-level nodes of such a page after the plugin adds what it adds. */
function besideHeading(title: string, path?: string): Root["children"] {
  const tree: Root = {
    type: "root",
    children: [{ type: "yaml", value: `title: ${title}` }, specHeading],
  };
  remarkTitle()(tree, new VFile({ path }));
  return tree.children.slice(1);
}

/** The top-level nodes that the plugin adds to a page with front matter. */
function titled(path?: string): Root["children"] {
  const tree: Root = {
    type: "root",
    children: [
      { type: "yaml", value: "title: Name\ndescription: What it is." },
    ],
  };
  remarkTitle()(tree, new VFile({ path }));
  return tree.children.slice(1);
}

describe("the page heading", () => {
  // Regression: grouped, the search indexer never saw the title.
  test("a file with no path gets a top-level heading and description", () => {
    expect(titled()).toMatchObject([
      { type: "heading", depth: 1, children: [{ value: "Name" }] },
      { type: "paragraph", children: [{ value: "What it is." }] },
    ]);
  });

  // Guard: passes on the code before the path condition too.
  test("a file with a path gets the two grouped in an hgroup", () => {
    expect(titled("/pages/name.mdx")).toMatchObject([
      {
        type: "mdxJsxFlowElement",
        name: "hgroup",
        children: [{ type: "heading" }, { type: "paragraph" }],
      },
    ]);
  });
});

describe("an include that the search indexer stripped", () => {
  test("a known include path is replaced by the file", () => {
    for (const { path } of includes()) {
      const nodes = indexed(path);
      expect(nodes.filter((n) => n.type === "heading").length).toBeGreaterThan(
        1,
      );
    }
  });

  test("a table in a spec becomes a table node", () => {
    const nodes = includes().flatMap(({ path }) => indexed(path));
    expect(nodes.map((node) => node.type)).toContain("table");
  });
});

describe("a page that keeps the spec's heading", () => {
  // Regression: the page's title was nowhere in the search index.
  test("a different page title follows the heading", () => {
    expect(besideHeading("Other")).toMatchObject([
      specHeading,
      { type: "paragraph", children: [{ value: "Other" }] },
    ]);
  });

  // Guard: passes on the old code, which added nothing.
  test("a title that the heading holds is not repeated", () => {
    expect(besideHeading("Name")).toEqual([specHeading]);
  });

  // Guard: passes on the old code, which added nothing.
  test("a file with a path keeps only the spec's heading", () => {
    expect(besideHeading("Other", "/pages/name.mdx")).toEqual([specHeading]);
  });
});
