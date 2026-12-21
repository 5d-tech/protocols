// Covers lib/search-index.ts: `relativeSearchIndex`, which keeps the
// builder's absolute paths out of the published search index, and
// `pagesMissingFromSearch`, which lists the pages the index does not cover.
//
// Everything is real: the first takes a string and returns a string; the second
// reads this package's own pages folder.
//
// Accepts: an id that is an absolute path under the docs folder becomes
// relative, with its anchor. Rejects: an id that is not such a path
// (`nav:` ids, an absolute path outside the docs folder, a relative path) is
// left alone, as are all other keys, and a second run changes nothing.
// A page with an entry is not reported; a page without one is, and with no
// index every page is.
// It pins the rules that the export writes no local path into the search
// index in out/, and fails when a page has no search entry.

import { describe, expect, test } from "bun:test";
import { pagesMissingFromSearch, relativeSearchIndex } from "./search-index.ts";
import { docsDir as realDocsDir } from "./site.ts";

const docsDir = "/home/builder/checkout/docs";

/** A small index shaped like Vocs's, with the given `documentIds`. */
function indexWith(documentIds: Record<string, string>): string {
  return JSON.stringify({
    documentCount: 2,
    documentIds,
    storedFields: {
      "0": { href: "/docs/faq#the-project", title: "The project" },
    },
    index: [["term", { "0": { title: 1 } }]],
    serializationVersion: 2,
  });
}

describe("the ids in the search index", () => {
  test("an absolute page path becomes relative to the docs folder and keeps its anchor", () => {
    const out = JSON.parse(
      relativeSearchIndex(
        indexWith({ "0": `${docsDir}/content/pages/faq.mdx#the-project` }),
        docsDir,
      ),
    );
    expect(out.documentIds).toEqual({
      "0": "content/pages/faq.mdx#the-project",
    });
  });

  test("an id without an anchor becomes relative too", () => {
    const out = JSON.parse(
      relativeSearchIndex(
        indexWith({ "0": `${docsDir}/content/pages/faq.mdx` }),
        docsDir,
      ),
    );
    expect(out.documentIds["0"]).toBe("content/pages/faq.mdx");
  });

  // Regression: the anchor was cut at the first `#` of the whole id, so a docs
  // folder with a `#` in its name left the absolute path published.
  test("a docs folder whose name holds a # still gives a relative id", () => {
    const dir = "/tmp/build#336/docs";
    const out = JSON.parse(
      relativeSearchIndex(
        indexWith({ "0": `${dir}/content/pages/faq.mdx#the-project` }),
        dir,
      ),
    );
    expect(out.documentIds["0"]).toBe("content/pages/faq.mdx#the-project");
  });

  test("a nav id, a path outside the docs folder and a relative path stay as they are", () => {
    const ids = {
      "0": "nav:sidebar:/x",
      "1": "/elsewhere/docs/content/pages/faq.mdx#a",
      "2": "content/pages/faq.mdx#a",
      "3": `${docsDir}-other/page.mdx#a`,
    };
    const out = JSON.parse(relativeSearchIndex(indexWith(ids), docsDir));
    expect(out.documentIds).toEqual(ids);
  });
});

describe("the rest of the search index", () => {
  test("every key other than documentIds is unchanged", () => {
    const before = indexWith({ "0": `${docsDir}/content/pages/faq.mdx#a` });
    const after = JSON.parse(relativeSearchIndex(before, docsDir));
    const original = JSON.parse(before);
    expect({ ...after, documentIds: null }).toEqual({
      ...original,
      documentIds: null,
    });
  });

  test("rewriting twice gives the same text as rewriting once", () => {
    const once = relativeSearchIndex(
      indexWith({
        "0": `${docsDir}/content/pages/faq.mdx#a`,
        "1": "nav:sidebar:/x",
      }),
      docsDir,
    );
    expect(relativeSearchIndex(once, docsDir)).toBe(once);
  });
});

describe("the pages with no search entry", () => {
  const faq = "content/pages/faq.mdx";

  test("with no index every page is missing", () => {
    const missing = pagesMissingFromSearch([], realDocsDir);
    expect(missing).toContain(faq);
    expect(missing).toContain("content/pages/getting-started.mdx");
  });

  test("a page with an entry is not reported and the others are", () => {
    const all = pagesMissingFromSearch([], realDocsDir);
    const missing = pagesMissingFromSearch(
      [indexWith({ "0": `${faq}#the-project`, "1": "nav:sidebar:/x" })],
      realDocsDir,
    );
    expect(missing).toContain("content/pages/getting-started.mdx");
    expect(missing).toEqual(all.filter((page) => page !== faq));
  });

  test("entries in any of several indexes count", () => {
    const [first = "", second = "", ...rest] = pagesMissingFromSearch(
      [],
      realDocsDir,
    );
    const missing = pagesMissingFromSearch(
      [indexWith({ "0": `${first}#a` }), indexWith({ "0": `${second}#b` })],
      realDocsDir,
    );
    expect(rest.length).toBeGreaterThan(0);
    expect(missing).toEqual(rest);
  });
});
