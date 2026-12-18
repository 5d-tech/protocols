// Checks the pointer that sends an agent to the starter prompt.

import { describe, expect, test } from "bun:test";
import { setupPointer, withSetupPointer } from "./markdown.ts";

const page = "# FAQ\n\nShort answers.\n\n## The project\n";

describe("withSetupPointer", () => {
  test("adds the pointer under the title and description of a page", () => {
    expect(withSetupPointer(page, "faq.md")).toBe(
      `# FAQ\n\nShort answers.\n\n${setupPointer}\n\n## The project\n`,
    );
  });

  test("adds it to llms.txt and llms-full.txt, under the summary", () => {
    const index =
      "# Agent Protocols\n\nBuild agents.\n\n- [Welcome](/docs/index.md)\n";
    for (const file of ["llms.txt", "llms-full.txt"]) {
      expect(withSetupPointer(index, file)).toContain(
        `Build agents.\n\n${setupPointer}\n\n- [Welcome]`,
      );
    }
  });

  test("leaves getting-started.md alone, where it would point at itself", () => {
    expect(withSetupPointer(page, "getting-started.md")).toBe(page);
  });

  test("is one line that links to the Markdown copy of Getting started", () => {
    expect(setupPointer).not.toContain("\n");
    expect(setupPointer).toContain("](/docs/getting-started.md)");
  });
});
