# artifacts: folders and formats (v1)

## Folders

| Folder | Holds | Kept |
|---|---|---|
| `FILES_ROOT/artifacts/` | files made **for the person**. Each becomes a session file of the chat | per chat, as versions |
| `STATE_ROOT/agent-artifacts/` | `manifest.jsonl`: what was made | per user and saved agent, across chats |
| a temp folder | drafts and working files | delete when done |

A Pi agent with `files()` pulls and syncs both folders every turn. Another
agent runs `agrt files sync` after the turn, or
`agrt files publish <path>` to share one file at once, and emits a
`fileAdded` for each file it publishes.

`ARTIFACTS_ROOT` is a deprecated name for the same folder as `FILES_ROOT`.
Use it only when `FILES_ROOT` is not set. Outside an agent (neither is set),
there are no session files: say so, and keep the file in the working folder.

`FILES_ROOT/uploads/` holds the person's uploads. Read them; never write
there.

## Referring to a file

Write `files:` and the path, each segment percent-encoded:
`[Trip plan](files:artifacts/trip-plan-v2.md)`, or `![chart](files:artifacts/chart.png)`
to show an image. Never `files://`. A reference resolves to the last
version published **before** the message that holds it, so link a file only
once it is published (`attach_file` attaches one now).

## manifest.jsonl

One JSON object per line, appended, never rewritten:

```json
{"v":1,"file":"trip-plan-v2.md","name":"trip-plan.md","version":2,"kind":"document","title":"Your trip plan","createdAt":"2026-10-25T21:46:47Z","note":"moved lunch to noon"}
```

| Field | Meaning |
|---|---|
| `v` | format version (1) |
| `file` | the file name in `artifacts/` (with `-vN` from version 2) |
| `name` | the logical name; all versions share it |
| `version` | 1, 2, 3 … per `name` |
| `kind` | `report`, `document`, `image`, `audio`, `video`, `data`, `bundle`, `code`, `other` |
| `title` | the human title |
| `createdAt` | ISO time |
| `note` | optional: what changed in this version |

Append with a single write of one complete line, so a half-written line never
appears. Other skills and agents may read this file.

## Naming

Letters, digits, `.`, `_`, `-`; at most 80 characters before the extension.
Spaces become `-`. Name for the person and the content
(`spending-by-month-2026.csv`).

## Size

Artifacts count against storage. Keep each file as small as it can be;
avoid saving large intermediate files.
