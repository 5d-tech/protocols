# The agent file format

**Status:** v1 (current). **Container:** deterministic zip. **Signature:** none yet (see §7).

An **agent file** (extension `.axe`) is a portable, distributable AI agent: a single
file containing the agent's manifest, the program that serves it, and its assets,
plus a lockfile.
The files it contains, once extracted, are the agent's **bundle**, and the directory
they are extracted into is the **bundle root**. The container is a zip with strict
determinism rules so that the same source directory always produces byte-identical
output, and so that a client can fetch only the trailing kilobytes of a remote agent
file to render a "preview before install" card without downloading the whole
archive.

Agent files are **unsigned** today. Integrity is a checksum check against the
lockfile, not cryptographic tamper-evidence; publisher-identity signing is a separate
future project (see §7). This document specifies the byte-level format. The
keywords **MUST**, **MUST NOT**, **SHOULD**, **SHOULD NOT**, and **MAY** have their
RFC 2119 meanings. A note marked **Implementation status** is informative: it says
where a reference implementation does not yet do what the normative text requires.

## 1. Goals

1. **Reproducible.** Two packs of the same source MUST produce byte-identical output,
   whichever conforming encoder, runtime, operating system, or CPU packed them. This
   keeps content-addressing stable and is a prerequisite for the future signing
   project (which will sign the raw bytes). Every byte of the container is therefore
   specified, including the compressed data (§3.3, §3.5).
2. **Random-access.** A client MUST be able to read `agent.json` and `ai.lock.json` from a
   remote agent file using a small number of HTTP `Range` requests against the trailing
   bytes of the file, without downloading any other entries.
3. **Integrity-checkable.** Every file's SHA-256 and length is pinned in `ai.lock.json`,
   so a checker can detect corruption, additions, and removals **relative to the
   lockfile**. This is NOT tamper-evidence: an attacker who rewrites a file can also
   rewrite its lockfile entry. Authenticated tamper-evidence awaits signing (§7).
4. **Plain.** A vanilla `unzip` MUST be able to list and extract entries. No custom
   framing, no proprietary headers.

## 2. File extension and media type

- Extension: `.axe`
- Suggested media type: `application/vnd.axe+zip` (not registered)

The extension and the media type are identifiers; this document calls the file an
"agent file" whatever its extension.

The extension is container-agnostic; future major versions MAY change the container
without changing the extension, but they MUST bump `manifestVersion` (see §6).

## 3. Container — deterministic zip

The container is a PKZIP archive (APPNOTE.TXT 6.3.x) restricted to a deterministic
subset. The production encoder is `packages/axe-protocol/src/bundle/pack.ts` in
[5d-tech/packages](https://github.com/5d-tech/packages) (paths under `packages/`
in this document are in that repository); a reference
decoder is `packages/axe-protocol/src/unpack.ts`. `axe/specs/reference-encoder.py` is a second,
independent encoder written from this section alone; the two must agree on the
vectors in §3.8.

### 3.1 Layout

```
+-----------------------------------------------+
| Local File Header   (entry 0)                 |
| File data           (deflate stream, entry 0) |
| Local File Header   (entry 1)                 |
| File data           (deflate stream, entry 1) |
| ...                                           |
| Central Directory   (one record per entry)    |
| End of Central Directory Record (EOCD, 22 B)  |
+-----------------------------------------------+
```

No data descriptors. No archive prefix. No archive comment. No encryption. ZIP64
structures appear **only when required** (see §3.7); the diagram gains a ZIP64 EOCD
record + locator between the central directory and the EOCD in that case.

### 3.2 Entry order

Entries MUST be written in **bytewise ascending order of path** (UTF-8 byte
comparison). Both the local file header sequence and the central directory MUST use
the same order.

> **Implementation status.** The TypeScript encoder (`sortByPath` in
> `packages/axe-protocol/src/lock/walker.ts`) compares UTF-16 code units, not UTF-8 bytes.
> The two orders differ only when one path has a code point above U+FFFF and
> another has a code point from U+E000 to U+FFFF at the same position. For such a
> source the TypeScript encoder does not conform to this section (or to §6.2), and
> `axe/specs/reference-encoder.py` gives different bytes. Every other source sorts
> the same under both orders.

### 3.3 Per-entry rules

Every entry MUST have all of:

| Field                       | Value                                                |
|-----------------------------|------------------------------------------------------|
| Local file header signature | `0x04034b50`                                         |
| Central dir header signature| `0x02014b50`                                         |
| Version needed to extract   | `20` (2.0), or `45` (4.5) when the entry carries a ZIP64 extra field (§3.7) |
| Version made by             | `0x031e` (Unix, zip 3.0) — central directory only    |
| General-purpose bit flag    | `0x0800` (UTF-8 path bit, bit 11) — all other bits 0 |
| Compression method          | `8` (Deflate)                                        |
| Last-mod file time          | `0x0000` (00:00:00)                                  |
| Last-mod file date          | `0x0021` (1980-01-01)                                |
| CRC-32                      | CRC-32 of the **uncompressed** bytes (poly 0xEDB88320) |
| Compressed size             | exact byte length of the deflate stream              |
| Uncompressed size           | exact byte length of the original file               |
| Filename length             | UTF-8 byte length of the path                        |
| Extra field length          | `0`, unless a ZIP64 extra field is required (§3.7)   |
| File comment length         | `0` (central directory only)                         |
| Disk number start           | `0` (central directory only)                         |
| Internal file attributes    | `0` (central directory only)                         |
| External file attributes    | `(0o644 << 16)` = `0x01a40000` for files, `(0o755 << 16)` = `0x01ed0000` for executables (CD only; see **Modes**) |
| Local header offset         | byte offset of the local header (CD only)            |

**Filename:** UTF-8, forward slashes (`/`), no leading slash, no trailing slash, no
`.` or `..` segments, no NUL bytes. Directory entries (paths ending in `/`) MUST NOT
appear; directories are implied by the paths of the files inside them.

**Modes:** The high 16 bits of the external attributes carry a Unix mode with NO
file-type bits. Exactly two values are ever emitted: `0o644` for a regular file and
`0o755` for a file whose source had any execute bit (`0o111`). The executable bit is
the only file metadata the container preserves — git tracks it and nothing else —
so a vendored binary or script runs after extraction without a `chmod` step.
Decoders also accept the S_IFREG-tagged forms other zip tools write for the same
modes, `0o100644 << 16` = `0x81a40000` and `0o100755 << 16` = `0x81ed0000`, and
reject every other type or permission class (§3.6). Symlinks (`S_IFLNK`) stay
rejected. The mode is not part of the lockfile (§6) and so not part of the
integrity check; it is no more tamper-evident than anything else without signing.

**Compression:** Always Deflate (method `8`), and always the **canonical stream**
defined here. Deflate is not a function: many different streams inflate to the same
data, and which one an encoder emits depends on its match finder, its hash function,
and its block-splitting heuristics. "Deflate at level 6" therefore does not determine
the bytes, so this format names one stream:

> The canonical stream for an entry is the output of **reference zlib**
> (`madler/zlib`, 1.2.11 or later) compressing the entry's whole uncompressed content
> in a single `deflate` run ending in `Z_FINISH`, initialized with
> `deflateInit2(level = 6, method = Z_DEFLATED, windowBits = -15, memLevel = 8,
> strategy = Z_DEFAULT_STRATEGY)` and no preset dictionary.

`windowBits = -15` selects a raw stream (no zlib or gzip wrapper) with a 32 KiB
window. The whole entry is one run: an encoder MUST NOT flush (`Z_SYNC_FLUSH`,
`Z_FULL_FLUSH`) partway, because a flush changes the stream. How the input is fed to
`deflate` (one buffer or many) does not change the output, so a streaming encoder
conforms as long as it never flushes. An empty entry gives the 2-byte stream `03 00`.

An encoder MUST emit exactly this stream. In practice that means linking reference
zlib or a faithful port of it, and NOT using whatever "zlib" a platform exposes:

