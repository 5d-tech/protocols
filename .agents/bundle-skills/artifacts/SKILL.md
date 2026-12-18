---
name: artifacts
description: >-
  Saves things the person can keep (reports, plans, documents, images, data)
  as downloads in the chat, versioned and never overwritten, and remembers
  what was made across chats. Use when the person asks to save, export,
  download, print, keep or send something, when a task produces a document
  or file, or when they ask what you made for them before.
---

# Saving artifacts

## Where files go

- **`$FILES_ROOT/artifacts/`**: files made **for the person**. Each file
  becomes a session file of the chat, which the person can open and
  download. (`$ARTIFACTS_ROOT` is an old name for `$FILES_ROOT`; use it only
  when `$FILES_ROOT` is not set. The steps below say `$FILES_ROOT` for
  whichever of the two is set.)
- **`$STATE_ROOT/agent-artifacts/manifest.jsonl`**: your record of what you
  made, kept across chats.
- Drafts and working files: a temporary folder. Delete them when done.

## How to save

1. Write the finished file in a working folder. Make it right first.
2. Pick a name for the person: `trip-plan-saturday.md`, not `output.md`.
   Letters, digits, `-`, `_` and `.` only.
3. **Never overwrite.** If `$FILES_ROOT/artifacts/<name>` exists and is different,
   save as `<stem>-v2.<ext>`, then `-v3`, and so on. If it is identical, do
   not save again.
4. Copy the file into `$FILES_ROOT/artifacts/`. Never write under
   `$FILES_ROOT/uploads/`: those are the person's files.
5. Append one line to the manifest (create the folder if needed):
   ```json
   {"v":1,"file":"trip-plan-v2.md","name":"trip-plan.md","version":2,"kind":"document","title":"Your trip plan","createdAt":"<ISO time>","note":"moved lunch to noon"}
   ```
   `kind` is one of: report, document, image, audio, video, data, bundle,
   code, other.
6. Tell the person what you saved: the file name and the version. Attach
   it with `attach_file` when the harness has it. In a later turn, link it
   as `[trip-plan-v2.md](files:artifacts/trip-plan-v2.md)` (images:
   `![chart](files:artifacts/chart.png)`); a link works only to a file
   already published. Do not also paste the whole file into chat.

## Which channel

- A short result to read now: write it in the chat.
- A file to keep: save it as above.
- A file made inside a scene (a picture, PDF or sound the scene made): the scene
  calls `scene.saveFile(name, bytes)`. PNG, JPEG, MP4, MP3 or PDF only; the person
  confirms.

## Formats

Prefer formats that open everywhere and need no tools to write: Markdown
(`.md`), HTML (`.html`, self-contained), CSV, JSON, SVG. Make a PDF or zip
only when a tool for it is available in your environment; say so if it is
not, and offer Markdown or HTML instead.

## Remembering

When the person asks for "the plan from last time", read the manifest first,
then offer the latest version of that `name`.

Details: [format.md](format.md).
