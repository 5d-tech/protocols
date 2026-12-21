// Writes out/, the static site that any web server can serve at /docs, from
// the Vocs build in dist/public. It adds what a static host cannot work out
// for itself: the Markdown copy of each page at the page's URL plus `.md`,
// and the spec files as they are in the repository.

import { cp, mkdir, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { dirname, join, relative } from "node:path";
import { markdownLinks, withSetupPointer } from "../lib/markdown.ts";
import {
  pagesMissingFromSearch,
  relativeSearchIndex,
} from "../lib/search-index.ts";
import { docsDir, pagesDir, specDirs, specFileUrl } from "../lib/site.ts";

const built = join(docsDir, "dist", "public");
const out = join(docsDir, "out");

await rm(out, { recursive: true, force: true });
await cp(built, out, { recursive: true });

// Vocs names each search entry after the absolute path of its page. The index
// is published, so it must not carry the builder's folders.
const searchIndexes: string[] = [];
for (const entry of await readdir(join(out, "assets"))) {
  if (!/^search-index-.*\.json$/.test(entry)) continue;
  const file = join(out, "assets", entry);
  const index = relativeSearchIndex(await readFile(file, "utf8"), docsDir);
  searchIndexes.push(index);
  await writeFile(file, index);
}
const unsearchable = pagesMissingFromSearch(searchIndexes, docsDir);
if (unsearchable.length > 0) {
  throw new Error(`Pages with no search entry: ${unsearchable.join(", ")}`);
}

// The hashes in the manifest are of the files before the links change below.
await rm(join(out, "markdown-manifest.json"), { force: true });

// Vocs writes each page's Markdown copy under assets/md and serves it at the
// page's URL from a server. The export has no server, so the copy also goes
// where that URL points. Its links are site paths without the base path.
const copies = join(out, "assets", "md");
for (const entry of await readdir(copies, {
  recursive: true,
  withFileTypes: true,
})) {
  if (!entry.isFile() || !entry.name.endsWith(".md")) continue;
  const source = join(entry.parentPath, entry.name);
  const markdown = withSetupPointer(
    markdownLinks(await readFile(source, "utf8")),
    relative(copies, source),
  );
  await writeFile(source, markdown);
  const target = join(out, relative(copies, source));
  await mkdir(dirname(target), { recursive: true });
  await writeFile(target, markdown);
}
for (const index of ["llms.txt", "llms-full.txt"]) {
  const file = join(out, index);
  await writeFile(
    file,
    withSetupPointer(markdownLinks(await readFile(file, "utf8")), index),
  );
}

// A Markdown copy names an image by its path among the pages. The HTML page
// uses the copy that the build put under assets/.
for (const entry of await readdir(pagesDir, {
  recursive: true,
  withFileTypes: true,
})) {
  if (!entry.isFile() || !/\.(png|jpe?g|gif|svg|webp)$/.test(entry.name)) {
    continue;
  }
  const source = join(entry.parentPath, entry.name);
  const target = join(out, relative(pagesDir, source));
  await mkdir(dirname(target), { recursive: true });
  await cp(source, target);
}

// The spec files keep their repository layout, so a relative link between
// two of them still resolves.
for (const [family, dir] of Object.entries(specDirs)) {
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    if (!entry.isFile()) continue;
    const target = join(out, specFileUrl(family, entry.name));
    await mkdir(dirname(target), { recursive: true });
    await cp(join(dir, entry.name), target);
  }
}

console.log(`Wrote ${relative(process.cwd(), out) || "."}`);
