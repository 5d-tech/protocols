// Keeps the builder's folder names out of the search index. Vocs names each
// search entry `<absolute path of the page>#<anchor>`, so the built index
// would carry the home folder and checkout name of whoever ran the build. The
// ids are only keys: the links come from the stored `href` of each entry. The
// file name's hash is still of the index before this rewrite.
//
// Also lists the pages that the index does not cover, so the export can fail.

import { join, sep } from "node:path";
import { pageFiles } from "./pages.ts";

/**
 * Makes one search id relative to `docsDir`, with POSIX separators and the
 * `#anchor` kept. An id that is not an absolute path under `docsDir` (such as
 * `nav:sidebar:/x`) comes back as it is.
 */
function relativeId(id: string, docsDir: string): string {
  const prefix = docsDir + sep;
  if (!id.startsWith(prefix)) return id;
  // The anchor starts at the first `#` after the docs folder: the folder's own
  // name may hold one.
  const rest = id.slice(prefix.length);
  const hash = rest.indexOf("#");
  const path = hash === -1 ? rest : rest.slice(0, hash);
  if (path === "") return id;
  const anchor = hash === -1 ? "" : rest.slice(hash);
  return path.split(sep).join("/") + anchor;
}

/**
 * Takes the text of a Vocs search index and returns it with every
 * `documentIds` value that is an absolute path under `docsDir` made relative
 * to `docsDir`. Everything else in the index is left as it is. Running it on
 * its own output changes nothing.
 */
export function relativeSearchIndex(json: string, docsDir: string): string {
  // SAFETY: Vocs writes this index as MiniSearch JSON, whose `documentIds`
  // maps a number to the id string. A file without it returns below.
  const index = JSON.parse(json) as { documentIds?: Record<string, string> };
  if (index.documentIds === undefined) return json;
  for (const [key, id] of Object.entries(index.documentIds)) {
    index.documentIds[key] = relativeId(id, docsDir);
  }
  return JSON.stringify(index);
}

/**
 * The page files under `docsDir`, as `content/pages/...` ids, that have no
 * entry in any of the rewritten index texts. With no index, that is every page.
 */
export function pagesMissingFromSearch(
  indexes: string[],
  docsDir: string,
): string[] {
  const indexed = new Set(
    indexes.flatMap((json) => {
      // SAFETY: the same MiniSearch JSON as in `relativeSearchIndex`.
      const index = JSON.parse(json) as {
        documentIds?: Record<string, string>;
      };
      return Object.values(index.documentIds ?? {}).map(
        (id) => id.split("#")[0],
      );
    }),
  );
  return pageFiles(join(docsDir, "content", "pages"))
    .map((file) => relativeId(file, docsDir))
    .filter((page) => !indexed.has(page));
}