| Implementation | Emits the canonical stream? |
|---|---|
| reference zlib (C), and bindings that link it unmodified (for example Python's `zlib` module on most systems) | yes |
| `pako` (JavaScript port of reference zlib) | yes; this is what the production encoder uses |
| `node:zlib` under Node.js (Chromium's zlib fork) | **no** |
| `node:zlib` under Bun | **no** |
| zlib-ng, libdeflate, miniz, `fflate`, Go's `compress/flate`, the browser `CompressionStream` | **no**, or not guaranteed |

The "no" rows are all valid deflate encoders, and their output inflates correctly;
they are simply different streams. Node.js and Bun are listed because they are the
reference implementation's runtimes, and the same source packs to different bytes
under each (for the 64 KiB vector of §3.8: 3,722 bytes under Node 24, 3,478 under
Bun 1.3, against the canonical 3,181). Whether any
other implementation conforms is decided by §3.8, not by its name or level setting.

The production encoder keeps this in one module,
`packages/axe-protocol/src/bundle/deflate.ts`; nothing else in the packer may call a
deflate routine. The canonical stream is a requirement on **encoders only**. A
decoder MUST accept any valid deflate stream (§3.6): agent files packed before this
rule carry a runtime-specific stream and remain valid, and published bytes are
immutable.

**Why `1980-01-01 00:00:00`?** Reproducibility (§3.5) requires it. Real mtimes would leak host
state. The MS-DOS date encoding inside zip cannot represent dates before 1980-01-01
(7 bits year-from-1980, 4 bits month, 5 bits day) — `0x0021 0x0000` is the smallest
legal value.

### 3.4 End of Central Directory record

Exactly 22 bytes, immediately after the last central directory entry. No comment.

| Offset | Size | Field                              | Value                    |
|--------|------|------------------------------------|--------------------------|
| 0      | 4    | Signature                          | `0x06054b50`             |
| 4      | 2    | Disk number                        | `0`                      |
| 6      | 2    | Disk where central directory starts| `0`                      |
| 8      | 2    | Entries on this disk               | total entry count        |
| 10     | 2    | Total entries                      | total entry count        |
| 12     | 4    | Central directory size             | size in bytes            |
| 16     | 4    | Central directory offset           | offset from start of file|
| 20     | 2    | Comment length                     | `0`                      |

### 3.5 Reproducibility contract

Given the same source directory, two pack operations MUST produce byte-identical
output. "Same" has no qualifier: not the same machine, runtime, runtime version,
operating system, or CPU architecture. The archive's SHA-256 is a function of the
source alone.

Everything in the container is fixed by this section to make that true: entry order
(§3.2), every header field including the timestamp (§3.3), the two file modes (§3.3),
the absence of extra fields, comments, and data descriptors (§3.1), ZIP64 structures
only when required (§3.7), the lockfile's serialization (§6.2), and the compressed
data itself (the canonical stream, §3.3). The compressed data is the part an
implementer is most likely to get wrong, because a platform's deflate "at level 6"
looks deterministic and is, but only against itself.

How the contract is enforced:

- `packages/axe-protocol/src/bundle/deflate.test.ts` pins the canonical stream to the
  deflate vectors of §3.8, which were produced by reference zlib.
- `packages/axe-protocol/src/bundle/pack.test.ts` pins the two archive vectors of §3.8
  and the agent file vector of §6.3, which `axe/specs/reference-encoder.py`
  produces independently. The compression vector
  is the one that fails if the packer stops using the canonical encoder.
- [`cli/scripts/smoke-node.ts`](https://github.com/5d-tech/packages/blob/main/cli/scripts/smoke-node.ts) in 5d-tech/packages packs one directory
  under Node.js and under Bun and requires the two archives to be byte-identical.
- [`cli/tests/pack-check.test.ts`](https://github.com/5d-tech/packages/blob/main/cli/tests/pack-check.test.ts) in 5d-tech/packages checks that repeated packs agree.

**What is outside the contract.** The archive hash identifies packed bytes, not
source. An agent file packed before the canonical stream was specified has a
different hash from a re-pack of the same source today; both are valid, and
neither is rewritten. Code that needs to know whether two agent files carry the
same *content* MUST compare lockfiles (§6), whose per-file
SHA-256 values cover the uncompressed bytes and never depended on the compressor.

### 3.6 Decoder requirements

A conforming decoder MUST:

- Locate the EOCD by scanning backward from end-of-file for the `0x06054b50`
  signature. The scan window is the last `22 + 0xffff` bytes, so that the EOCD is
  found even when an archive comment follows it (a conforming encoder writes no
  comment, but an agent file round-tripped through other tools can have one). Finding
  the EOCD is not acceptance: a checker rejects an archive whose comment is not
  empty (§8).
- On encountering the ZIP64 sentinels (`0xffffffff` size/offset fields, `0xffff`
  entry counts), resolve the real values through the ZIP64 EOCD locator/record and
  per-entry ZIP64 extra fields (§3.7). Reject sentinels with no corresponding ZIP64
  structure, and reject multi-disk archives (non-zero disk fields).
- Reject general-purpose bit 0 (encryption) and bit 3 (data descriptors).
- Reject any compression method other than `8` (Deflate). Method `0` (Stored) MAY be
  accepted by lenient decoders for forward compatibility, but the canonical encoder
  never emits it.
- Accept **any** valid deflate stream. The canonical stream (§3.3) binds encoders
  only; a decoder MUST NOT reject an entry because its compressed bytes are not the
  canonical ones, and MUST NOT re-compress to compare. Integrity is the lockfile's
  SHA-256 over the uncompressed bytes (§8).
- Reject directory entries (paths ending `/`).
- Reject filenames that are not valid UTF-8, are absolute, contain NUL, or contain
  `.`/`..` segments.
- Read the Unix mode from the high 16 bits of the external attributes. Accept a
  file-type field of `0` or `S_IFREG` (`0o100000`) with permission bits of exactly
  `0o644` or `0o755` (§3.3); reject `S_IFLNK` (symlinks) and every other type or
  permission class, including setuid/setgid/sticky bits. Apply the mode on extract
  (`chmod` / `set_permissions` on Unix).
- Verify uncompressed size after inflation matches the central directory.

Decoders SHOULD additionally verify CRC-32 after inflation. The verification step in
§7 hashes the uncompressed bytes with SHA-256, which subsumes CRC-32 in practice.

### 3.7 ZIP64 (conditional)

Large agent files (vendored dependencies) can exceed the 32-bit zip limits: entry counts
past 65534 and sizes/offsets past 4 GiB − 1. Encoders MUST emit ZIP64 structures in
exactly these cases — and MUST NOT emit them otherwise, because gratuitous ZIP64
would change the bytes of existing small agent files and break the reproducibility
contract (§3.5) that content addressing depends on.

- **Per-entry (local header):** when an entry's compressed or uncompressed size is
  ≥ `0xFFFFFFFF`, both 32-bit size fields are set to `0xFFFFFFFF` and a ZIP64 extra
  field (header ID `0x0001`) carrying `uncompressed size, compressed size` (two
  u64s, that order) is appended. Version-needed becomes `45`.
- **Per-entry (central directory):** each of uncompressed size, compressed size, and
  local header offset that is ≥ `0xFFFFFFFF` is set to `0xFFFFFFFF`, and the ZIP64
  extra field carries the overflowed values only, in that fixed order.
- **End of directory:** when the entry count is ≥ `0xFFFF` or the central directory's
  size or offset is ≥ `0xFFFFFFFF`, a ZIP64 EOCD record (56 bytes, signature
  `0x06064b50`, version made-by/needed `45`, all disk fields `0`) followed by a ZIP64
  EOCD locator (20 bytes, signature `0x07064b50`, disk `0`, total disks `1`) is
  written immediately before the EOCD, and the overflowed EOCD fields are set to
  their sentinels. EOCD fields that still fit keep their real values.

Multi-disk archives remain forbidden. Decoders MUST reject u64 values above
2^53 − 1 (not representable as a JS integer).

### 3.8 Test vectors

An encoder conforms when it reproduces every value below. The deflate vectors were
generated by reference zlib 1.2.12 (through Python's `zlib` module, with the
parameters of §3.3); the two archive vectors by `axe/specs/reference-encoder.py`.

**Deflate vectors** (input → canonical stream):

| Input | Input bytes | Stream bytes | SHA-256 of the stream |
|---|---:|---:|---|
| empty | 0 | 2 | `9b4fb24edd6d1d8830e272398263cdbf026b97392cc35387b991dc0248a628f9` |
| ASCII `hi` | 2 | 4 | `1092e77d0e5e37916ff223f3a89c834d4719dda04bbe2b2c927778eb463dee0a` |
| ASCII `SYSTEM.md content ` repeated 40 times, then `x` repeated 300 times | 1,020 | 32 | `c8153f11c109dd8c4863f74f6e8922a0513c9062a45a77c7a77180bafa311a79` |
| 65,536 bytes where byte `i` is `((i × 2654435761) mod 2³²) >> 24` | 65,536 | 3,181 | `30afca2f1dba8a2d8ca4ce38a9a12205a8022568de9b139e43b0be85fc0b171c` |
| the 20,000 lines `line <i>: the quick brown fox jumps over the lazy dog\n` for `i` = 0…19999 | 1,108,890 | 51,337 | `1f56ea2cf625a754ff0fd9b977e99170d7896e6ddacfc07dfddd7d021dd7bcf4` |

The three short streams in full, as hex: `0300`; `cbc80400`;
`0b8e0c0e71f5d5cb4d5148cecf2b49cd2b51081e15191519b22215a380680000`.

The two short inputs compress identically under most encoders, so they prove little
on their own. The last three are the discriminating ones. Measured stream lengths for
them, against the canonical 32 / 3,181 / 51,337: `node:zlib` under Node.js 24 gives
32 / 3,722 / 52,234, `node:zlib` under Bun 1.3 gives 34 / 3,478 / 52,221, and
`fflate` 0.8 gives 31 / 3,453 / 51,574.

**Archive vector 1: framing.** Four entries, given here in an arbitrary order (the
encoder sorts them, §3.2):

| Path | Content | Executable |
|---|---|---|
| `skills/empty.md` | empty | no |
| `bin/run.sh` | `#!/bin/sh\nexec echo vector\n` | yes |
| `agent.json` | `{\n  "name": "vector",\n  "version": "0.1.0",\n  "manifestVersion": 1,\n  "entrypoint": "bin/run.sh"\n}\n` | no |
| `SOUL.md` | `# Soul\n\nBe brief.\n` | no |

The archive is **541 bytes** with SHA-256
`f3ef5c34e3cc5f59dfaf0c9987efd8587a300e1aeae9fd20597a6b99a60d7e44`. It exercises the
entry order, both modes, an empty entry, and every header field, but its entries are
too small to tell deflate implementations apart: an encoder that frames correctly
and compresses with the wrong deflate still reproduces it.

**Archive vector 2: compression.** Three entries, reusing inputs defined above:

| Path | Content | Executable |
|---|---|---|
| `docs/lines.txt` | the 1,108,890-byte numbered-lines input of the deflate vectors | no |
| `data/noise.bin` | the 65,536-byte pseudo-noise input of the deflate vectors | no |
| `agent.json` | the same `agent.json` as in vector 1 | no |

The archive is **54,924 bytes** with SHA-256
`21eacf0ce69e0c282c134ada8732289297fdfbfda77d114bb00704a2312892ae`. This is the
vector that proves an encoder writes the canonical stream *into the archive*, not
merely that it has a conforming deflate routine somewhere: it fails for a packer that
frames correctly but compresses with a platform's zlib.

Neither vector has an `ai.lock.json`, so both are container vectors, not valid
agent files. §6.3 adds the lockfile to archive vector 1 and gives the vector for a
complete agent file.

## 4. Reserved files

Three filenames at the bundle root are reserved:

| Path                  | Purpose                                                | Generated by |
|-----------------------|--------------------------------------------------------|--------------|
| `agent.json`          | Manifest. Hand-authored. The single source of truth.   | author       |
| `ai.lock.json`        | Lockfile. SHA-256 + size of every other file.          | `pack`       |
| `SIGNATURE.sigstore`  | Reserved for the future signing project (§7). Unused today. | — |

An agent file MUST contain `agent.json` and `ai.lock.json`. `SIGNATURE.sigstore` is
reserved but no agent file carries one today; a checker ignores it if present.

Every other file is the author's: an ordinary bundle file, declared in the lockfile
like any other. A host MUST NOT use any of them to decide how to start or authorize
the agent; the manifest alone does that.

`ai.lock.json` and `SIGNATURE.sigstore` MUST NOT appear in the lockfile's `files`
array. They are excluded from the walker (see `EXCLUDED_FROM_LOCK` in
`packages/axe-protocol/src/layout.ts`) — the signature name stays reserved so an agent
file that ships one (once signing exists) isn't treated as an undeclared stowaway.

## 5. `agent.json` — manifest

UTF-8 JSON. All keys are camelCase. The canonical shape is the zod
`AgentManifestSchema` in `packages/axe-protocol/src/manifest.ts`; a complete reference
manifest lives at `axe/specs/reference-agent.json`.

`agent.json` is an **environment declaration**: identity, presentation, what the
host provides at run time, how the process starts, what wire protocol it
speaks, what the guest image must supply, and metadata. It does NOT configure the
agent's own program, which reads its own files from the bundle.

The minimum required keys are:

```json
{
  "name": "agent-name",
  "version": "0.1.0",
  "manifestVersion": 1,
  "entrypoint": "bun dist/agent.js"
}
```

- `name` (string, required) — the agent's name. Used as the default output
  filename (`<name>.axe`) and as the canonical identifier (the `name` half of an
  `@owner/name` reference). It MUST match this grammar (ABNF, RFC 5234):

  ```abnf
  agent-name = name-start *99name-char   ; 1 to 100 characters
  name-start = ALPHA / DIGIT / "_" / "-"
  name-char  = ALPHA / DIGIT / "." / "_" / "-"
  ```

  So a name has no whitespace, never starts with `.`, and can never be `.` or
  `..`. Names are case-sensitive and are not normalized. The reference check is
  `invalidAgentNameReason` in `packages/axe-protocol/src/refs/agentName.ts`.
- `version` (string, required) — the agent's version. MUST be SemVer 2.0.0. A
  producer (a packer or a publish validator) MUST refuse any other value
  (`MANIFEST_VERSION_NOT_SEMVER`, §8). A consumer SHOULD accept a stored manifest
  whose `version` is not SemVer, because manifests stored before this rule exist
  (the reference parser `parseManifest` accepts it).
- `manifestVersion` (integer, required) — schema version of `agent.json`. The
  current value is `1`. Decoders MUST reject unknown values.

Unknown keys are handled by the rule in §5.6.

### 5.1 Field reference

- `displayName` (string, optional) — presentation title, 1 to 80 characters after
  trim. `name` stays the addressable slug.
- `about` (object, optional):
  - `summary` (string, required when `about` is present) — human-facing
    one-liner of at most 140 Unicode code points after trim. Trim removes
    the ECMA-262 WhiteSpace and LineTerminator code points, as ECMAScript
    `String.prototype.trim()` does; U+0085 (NEL) is not among them and counts
    as a character. Code points, not
    UTF-8 bytes, UTF-16 units or graphemes: `🙂` counts as one, and `é` written
    as `e` plus a combining accent counts as two. A producer MUST NOT write a
    longer one, and a host MUST reject it when a new manifest is published or
    edited (`ABOUT_SUMMARY_TOO_LONG`, §8).
    A host MUST keep loading and showing a stored manifest whose summary is
    longer, because manifests stored before this rule exist; the reference
    parser `parseManifest` accepts it, like a non-SemVer `version`. See
    `about-summary-vectors.json`.
  - `description` (string, optional) — longer instructions for the user; no length cap.
- `visuals` (object, optional) — presentation hints. A host MAY ignore any of
  them. A color is CSS hex (`#rgb`, `#rgba`, `#rrggbb`, or `#rrggbbaa`) or CSS
  `rgb(r, g, b)` / `rgba(r, g, b, a)` with integer channels and an alpha from 0 to 1.
  - `creatorColor` (color) — the one color the creator picked. A host MAY derive
    any other colors it needs from it.

  **Removed keys.** Earlier manifests could also carry `agentTextColor`,
  `agentChatBubbleColor`, `agentBackgroundColor` and `coverSeed`. A consumer
  ignores them (§5.6), so published agent files keep parsing; `aex check` and
  `aex pack` warn about them, and `aex pack` writes the manifest without them.
  - `icon` (string) — the agent's icon. Either an absolute `https:` (or `http:`)
    URL, or a **local** reference: a path relative to the bundle root, with an
    optional leading `./`, that follows the filename rules of §3.3 and names a
    file the agent file ships. A packer MUST refuse an agent file whose local
    `icon` names a file it does not ship.

    > **Implementation status.** The reference schema also accepts a local
    > reference with a leading `/` or `../`; `aex pack` then fails, because no
    > shipped file has that path.
- `repo` (string, optional) — where the agent's source code is, for people who
  want to read, audit or build it. An absolute `https:` URL of at most 2,048
  characters (UTF-16 code units, as written), with no user name or password,
  and with no whitespace or control characters (U+0000 to U+0020 and U+007F).
  It MAY name a folder or a branch inside a repository, for example
  `https://github.com/5d-tech/agents/tree/main/croaker`. A producer
  MUST refuse any other value. A reader keeps the value as written and does
  not normalize it. It is optional: a manifest without `repo` is complete, for
  example for an agent whose source is not public. A producer MUST NOT require
  it, and a host MUST NOT refuse to publish or launch an agent because it has
  none. It is presentation only:
  - A host MAY show it as a link. A host MUST NOT fetch, clone or build it to
    run the agent: the agent file is what runs.
  - Nothing checks that the URL holds this agent's source, and the author can
    write any URL. A host MUST NOT present it as verified provenance.
- `documentation` (string, optional) — where the agent's documentation is, for
  people who want to learn how to use it. The rules of `repo` apply: an
  absolute `https:` URL of at most 2,048 characters, with no user name or
  password and no whitespace or control characters. A producer MUST refuse any
  other value, and a reader keeps the value as written. It is optional, and it
  is presentation only: a host MAY show it as a link, and MUST NOT fetch it to
  run the agent.
- `files` (array of strings, optional, max 256) — the ordered allowlist of what
  `pack` ships. ABSENT means every file under the source directory, as before
  the key existed. Each entry is a path or glob relative to the bundle root,
  optionally negated with a leading `!`; it MUST be non-empty and MUST NOT
  start with `/`, contain a `..` segment, a backslash, or a NUL byte. The
  schema validates the strings only; `pack` applies them. Matching is npm's,
  not gitignore's:
  - a pattern is matched against the whole root-relative path; `**` crosses
    directories; a pattern without a slash matches only at the root (`*.md`
    does not match `docs/a.md`);
  - a pattern with no glob characters that names an existing directory means
    `<dir>/**`; a leading `./` and a trailing `/` carry no meaning;
  - `{a,b}` groups may nest, to at most 64 levels. A pattern that nests `{`
    deeper than that, or is malformed in another way (an unterminated `[` or
    `{`, a trailing `\`, an inverted range), matches no path and is not an
    error;
  - patterns apply in order and the LAST match wins; a file no pattern matches
    is excluded;
  - `agent.json` always ships; `ai.lock.json` is generated. An empty list
    ships only `agent.json`, and `pack` warns.
  - `pack` refuses an allowlist that drops a file the manifest references and
    that exists on disk: a local `visuals.icon` and a `schedule.promptPath`.
    The error names the path and the `files` key.
  - A symlink fails `pack` only when the allowlist includes it; an excluded
    symlink is never followed. `node_modules/` and `.git/` are never read.
  - `pack` prints what the allowlist kept and dropped, grouped by top-level
    entry with the deciding pattern; `--verbose` lists every path.

  A narrow, directory-shaped list is the recommended form; anything added
  under `dist/` or `.agents/` ships without an edit:

  ```json
  { "files": ["dist/**", ".agents/**"] }
  ```

  The broad opt-out idiom ships everything except a named tree:

  ```json
  { "files": ["**", "!.claude/**"] }
  ```
- `runtime` (object, optional) — what the host provides at run time. Every
  grant list is a REQUEST that the owner who launches the agent consents to, never
  a ceiling: the owner MAY grant less or more ([RuntimeMCP.md](RuntimeMCP.md)).
  - `model` (object, optional) — the agent's model needs. Optional and additive;
    omitting it keeps the host's default-model behavior with no required
    capabilities. It takes one of two forms:
    - **Single form** — one text model: `{ "recommended"?, "capabilities"? }`.
      The object is the single form when it has a `recommended` or
      `capabilities` key, or is empty. It is equivalent to the alias form
      `{ "default": { ...the same keys } }`, and parsers normalize it to that.
      An object-valued key next to `recommended`/`capabilities` is an error
      (the two forms cannot mix). Other unknown keys follow §5.6.
    - **Alias form** — an object of named model slots, `{ "<alias>": slot }`.
      An agent sends the alias name as the `model` of a request to the
      host's model broker ([ModelBroker.md](ModelBroker.md)), which serves the
      model the launch pinned for that alias. Rules:
      - Alias names match `^[a-z][a-z0-9_-]{0,31}$` (so an alias never
        contains `/` and cannot be confused with a model id). `recommended`
        and `capabilities` are reserved and cannot be alias names.
      - At most 8 aliases.
      - The alias `default`, when present, MUST have type `llm`. It is the
        model the agent gets when it names no alias. An agent that needs no
        text model may omit it.
    - A slot (alias form) has the keys below. Unknown slot keys follow §5.6: a
      producer MUST reject them, so a typing mistake fails at publish, and a
      runtime MUST ignore them and keep the keys it knows. The known keys:
      - `type` (`"llm" | "systemone" | "image" | "speech"`, default `"llm"`) —
        `llm` is a text model (chat completions); `systemone` is a
        typed-decision model that returns calibrated answers to typed
        questions instead of text; `image` is a model that makes images from
        a text prompt ([ModelBroker.md](ModelBroker.md#image-routes));
        `speech` is a model that speaks a text
        ([ModelBroker.md](ModelBroker.md#the-speech-route)). A host that
        serves no model of a slot's type treats the slot as unsatisfiable.
      - `recommended` (array of strings, optional, max 8, deduped in order) —
        model ids the author would prefer the host serve, most preferred
        first. A SUGGESTION only: a host SHOULD serve the first entry that
        satisfies the required `capabilities` and that it serves for the
        launching user. An id the host does not know cannot be verified, so it
        is skipped when capabilities are required. A slot takes a list only;
        the one-string form is legacy (§5.5).
      - `capabilities` (array, default `[]`) — REQUIRED capabilities. The vocabulary
        depends on the type: `llm` takes `"tool_use" | "vision" |
        "long_context" | "audio_input" | "file_input"` (`audio_input` accepts
        `input_audio` message parts; `file_input` accepts `file` message
        parts); `systemone` takes `"vision" | "audio_input" | "video_input" |
        "file_input"` ([media in state](ModelBroker.md#media-in-state));
        `image` takes `"edit"`, a
        model that also takes input images and changes them; `speech` takes
        `"instructions"`, a model that takes a style prompt in plain
        language, and `"timestamps"`, a model that can return the time of
        each word with the audio. The host MUST serve a model that provides
        every one, or treat the slot as unsatisfiable.
      - `languages` (array of strings, default `[]`, max 16, deduped in
        order; `speech` slots only) — REQUIRED languages. The limit of 16
        is on the entries as written, before duplicates are removed, so a
        list of 17 entries is not valid even when some repeat. Each entry is a
        BCP 47 language tag of the form language, optional script, optional
        region, in canonical case
        (`^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$`): `en`,
        `pt-BR`, `zh-Hant`, `zh-Hant-TW`, `es-419`. Variants and extensions
        are not valid. The host MUST serve a model that speaks every entry,
        or treat the slot as unsatisfiable:
        - An entry is met by a language of the model that equals it, or
          that begins with it followed by `-`, compared without case
          (RFC 4647 basic filtering). So `en` is met by `en-GB`. `pt-BR` is
          met by `pt-BR` and not by `pt`: a host that knows only `pt` for a
          model cannot show that it speaks Brazilian Portuguese.
        - A model whose languages the host does not know meets no entry.
        - When a model's language depends on the voice, the model speaks
          the languages of all its voices.

        `languages` on a slot of another type is an error for a producer. A
        consumer ignores it, like any slot key it does not know (§5.6).
      - `optional` (boolean, default `false`) — a required slot that no model
        can satisfy fails the launch; an optional one is left out instead, and
        requests naming it are refused. A host's publish validator MAY also
        refuse a manifest whose required slot no model it serves can satisfy,
        and SHOULD name the alias when it does; it SHOULD NOT refuse a manifest
        only because an optional slot cannot be satisfied.
      - `description` (string, optional, 1–200 characters after trim) — what
        the agent uses the alias for, in plain text. Presentation and
        guidance only: a host MAY show it to the owner at launch, and exposes
        it in `rt://info` `config.models` ([RuntimeMCP.md](RuntimeMCP.md)); a
        agent MAY show it to the model. It never affects which model is
        served. The single form
        has no `description`; use the alias form to describe `default`.
    - In the single form, `recommended` and `capabilities` follow the `llm`
      slot rules above.
    - Conformance vectors for both forms: `axe/specs/model-block-vectors.json`
      (which implementations run them: [README.md](README.md#conformance-vectors)).
  - `memory` (array of `"owned" | "shared"`, default `[]`) — memory access
    requested. `owned` reads and writes this agent's own memories; `shared` is
    that plus READ access to every agent's memories for the launching user (no
    grant writes another agent's memory). At most one value applies (`shared`
    implies `owned`). The retired strings `read`, `read:own`, `write`
    (→ `owned`) and `read:shared`, `read:all` (→ `shared`) still parse.
  - `mcp` (object map, default `{}`) — portable MCP requirements keyed by an
    authoring namespace (`^[A-Za-z0-9._-]+$`, ≤ 100 chars). Keys are not
    user-facing labels.
    - HTTP entry:
      - `type` (`"http"`)
      - `url` (string) — credential-free Streamable HTTP MCP URL, normalized by
        pack/build before it is written into the bundle.
      - `required` (boolean, default `false`) — whether chat launch must have this
        MCP connected.
      - `auth` (`"none" | "api_key" | "oauth"`, default `"oauth"`) — auth mode
        hint. Which modes a host supports is host-defined.
    - stdio entry (**not supported yet**; see the note below):
      - `type` (`"stdio"`)
      - `command` (string) — command the agent may launch inside the sandbox.
      - `args` (array of strings, optional)
      - `env` (array of strings, optional, max 32) — the NAMES of the environment
        variables the server expects, each matching `^[A-Z_][A-Z0-9_]*$`. Values
        MUST NOT be written into an agent file; the host supplies them at launch
        from the user's own secrets.
      - `required` (boolean, default `false`)

    > **Implementation status.** No host starts a stdio server or supplies
    > its `env` values yet. The schema still parses a stdio entry, so that
    > agent files that have one keep working, and `aex pack` and `aex check`
    > warn about each one. A composer SHOULD NOT write one: an agent that
    > needs a local MCP server starts it from its own code.
  - `web` (array of `"search"` | `"fetch"`, default `[]`) — web capabilities
    requested: `search` for the host's `web_search`, `fetch` for its
    `web_fetch` ([RuntimeMCP.md](RuntimeMCP.md)). Any other value is invalid.
  - `userSummary` (array of `"read"`, default `[]`) — access to the user's
    summary primer (PII by design; never default-on at launch).
  - `pay` (array of `"spend"`, default `[]`) — payment capabilities requested.
  - `schedule` (array of `"resume"`, default `[]`) — requests the self-resume
    tools of [RuntimeMCP.md](RuntimeMCP.md#scheduled-resumes). Its absence
    grants nothing.
- `network` (`"*"` | `"none"`, default `"none"`) — whether the agent needs the
  internet. `"*"` means internet on: the agent needs unrestricted outbound
  network. `"none"` means internet off: the agent needs no outbound network
  beyond the host's own APIs (the runtime MCP, the model broker), and reads web
  pages, if at all, through a host tool such as `web_fetch`
  ([RuntimeMCP.md](RuntimeMCP.md)). A host enforces it as on or off, and the
  owner MAY turn internet on at launch for a `"none"` agent; a host MUST NOT
  turn internet off for a `"*"` agent. Whether a run has internet is in the
  `network` section of `rt://info`. Agency's rules are in
  [agency.md](agency.md#the-agent-file).

  **Retired form: a list of hostnames.** Earlier manifests could name hosts (no
  scheme, path or port; a wildcard only as a leading `*.`; at most 64
  entries). A host cannot enforce a hostname allowlist (a guest can reach an
  allowed host's IP with another site's TLS SNI), so a consumer MUST read a
  list as `"*"`, and a producer SHOULD NOT write one. Published agent files keep
  parsing; `aex check` and `aex pack` warn about the list, and `aex pack`
  writes `"*"`. A list whose entries are not hostnames is still invalid. A
  later release will refuse a list at publish.
- `setup` (string, optional, non-empty) — a command run once at prepare, in the
  bundle root, before the first serve.
- `entrypoint` (string, **required**, non-empty) — the command the host runs
  (through `sh -c`, in the bundle root) to start the agent process
  ([agent-process.md](agent-process.md)). This is the source of truth for how an agent runs;
  there is no harness enum. A manifest without it is invalid: a producer MUST
  reject it, and a host MUST refuse to launch it. There is no host-provided
  harness that serves an agent from its prompts alone.
- `protocol` (`"portal.v1"` or `"agentrpc.v1"`, default `"portal.v1"`) — the
  wire interface the process exposes. The version travels in the value.
  `"agentrpc.v1"` is the deprecated name of `"portal.v1"`: both values name
  the same protocol, and a host treats them the same. A host finds the
  protocol root by the card, at `/portal.v1/` and then at the deprecated
  `/agentrpc.v1/` (Portal.md, "Protocol root"), whatever the value says. A
  composer SHOULD write `"portal.v1"` or leave the key out.
- `env` (object, optional) — what the guest image must supply.
  - `target` (optional) — a required guest profile when present (§5.4).
    If omitted, the host MAY choose its preferred guest, such as one native
    to the machine. A packer MUST preserve omission, including when the
    whole `env` block is absent. If a target is present, the host MUST
    provide that profile or refuse the launch before `setup` or `entrypoint`
    runs and name the unmet target. See [target vectors](target-vectors.json).
  - `requires` (array of strings, default `[]`, max 32) — tools the agent
    needs in the guest before `setup` or `entrypoint` runs. Each entry is a
    tool name (`^[a-z0-9][a-z0-9._-]*$`) with an optional `@version` suffix
    (for example, `node@22`). A bare name accepts any version.
    Tool names are independent of any package manager or registry. The host
    decides how to provide each tool.
    The author supplies other dependencies in the bundle or installs them
    in the guest. Downloads from public package registries require internet access.

    > **Implementation status.** No host checks `env.requires` against its guest
    > images yet; the reference implementation parses and stores it.
  - `resources` (object, optional) — the smallest guest the agent can run in.
    Each value is a MINIMUM the author needs, never a maximum, a reservation,
    or a request the person consents to. The block is absent when the agent
    runs in whatever size the host provides.
    - `memoryMiB` (integer, 256 to 32,768) — guest memory in mebibytes (MiB).
    - `vcpus` (integer, 1 to 16) — virtual CPUs.
    - `diskMiB` (integer, 1,024 to 131,072) — capacity of the guest's writable
      root disk in mebibytes (MiB), excluding the read-only image and mounted
      folders. This does not request persistent storage.

    A host that selects a guest for a launch MUST provide at least every value
    in the block. A host that cannot provide one MUST refuse the launch and
    name the value it cannot meet. A host MAY offer a larger guest. A consumer
    that predates a field ignores that field (§5.6).

    > **Implementation status.** `aex run` sizes its local microVM from the
    > block, and refuses a memory request larger than the machine. Other
    > consumers may still parse and store it without provisioning.
- `meta` (object, optional) — pure metadata. All keys optional, no defaults,
  unknown keys preserved.
  - `harness` (string, `^[a-z0-9][a-z0-9._-]{0,63}$`) — names the framework
    the agent's own program is built on (for example `pi`), so a host can
    optimize for a known one. A host MUST NOT use it to select how the agent
    starts (`entrypoint` does that).
  - `tags` (array of strings, max 10, each 1 to 32 chars) — catalog labels.
- `schedule` (object, optional) — one scheduled turn. `cron` (string,
  required) is a five-field cron expression (minute, hour, day of month,
  month, day of week; no seconds). The object MUST supply exactly one of
  `prompt` (at most 4,000 characters) or `promptPath` (a bundle-relative
  UTF-8 text file of at most 16 KiB). The file MUST exist and be admitted by
  `files`. Neither prompt form may contain NUL.

  The host interprets cron in the user's current IANA time zone, using UTC
  when unknown. There is no manifest `tz` key. A host MAY enforce a minimum
  interval and MUST explain a refusal in its publish error. The host obtains
  user consent before starting turns in an existing chat. Hosts without
  background execution ignore the schedule. Schedule prompts use the Portal
  `trigger` sender with `handle: "cron"`
  ([Portal.md, "Scheduled turns"](../../portal/specs/Portal.md#scheduled-turns)).
  Schedule definition changes require the host's consent policy to be applied
  again; a manifest declaration alone never grants execution.

  Conformance vectors: `axe/specs/schedule-vectors.json`
  ([README.md](README.md#conformance-vectors)).

### 5.2 Examples

An agent that starts a prebuilt Bun program. This is the reference manifest,
`axe/specs/reference-agent.json`:

```json
{
  "manifestVersion": 1,
  "name": "reference-agent",
  "displayName": "Reference Agent",
  "version": "0.1.0",
  "about": {
    "summary": "One line about the agent, at most 140 characters.",
    "description": "Instructions for the user. No max."
  },
  "visuals": {
    "icon": "icon.png",
    "creatorColor": "rgba(58, 241, 96, 1)"
  },
  "runtime": {
    "model": {
      "default": {
        "recommended": ["anthropic/claude-opus-4", "openai/gpt-5"],
        "capabilities": ["tool_use"],
        "description": "Talks with the user and runs the tools."
      },
      "fast": {
        "recommended": ["deepseek/deepseek-v4-flash"],
        "description": "Short, cheap steps such as titles and summaries."
      },
      "triage": {
        "type": "systemone",
        "recommended": ["typesafe/jev-latest"],
        "description": "Routes each request and scores how urgent it is."
      }
    },
    "memory": ["owned"],
    "mcp": {
      "linear": { "type": "http", "url": "https://mcp.linear.app/mcp", "required": true }
    },
    "web": ["search"],
    "userSummary": [],
    "pay": []
  },
  "network": "*",
  "entrypoint": "bun dist/agent.js",
  "protocol": "portal.v1",
  "env": { "target": "linux/amd64-glibc", "requires": ["bun"] },
  "meta": { "harness": "pi", "tags": ["Personal Assistant"] }
}
```

A `runtime.model` block with an image model. `art` is optional, so the agent
still launches on a host that serves no image model that can edit:

```json
"model": {
  "default": { "capabilities": ["tool_use"] },
  "art": {
    "type": "image",
    "capabilities": ["edit"],
    "optional": true,
    "description": "Illustrations for the story."
  }
}
```

A `runtime.model` block with a speech model. The host pins a model that
takes a style prompt and speaks English and Brazilian Portuguese, or it
refuses the launch:

```json
"model": {
  "default": { "capabilities": ["tool_use"] },
  "narrator": {
    "type": "speech",
    "capabilities": ["instructions"],
    "languages": ["en", "pt-BR"],
    "description": "Reads replies aloud."
  }
}
```

An agent with a `setup` step (the agent file starts its own portal.v1 process;
`setup` runs once at prepare). The executable bit survives packing (§3.3), so a vendored
script or binary needs no `chmod`; `setup` is for work the container cannot
carry, such as unpacking a vendored environment archive:

```json
{
  "name": "platform-fixture",
  "version": "0.2.0",
  "manifestVersion": 1,
  "runtime": {
    "memory": ["shared"],
    "mcp": {
      "linear": { "type": "http", "url": "https://mcp.linear.app/mcp", "required": true }
    },
    "model": { "capabilities": ["tool_use"] }
  },
  "setup": "sh ./vendor/environment.sh",
  "entrypoint": "./run-fixture-agent.sh",
  "env": { "requires": ["bun"] }
}
```

### 5.3 Skills in a bundle

An agent MAY ship skills: `SKILL.md` documents its own program loads. By
convention they live under two roots, scanned in order: `.agents/skills` (where
`npx skills add` writes), then `skills`. Per root: `<root>/<name>/SKILL.md` or a
flat `<root>/<name>.md`. Frontmatter (§5.3.1) carries `name`, `description`, and
optionally `metadata.internal`; a skill with `metadata.internal: true` (the
`npx skills` convention for a helper another skill invokes) is a helper, not
offered to the model on its own. Names are deduplicated across roots, first root
wins. A host that lists or edits a bundle's skills (Agency's agent editor does)
reads these roots. The reference is `listBundleSkills` in
`packages/axe-protocol/src/bundle/skills.ts`.

#### 5.3.1 `SKILL.md` frontmatter

A skill's frontmatter is read with the small YAML subset below, not with a full YAML
parser: a full parser disagrees with it on ordinary skills (a plain
`description: Use when: …` is a YAML error). An agent that discovers skills by the
convention above, and a host that shows skill metadata, MUST read frontmatter this
way, so that both see the same `name`, `description`, and helper flag. The output is
`name` (string or absent), `description` (string or absent), `internal` (boolean,
default `false`), and `body` (string).

1. **Line endings.** Replace every CR LF in the document with LF.
2. **The block.** The document has frontmatter only when it starts with `---`
   followed by LF, or by spaces and tabs and then LF. The block is the text after
   that LF up to the first following `LF---`. The body is the text after that
   `LF---`, with one leading LF removed. When the document does not start this way,
   or no `LF---` follows, there is no frontmatter and the whole document is the body.
3. **Lines.** Split the block on LF; a final empty line after a trailing LF is not a
   line. A line with no `:` is ignored. Otherwise its **key** is the text before
   the first `:` and its **value** is the text after it, both with surrounding
   whitespace removed. Its **indent** is the count of leading spaces and tabs.
4. **Top-level keys** (indent 0). When the value is `>`, `>-`, `|`, or `|-`, the
   value is a **block scalar** (step 5). Otherwise it is a plain value: when it is
   at least two characters long and starts and ends with the same quote (`"` or
   `'`), that one pair of quotes is removed. Nothing is unescaped. The key `name`
   sets `name` and the key `description` sets `description`; a later line
   replaces an earlier one. Every other key is ignored. A key `metadata` whose
   value is empty opens a metadata block; any other top-level line closes it.
5. **Block scalars.** The scalar's lines are the lines after the key line up to
   the next non-blank line that starts at column 0. Remove trailing blank lines,
   then remove the smallest indent of the non-blank lines from every line; a
   blank line becomes empty. `|` keeps the lines joined with LF. `>` folds them:
   each non-empty line, without trailing whitespace, is joined to the previous
   text with one space, and each empty line adds an LF (no space follows an LF).
   Without the `-` (strip) indicator, an LF is appended when the result is not
   empty.
6. **Indented lines.** An indented line outside a metadata block is ignored (so a
   plain value continued on the next line keeps only its first line). In a
   metadata block, the indent of its first indented line is the child indent. A
   line at exactly that indent with the key `internal` sets `internal` to true
   when its value, after step 4's quote removal, is `true`, and to false
   otherwise. Deeper lines set nothing.

Conformance vectors: `axe/specs/skill-frontmatter-vectors.json` (each entry has an `input`
document and the `expected` output, with `null` for an absent `name` or
`description`). The TypeScript reference is
`packages/axe-protocol/src/skill-frontmatter.ts`.

### 5.4 The `linux/amd64-glibc` profile

`linux/amd64-glibc` is the only named `env.target` today. Agents that ship
x86-64 Linux binaries can request it. A guest that serves this profile provides:

- **Architecture:** x86-64 (`amd64`).
- **libc:** glibc ≥ 2.36 (Debian bookworm). Statically linked or musl binaries
  also run; nothing a host launches in this profile needs more than this floor.
- **Baseline userland:** POSIX `sh`, coreutils, and CA certificates. Nothing
  else is promised — a runtime such as `node`, `bun`, or `python` is either
  vendored in the bundle or named in `env.requires`.
- **Files:** the agent file is extracted to the bundle root with each entry's mode
  applied (`0644` or `0755`, §3.3); no symlinks exist in a bundle.
- **Network:** internet on or off, as `network` (§5.1) and the owner's launch
  choice set it. With internet off, the guest reaches only the host's own
  APIs at the URLs in its environment ([agent-process.md](agent-process.md)).
- **Process:** `cwd` is the bundle root. `setup` runs once at prepare; then
  `entrypoint` runs at serve through `sh -c` and MUST expose `protocol` on the
  port the host hands it. The full process contract is [agent-process.md](agent-process.md).

Future profiles (`wasm`, `worker`) will be documented here as they land; a decoder
MUST reject a `target` it does not know.

### 5.5 Legacy shape

A manifest whose `runtime` carries a `capabilities` or `harness` key is in the
**legacy shape**, which also has `manifestVersion: 1`. A consumer MUST detect it
and normalize it onto the current shape by the table below, so every consumer
sees one shape; published agent
files are immutable and keep parsing, except a legacy `angie` manifest, which named
the host-provided harness and so has no `entrypoint`. A producer MUST NOT write the
legacy shape. A
manifest that mixes the two shapes MUST be rejected. The reference is
`parseManifest` in `packages/axe-protocol/src/manifest.ts`.

| Legacy (`manifestVersion: 1`, old keys) | Current |
| --- | --- |
| `runtime.capabilities.memory` (incl. legacy grant strings) | `runtime.memory` |
| `runtime.capabilities.mcp` | `runtime.mcp` |
| `runtime.capabilities.mcp.<k>.env` as `Record<string,string>` | `runtime.mcp.<k>.env` as the record's keys; values dropped |
| `runtime.capabilities.web` / `userSummary` / `pay` | `runtime.web` / `userSummary` / `pay` |
| `runtime.model.recommended` (string) | `runtime.model.recommended` as a one-element array |
| `runtime.model.capabilities` | unchanged |
| `runtime.harness: "angie"` | invalid: it named the host-provided harness, which no longer exists, so the manifest has no `entrypoint` |
| `runtime.harness: "custom"` + `customConfig.entrypoint` | `entrypoint` |
| `runtime.customConfig.buildCommand` | `setup` |
| `runtime.harnessConfig.*` | dropped |
| absent `protocol` / `env` / `network` | the defaults in §5.1 |

A legacy `custom` harness requires a `customConfig`; a legacy `angie` manifest MUST
be rejected, with a message that says the managed harness is gone. `aex pack`
re-serializes the normalized manifest, so packing a legacy source
produces a current-shape `agent.json`.

### 5.6 Forward compatibility

One rule decides what happens to a key that a reader does not know. It separates
the two kinds of manifest reader:

- A **producer** writes or accepts a manifest for distribution: a packer (`aex
  pack`) and a host's publish validator. A producer MUST reject a manifest that has
  a key this version of the spec does not define, except inside `meta`. This makes
  a typing mistake fail before anyone else reads the manifest.
- A **consumer** reads a manifest that a producer already accepted: a runtime or a
  host that launches the agent. A consumer MUST ignore a key it does
  not know, except where this section says otherwise, and MUST keep and use the keys
  it knows. Consumers lag producers (a guest image is built before the agent files
  it runs), so a manifest can use a key that a consumer predates.
- `meta` is open: every reader MUST accept unknown keys in `meta`, and a reader
  that re-writes the manifest MUST keep them.
- A consumer MUST reject a value it does not know for `manifestVersion`, `protocol`,
  and `env.target`, because each of them changes how the agent must be run.

The spec changes compatibly within `manifestVersion: 1` only by adding optional
keys, or new values where a consumer that does not know them can safely ignore
them. A change that an older consumer cannot safely ignore MUST increment
`manifestVersion` (§11).

An optional key that a consumer can safely ignore MAY be retired within
`manifestVersion: 1`. A consumer ignores a retired key, as it ignores any key it
does not know. A producer SHOULD warn about a retired key instead of rejecting it,
and a packer SHOULD write the manifest without it. The removed `visuals` keys
(§5.1) are retired this way. A retired form of a value follows the same rule, but
a consumer reads it as the value the spec names instead of ignoring it: a
`network` host list (§5.1) reads as `"*"`, and `aex pack` writes `"*"`. For both,
`aex check` and `aex pack` warn.

> **Implementation status.** The reference parser `parseManifest` is used by both
> producers and consumers, and it does not yet split them:
>
> | Object | `parseManifest` today |
> | --- | --- |
> | top level, `runtime`, a model slot (alias form) | rejects unknown keys (producer rule) |
> | `about`, `visuals`, `env`, an `mcp` entry, the single model form | drops unknown keys silently (consumer rule); `aex check` and `aex pack` warn about the removed `visuals` keys of §5.1 |
> | `meta` | keeps unknown keys |
>
> So a producer built on it accepts unknown keys in the second row, and a consumer
> built on it rejects unknown keys in the first row (except in a model slot, where
> the Rust runtime parser ignores them; see `model-block-vectors.json`).

## 6. `ai.lock.json` — lockfile

UTF-8 JSON, generated by `pack`. Authors MUST NOT edit it.

### 6.1 Schema

```json
{
  "lockfile_version": 1,
  "bundle": {
    "name": "agent-name",
    "version": "0.1.0",
    "manifest_version": 1
  },
  "files": [
    {
      "path": "SOUL.md",
      "sha256": "…64 lowercase hex…",
      "size": 10
    },
    {
      "path": "agent.json",
      "sha256": "…64 lowercase hex…",
      "size": 59
    }
  ]
}
```

- `lockfile_version` (integer, required) — currently `1`.
- `bundle` — copied verbatim from `agent.json`'s `name`, `version`, and
  `manifestVersion` (the lockfile retains the snake_case `manifest_version` key name).
- `files` — one entry per file in the bundle, **excluding** `ai.lock.json` and
  `SIGNATURE.sigstore`. A `path` appears at most once; a checker rejects a
  lockfile that lists a path twice (§8).
  - `path` — POSIX-style relative path, forward slashes, identical to the zip entry name.
  - `sha256` — lowercase hex SHA-256 of the **uncompressed** file bytes. Exactly 64
    characters, matching `^[0-9a-f]{64}$`.
  - `size` — uncompressed byte length, non-negative integer.

### 6.2 Serialization

The lockfile bytes are fully specified, so that two encoders produce the same
`ai.lock.json` and therefore the same archive (§3.5). An encoder MUST write exactly
these bytes:

- **Encoding:** UTF-8, no byte order mark.
- **Key order:** `lockfile_version`, `bundle`, `files` at the top level;
  `name`, `version`, `manifest_version` in `bundle`; `path`, `sha256`, `size` in
  each `files` entry. No other keys.
- **`files` order:** ascending by the UTF-8 bytes of `path` (the order of §3.2).
- **Layout:** the layout of ECMAScript `JSON.stringify(value, null, 2)`. Each
  object member and each array element is on its own line, indented by two
  spaces (U+0020) per nesting level. A member is `"key": value` (one space after
  the colon). Members and elements are separated by `,` at the end of the line.
  An empty array is written `[]` on one line. There is no other whitespace.
- **Strings:** a `"` is written `\"` and a `\` is written `\\`. U+0008, U+0009,
  U+000A, U+000C, and U+000D are written `\b`, `\t`, `\n`, `\f`, and `\r`. Every
  other code point below U+0020 is written `\u00XX` with lowercase hexadecimal
  digits. Every other code point, including all non-ASCII code points, `/`, and
  U+007F, is written as its UTF-8 bytes without escaping.
- **Numbers:** `lockfile_version`, `manifest_version`, and `size` are written as
  decimal integers with no sign, no leading zeros (except `0` itself), no
  fraction, and no exponent.
- **Line endings:** LF (`\n`) only, and exactly one LF after the closing `}`.

This is the output of `serializeLockfile` in `packages/axe-protocol/src/lock/lockfile.ts`,
and of Python's `json.dumps(value, indent=2, ensure_ascii=False) + "\n"` over a
dict built in the key order above (`axe/specs/reference-encoder.py`). A decoder
MUST NOT depend on this layout: it parses the lockfile as JSON.

Two builds of the same source MUST produce a byte-identical `ai.lock.json`.

### 6.3 Test vector: a complete agent file

The files of archive vector 1 (§3.8), with `bin/run.sh` executable, plus the
lockfile for them:

- `bundle` is `{ "name": "vector", "version": "0.1.0", "manifest_version": 1 }`.
- The lockfile is **705 bytes** with SHA-256
  `a0ef512f0716946b46b6f327d0d8c38de2f44dbb169519ec97b2315523d0eaf9`. Its four
  `files` entries are `SOUL.md` (18 bytes), `agent.json` (99 bytes), `bin/run.sh`
  (27 bytes), and `skills/empty.md` (0 bytes).
- The archive of those five entries (the four files and `ai.lock.json`) is
  **1,002 bytes** with SHA-256
  `c58fb40f31bc11e0284f512c98a4c7743d5fa627f47c8ab2ae2cb6e0d6d65da6`. It is a valid
  agent file: a checker (§8) MUST accept it.

`axe/specs/reference-encoder.py` prints both values, and
`packages/axe-protocol/src/bundle/pack.test.ts` checks that the TypeScript walker,
lockfile writer, packer, and checker reproduce them. The vector fixes the archive
given the bytes of `agent.json`; it does not cover the manifest normalization that
`aex pack` applies to `agent.json` before it hashes it.

## 7. `SIGNATURE.sigstore` — signing (future)

Agent files are **unsigned** in v1. `SIGNATURE.sigstore` is a reserved filename (§4) for a
future signing project that will add publisher-identity signing and authenticated
tamper-evidence — a Sigstore bundle over the lockfile digest, with a trust policy
(issuer / identity / tlog threshold) enforced at check time. Until then no agent file
carries a signature, and a checker ignores the file if one is present. Nothing in the
rest of this spec depends on it.

## 8. Checking (integrity)

A conforming checker (for example `aex check`, or a host's publish validator or
installer) verifies an agent file's **integrity against its own lockfile** —
corruption, substitutions, and stowaways. This is NOT tamper-evidence: without a signature (§7) an attacker who edits
a file can also rewrite its lockfile entry. The check:

1. Structural safety (§3.6): reject encryption, data descriptors, disallowed
   compression, unsafe/traversal paths, symlink entries, any entry mode other than
   a `0644` or `0755` regular file (`ZIP_ENTRY_MODE`), duplicate or overlapping
   entries, and a non-empty archive comment (§3.1; a reader finds the EOCD past a
   comment, §3.6, but a checker does not accept the archive).
2. Parse `agent.json` (§5, legacy shape included) and refuse a `version` that is
   not SemVer (`MANIFEST_VERSION_NOT_SEMVER`) or an `about.summary` of more
   than 140 code points after trim, as in §5.1 (`ABOUT_SUMMARY_TOO_LONG`; a
   reader of an already-published bundle, such as `aex run` staging or
   `aex check`, skips this summary check). Parse
   `ai.lock.json`, and reject it (`LOCKFILE_INVALID`) when `files` lists a path
   more than once. For every entry in `files`: the corresponding file MUST be
   present, its uncompressed length MUST equal `size`, and its SHA-256 MUST
   equal `sha256`.
3. Every file in the zip MUST be either listed in `files` or be one of the reserved
   generated files (`ai.lock.json`, `SIGNATURE.sigstore`). Any other file is an
   "undeclared file" and the agent file MUST be rejected.

This catches substitution (file replaced with same length but different content) and
stowaways (extra file not in the lockfile). The reference implementation is the
streaming `validateBundle` in `packages/axe-protocol/src/bundle/validate.ts`, which does
all of the above with bounded memory over a random-access source.

## 9. Random-access reads

A conforming implementation MAY fetch an agent file's manifest and lockfile without
downloading the whole archive, using HTTP `Range` requests:

1. `HEAD` (or `Range: bytes=-1`) the URL to discover the total length `L`.
2. `Range: bytes=(L − N)-(L − 1)` for some `N` (e.g., 8 KB) to grab the trailing
   bytes. Scan backward for the EOCD signature `0x06054b50`. If not found within
   `22 + 0xffff` bytes, fail.
3. Read `central directory size` (`cdSize`) and `central directory offset` (`cdOffset`)
   from the EOCD. If `cdOffset` is not within the bytes already fetched, issue
   `Range: bytes=cdOffset-(cdOffset + cdSize − 1)`.
4. Walk the central directory to locate the local header offsets and compressed sizes
   of `agent.json` and `ai.lock.json`.
5. Issue one `Range` request per target entry covering its local header + filename +
   compressed data, then inflate.

Three to five round-trips suffice to render a "preview before install" card.

This is the operational reason for choosing zip over tar at v1; tar lacks a trailing
index.

## 10. Limits

A host that accepts agent files from untrusted publishers MUST enforce size caps
before it inflates or stores them. The caps below are the reference values (single
source of truth: `packages/axe-protocol/src/limits.ts`), which the reference validator and
the reference packer's pre-publish check enforce. An agent file within every cap is
portable between hosts; a host MAY refuse an agent file that exceeds any of them. The
format itself (with ZIP64, §3.7) can represent larger archives.

| Cap                                      | Value    |
|------------------------------------------|----------|
| Agent file size (compressed)             | 2 GiB    |
| Total decompressed size (sum of entries) | 8 GiB    |
| Entry count                              | 150,000  |
| `agent.json` size                        | 1 MiB    |
| `ai.lock.json` size                      | 128 MiB  |
| Entry path length (UTF-8 bytes)          | 512      |

Manifest field caps (`MANIFEST_LIMITS` in `packages/axe-protocol/src/manifest.ts`):

| Cap                                      | Value    |
|------------------------------------------|----------|
| `displayName` length (after trim)        | 80       |
| `repo` length (as written)               | 2,048    |
| `documentation` length (as written)      | 2,048    |
| `about.summary` code points (after trim) | 140      |
| `runtime.model` aliases (alias form)     | 8        |
| `recommended` entries per model slot     | 8        |
| model alias `description` (after trim)   | 200      |
| stdio `env` names per requirement        | 32       |
| `env.requires` entries                   | 32       |
| `env.resources.memoryMiB` range          | 256–32,768 |
| `env.resources.vcpus` range              | 1–16     |
| `env.resources.diskMiB` range            | 1,024–131,072 |
| `meta.tags` entries / entry length       | 10 / 32  |
| `network` hostnames (retired list form)  | 64       |
| `files` patterns                         | 256      |

- Symlinks MUST NOT appear among the files `pack` ships; `pack` rejects them. A
  symlink the `files` allowlist excludes (§5.1) is ignored, never followed. Zip
  entries whose external attributes mark them as symlinks MUST be rejected by
  validators, as MUST any entry whose mode is not a `0644` or `0755` regular
  file (§3.3).

## 11. Versioning

Three independent version numbers travel with an agent file:

- **`manifestVersion`** in `agent.json` (and `manifest_version` in `ai.lock.json`).
  Currently `1`. Within one value the manifest changes only compatibly, by the rule
  of §5.6. A change that a consumer of the previous value cannot safely ignore MUST
  increment it, and a decoder MUST reject a value it does not know (§5). The legacy
  shape (§5.5) predates this rule and shares the value `1`; it is told apart by its
  keys. A change that only narrows what a producer may write, to manifests every
  decoder of the value already reads, moves no version: making `entrypoint`
  required (§5.1) is one. Unlike the canonical deflate stream below, it also made
  published agent files with no `entrypoint` invalid.
- **`lockfile_version`** in `ai.lock.json`. Currently `1`. A change to the lockfile
  schema or to its serialization (§6.2) MUST increment it. A decoder MUST reject a
  value it does not know.
- **Container format.** Implicit at v1 (deterministic zip with the rules in §3). A
  change that a v1 decoder could not read MUST be signaled by a `manifestVersion`
  increment and specified in a new revision of this document. A change that only
  narrows what encoders may emit, to bytes every v1 decoder already accepts, is not
  such a change and moves no version. The canonical deflate stream of §3.3 is
  one example.

The agent's own `version` field (in `agent.json`) is set by the author and is
unrelated to format versioning.

## 12. Reference implementation

Paths under `packages/` and `cli/` are in
[5d-tech/packages](https://github.com/5d-tech/packages); the others are in
this repository.

| Concern               | File                                                  |
|-----------------------|-------------------------------------------------------|
| Zip writer            | `packages/axe-protocol/src/bundle/pack.ts`                |
| Canonical deflate     | `packages/axe-protocol/src/bundle/deflate.ts` (vectors: `deflate.test.ts`) |
| Independent encoder   | `axe/specs/reference-encoder.py`        |
| Zip reader            | `packages/axe-protocol/src/unpack.ts`                     |
| Size/shape caps       | `packages/axe-protocol/src/limits.ts`                     |
| Lockfile schema       | `packages/axe-protocol/src/lock/lockfile.ts`, `packages/axe-protocol/src/layout.ts` |
| Source walker         | `packages/axe-protocol/src/lock/walker.ts`                |
| Integrity check       | `packages/axe-protocol/src/bundle/validate.ts` (CLI wrapper: [`cli/src/cli/check.ts`](https://github.com/5d-tech/packages/blob/main/cli/src/cli/check.ts)) |
| Pack orchestration    | [`cli/src/cli/pack.ts`](https://github.com/5d-tech/packages/blob/main/cli/src/cli/pack.ts) |
| Conformance tests     | [`cli/tests/pack-check.test.ts`](https://github.com/5d-tech/packages/blob/main/cli/tests/pack-check.test.ts), `packages/axe-protocol/src/bundle/pack.test.ts` (archive and agent file vectors), [`cli/scripts/smoke-node.ts`](https://github.com/5d-tech/packages/blob/main/cli/scripts/smoke-node.ts) (Node and Bun pack the same bytes) |
| Manifest vectors      | `axe/specs/model-block-vectors.json`, `axe/specs/skill-frontmatter-vectors.json`, `axe/specs/schedule-vectors.json` ([README.md](README.md#conformance-vectors)) |
