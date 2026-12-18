// Covers `sidebar` (lib/pages.ts), which turns the meta.json files under
// content/pages into the Vocs sidebar.
//
// Everything is real: it reads the site's own content.
//
// Accepts: every folder group, at every level, has `collapsed: true`, so the
// sidebar starts closed. Vocs itself opens the group that holds the current
// page. Rejects: a page link carries no `collapsed`, since only groups fold.

import { describe, expect, test } from "bun:test";
import { sidebar } from "./pages.ts";

type Item = ReturnType<typeof sidebar>[number];

function groups(items: Item[]): Item[] {
  return items.flatMap((item) =>
    item.items ? [item, ...groups(item.items)] : [],
  );
}

function pageLinks(items: Item[]): Item[] {
  return items.flatMap((item) => (item.items ? pageLinks(item.items) : [item]));
}

describe("the sidebar", () => {
  test("has folder groups, nested ones included", () => {
    const all = groups(sidebar());
    expect(all.length).toBeGreaterThan(1);
    expect(all.some((group) => group.items?.some((item) => item.items))).toBe(
      true,
    );
  });

  test("starts with every folder group collapsed", () => {
    for (const group of groups(sidebar())) {
      expect({ text: group.text, collapsed: group.collapsed }).toEqual({
        text: group.text,
        collapsed: true,
      });
    }
  });

  test("leaves a page link without a collapsed flag", () => {
    const pages = pageLinks(sidebar());
    expect(pages.length).toBeGreaterThan(0);
    for (const page of pages) expect(page.collapsed).toBeUndefined();
  });
});
