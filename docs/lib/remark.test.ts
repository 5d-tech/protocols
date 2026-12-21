// Covers `remarkTitle` (lib/remark.ts), which adds a page's heading and
// description from its front matter.
//
// Everything is real: the plugin runs on a real syntax tree and VFile.
//
// Accepts: a file with no path, as the search indexer gives, gets a top-level
// heading and description. A file with a path, as the page build gives, gets
// the two grouped in an `hgroup`.

import { describe, expect, test } from "bun:test";
import type { Root } from "mdast";
import { VFile } from "vfile";
import { remarkTitle } from "./remark.ts";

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
