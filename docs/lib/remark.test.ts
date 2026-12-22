// Covers `remarkInclude` and `remarkTitle` (lib/remark.ts), which pull a spec
// into its page and add a page's heading and description from its front
// matter.
//
// Everything is real: the plugins run on real syntax trees and VFiles, and
// read the includes of the site's own pages and one spec that they name.
//
// Accepts: a file with no path, as the search indexer gives, gets a top-level
// heading and description. A file with a path, as the page build gives, gets
// the two grouped in an `hgroup`. With no path, a paragraph that holds an
// include path is replaced by that file, tables read as tables; and a page
// with its own heading gets its title and description right after it.
// Rejects: a title that the heading already holds is not repeated, and a file
// with a path keeps only the spec's heading. A bare include path stays as it
// is in a file with a path, and so does a paragraph that only mentions one. An
// include that still has its tag, as in the Markdown copy, gets no table node.

import { describe, expect, test } from "bun:test";
import type { Root } from "mdast";
import { VFile } from "vfile";
import { includes } from "./pages.ts";
import { remarkInclude, remarkTitle } from "./remark.ts";

/** A paragraph that holds only text. */
function paragraph(value: string): Root["children"][number] {
  return { type: "paragraph", children: [{ type: "text", value }] };
}

/**
 * The top-level nodes after the front matter of a page that holds `node`, once
 * `remarkInclude` has run. With no path by default, as Vocs runs it for the
 * search index and the Markdown copy.
 */
function expanded(
  node: Root["children"][number],
  path?: string,
): Root["children"] {
  const tree: Root = {
    type: "root",
    children: [{ type: "yaml", value: "title: Name" }, node],
  };
  remarkInclude()(tree, new VFile({ path }));
  return tree.children.slice(1);
}

/** An include that still has its tag, as the Markdown copy's build reads it. */
function tagged(value: string): Root["children"][number] {
  return {
    type: "paragraph",
    children: [
      {
        type: "mdxJsxTextElement",
        name: "include",
        attributes: [],
        children: [{ type: "text", value }],
      },
    ],
  };
}

/**
 * The include path of the spec that the parsing tests expand. One spec is
 * enough for them, and parsing them all can pass the test timeout on a busy
 * machine.
 */
function specPath(): string {
  const found = includes().find((i) => i.file.endsWith("agent-process.md"));
  if (!found) throw new Error("no page includes agent-process.md");
  return found.path;
}

/** A page whose first-level heading comes from the spec that it includes. */
const specHeading: Root["children"][number] = {
  type: "heading",
  depth: 1,
  children: [{ type: "text", value: "Name v1" }],
};

/** The text under the spec's heading. */
const body = paragraph("Body.");

/** The top-level nodes of such a page once `remarkTitle` has run. */
function besideHeading(title: string, path?: string): Root["children"] {
  const tree: Root = {
    type: "root",
    children: [
      { type: "yaml", value: `title: ${title}\ndescription: What it is.` },
      specHeading,
      body,
    ],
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
    const nodes = expanded(paragraph(specPath()));
    expect(nodes.filter((n) => n.type === "heading").length).toBeGreaterThan(1);
  });

  test("a table in a spec becomes a table node", () => {
    const nodes = expanded(paragraph(specPath()));
    expect(nodes.map((node) => node.type)).toContain("table");
  });

  // Guard: passes on the old code, which left every bare paragraph.
  test("a bare path in a file that has a path stays as it is", () => {
    for (const { path } of includes()) {
      const node = paragraph(path);
      expect(expanded(node, "/pages/name.mdx")).toEqual([node]);
    }
  });

  // Guard: passes on the old code, which left every bare paragraph.
  test("a paragraph that only mentions an include path stays as it is", () => {
    for (const { path } of includes()) {
      const node = paragraph(`See ${path} for more.`);
      expect(expanded(node)).toEqual([node]);
    }
  });
});

describe("an include that still has its tag", () => {
  // Guard: passes on the old code, which read the Markdown copy without GFM.
  test("a spec in the Markdown copy gets no table node", () => {
    const nodes = expanded(tagged(specPath()));
    expect(nodes.map((node) => node.type)).toContain("heading");
    expect(nodes.map((node) => node.type)).not.toContain("table");
  });
});

describe("a page that keeps the spec's heading", () => {
  // Without this paragraph, expanding the include would drop the page's title
  // from the search index.
  test("a different title and the description follow the heading", () => {
    expect(besideHeading("Other")).toEqual([
      specHeading,
      paragraph("Other. What it is."),
      body,
    ]);
  });

  test("a title that the heading holds is not repeated", () => {
    expect(besideHeading("Name")).toEqual([
      specHeading,
      paragraph("What it is."),
      body,
    ]);
  });

  // Guard: passes on the old code, which added nothing.
  test("a file with a path keeps only the spec's heading", () => {
    expect(besideHeading("Other", "/pages/name.mdx")).toEqual([
      specHeading,
      body,
    ]);
  });
});
