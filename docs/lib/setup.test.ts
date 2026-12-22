// Checks that the hand-kept copies of the setup steps agree with
// `setup.ts`, and that the starter prompt carries the setup facts.

import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { markdown } from "../components/StarterPromptButton.tsx";
import {
  AEX_INSTALL_COMMAND,
  AEX_MIN_VERSION,
  OWN_MODEL_DOCS_PATH,
  OWN_MODEL_LINE,
  SETUP_STEPS,
  starterPrompt,
} from "./setup.ts";
import { pagesDir, publicOrigin, repoDir } from "./site.ts";

/** The fenced code blocks of a Markdown file, as arrays of non-empty lines. */
function codeBlocks(markdown: string): string[][] {
  return [...markdown.matchAll(/```[a-z]*\n([\s\S]*?)```/g)].map((match) =>
    (match[1] ?? "").split("\n").filter((line) => line.trim() !== ""),
  );
}

/** The setup lists in a file: the code blocks that hold the install command. */
function setupLists(file: string): string[][] {
  const markdown = readFileSync(file, "utf8");
  return codeBlocks(markdown).filter((block) =>
    block.some((line) => line.startsWith("npm install --global")),
  );
}

const gettingStarted = join(pagesDir, "getting-started.mdx");
const installMd = join(repoDir, "INSTALL.md");
const skill = join(repoDir, ".agents", "skills", "build-agent", "SKILL.md");

describe("setup steps in hand-kept copies", () => {
  test("INSTALL.md has the setup steps, and its aex step installs the same package", () => {
    expect(setupLists(installMd)).toEqual([
      [...SETUP_STEPS],
      [AEX_INSTALL_COMMAND],
    ]);
  });

  test("the build-agent skill has no setup list that differs", () => {
    for (const list of setupLists(skill)) {
      expect(list).toEqual([...SETUP_STEPS]);
    }
  });

  test.each([
    gettingStarted,
    installMd,
    skill,
  ])("%s writes the install command as the source does", (file) => {
    for (const line of readFileSync(file, "utf8").split("\n")) {
      if (line.includes("npm install --global @5d-tech/")) {
        expect(line).toContain(AEX_INSTALL_COMMAND);
      }
    }
  });

  test("Getting started shows the starter prompt", () => {
    expect(readFileSync(gettingStarted, "utf8")).toContain(
      "\n<StarterPromptButton />\n",
    );
  });

  test("Getting started has the own-model line, linked to its docs section", () => {
    const page = readFileSync(gettingStarted, "utf8");
    expect(page).toContain(`](./${OWN_MODEL_DOCS_PATH})`);
    const text = page.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1");
    expect(text).toContain(OWN_MODEL_LINE);
  });
});

describe("starterPrompt", () => {
  const prompt = starterPrompt({ origin: "https://dev.example" });

  test("installs aex from npm and states the minimum version", () => {
    expect(AEX_MIN_VERSION).toBe("0.1.6");
    expect(prompt).toContain(`\`${AEX_INSTALL_COMMAND}\``);
    expect(prompt).toContain(`Version ${AEX_MIN_VERSION} or later`);
  });

  test("signs in unless the person uses their own model endpoint", () => {
    expect(prompt).toContain(
      "Run `aex login`, unless I want to use my own model endpoint.",
    );
  });

  test("builds its links on the origin and sends builders to the hosted docs", () => {
    expect(prompt).toContain("https://dev.example/agents");
    expect(prompt).toContain("https://dev.example/docs");
    expect(prompt).not.toContain("git clone");
  });

  test("the Markdown copy of Getting started holds the prompt for the public origin", () => {
    expect(markdown.StarterPromptButton()).toBe(
      `\`\`\`text\n${starterPrompt({ origin: publicOrigin })}\n\`\`\``,
    );
  });

  test("tells the agent to run aex scenes install on the build path only", () => {
    const [runPath = "", buildPath = ""] = prompt
      .split("If I want to run an agent:")[1]
      ?.split("If I want to build an agent:") ?? ["", ""];
    expect(runPath).toContain("aex run @handle/name --web");
    expect(runPath).not.toContain("aex scenes install");
    expect(runPath).not.toContain("Chromium");
    expect(buildPath).toContain("aex scenes install");
  });

  test("holds every setup command, with install before sign-in", () => {
    for (const step of SETUP_STEPS) expect(prompt).toContain(`\`${step}\``);
    // `aex skills install` is on the build path, after the shared setup.
    expect(prompt.indexOf(`\`${SETUP_STEPS[0]}\``)).toBeLessThan(
      prompt.indexOf(`\`${SETUP_STEPS[2]}\``),
    );
  });

  test("keeps the skill and Bun checks on the build path only", () => {
    const [setup = "", rest = ""] = prompt.split("If I want to run an agent:");
    expect(setup).not.toContain("aex skills install");
    expect(setup).not.toContain("bun --version");
    const build = rest.split("If I want to build an agent:")[1] ?? "";
    expect(build).toContain("aex skills install");
    expect(build).toContain("bun --version");
  });
});
