"use client";

// The "Copy starter prompt" button on Getting started. It copies the shared
// starter prompt (`lib/setup.ts`) with the origin of the page it is on, so
// the agents and docs links point at the site the reader is using.

import { useRef, useState } from "react";
import { starterPrompt } from "../lib/setup.ts";

/**
 * The origin that the Markdown copy of the page names, where no browser
 * origin exists. It is `publicOrigin` in `lib/site.ts`, which this file cannot
 * import: the browser bundle has no `node:path`.
 */
const markdownOrigin = "https://dev.app.agency";

/**
 * The path of Lucide's "brackets" icon, copied from `@iconify-json/lucide`.
 * A `~icons/lucide/...` import would work in the site build, but not where
 * Vocs and the tests load this file to read `markdown`.
 */
const bracketsPath =
  "M16 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1h-3m-8 0H5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h3";

/**
 * How Vocs writes this component into the page's `.md` copy and `llms-full.txt`:
 * the prompt itself, so a coding agent that reads the Markdown has it.
 */
export const markdown = {
  StarterPromptButton: () =>
    `\`\`\`text\n${starterPrompt({ origin: markdownOrigin })}\n\`\`\``,
};

/** Hides text from the eye but not from a screen reader. */
const visuallyHidden = {
  position: "absolute",
  width: 1,
  height: 1,
  margin: -1,
  padding: 0,
  overflow: "hidden",
  clip: "rect(0 0 0 0)",
  whiteSpace: "nowrap",
  border: 0,
} as const;

/** A card with a button that copies the starter prompt to the clipboard. */
export function StarterPromptButton() {
  const [label, setLabel] = useState("Copy starter prompt");
  const [open, setOpen] = useState(false);
  // The result for a screen reader: the button text changes, but is not announced.
  const [status, setStatus] = useState("");
  const reset = useRef<ReturnType<typeof setTimeout>>(undefined);

  async function copy() {
    const origin = window.location.origin;
    // A second click starts its own 2 s, and empties the region so the same
    // result is announced again.
    clearTimeout(reset.current);
    setStatus("");
    try {
      await navigator.clipboard.writeText(starterPrompt({ origin }));
      setLabel("Copied");
      setStatus("Copied");
    } catch {
      setLabel("Copy failed");
      setStatus("Copy failed");
    }
    reset.current = setTimeout(() => {
      setLabel("Copy starter prompt");
      setStatus("");
    }, 2000);
  }

  return (
    <div style={{ margin: "24px 0" }}>
      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 12,
          padding: 8,
          border: "1px solid var(--vocs-border-color-primary)",
          borderRadius: "var(--agency-radius-md)",
          background: "var(--agency-card)",
        }}
      >
        <button
          type="button"
          onClick={copy}
          style={{
            padding: "8px 16px",
            border: 0,
            borderRadius: "var(--agency-radius-md)",
            background: "var(--agency-foreground)",
            color: "var(--agency-background)",
            font: "inherit",
            fontWeight: 500,
            cursor: "pointer",
          }}
        >
          {label}
        </button>
        <span role="status" aria-live="polite" style={visuallyHidden}>
          {status}
        </span>
        <button
          type="button"
          onClick={() => setOpen(!open)}
          aria-label="View prompt"
          title="View prompt"
          aria-expanded={open}
          aria-controls="starter-prompt-panel"
          style={{
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            flex: "none",
            width: 36,
            height: 36,
            border: 0,
            borderRadius: "var(--agency-radius-md)",
            background: open ? "var(--agency-selected)" : "transparent",
            color: "var(--vocs-text-color-secondary)",
            cursor: "pointer",
          }}
        >
          <svg
            width="18"
            height="18"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
          >
            <path d={bracketsPath} />
          </svg>
        </button>
      </div>
      {open && (
        <pre
          id="starter-prompt-panel"
          style={{
            margin: "8px 0 0",
            padding: 16,
            maxHeight: 320,
            overflow: "auto",
            whiteSpace: "pre-wrap",
            fontFamily: "var(--vocs-font-family-mono)",
            fontSize: "0.8125em",
            color: "var(--vocs-text-color-primary)",
            border: "1px solid var(--vocs-border-color-primary)",
            borderRadius: "var(--agency-radius-md)",
            background: "var(--vocs-background-color-code-block)",
          }}
        >
          {starterPrompt({ origin: window.location.origin })}
        </pre>
      )}
    </div>
  );
}
