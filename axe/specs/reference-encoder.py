#!/usr/bin/env python3
"""Reference encoder for the `.axe` container, written from file-format.md §3 alone.

It exists to check the spec and the TypeScript packer against each other: it
shares no code with `packages/axe-protocol/src/bundle/pack.ts` (5d-tech/packages), uses reference zlib through Python's
`zlib` module for the canonical deflate stream (§3.3), serializes the lockfile
from §6.2 alone, and must print the two archive vectors of §3.8 and the
complete agent file vector of §6.3, which
`packages/axe-protocol/src/bundle/pack.test.ts` also pins:

    framing      541 f3ef5c34e3cc5f59dfaf0c9987efd8587a300e1aeae9fd20597a6b99a60d7e44
    compression  54924 21eacf0ce69e0c282c134ada8732289297fdfbfda77d114bb00704a2312892ae
    lockfile     705 a0ef512f0716946b46b6f327d0d8c38de2f44dbb169519ec97b2315523d0eaf9
    agent-file   1002 c58fb40f31bc11e0284f512c98a4c7743d5fa627f47c8ab2ae2cb6e0d6d65da6

The framing vector's entries are too small to tell deflate implementations
apart; the compression vector carries the two large §3.8 inputs, so an encoder
that frames correctly but compresses with a non-canonical deflate fails it.

Run it with no arguments: `python3 axe/specs/reference-encoder.py`.
It covers the non-ZIP64 path only (§3.7 is out of its scope).
"""

import binascii
import hashlib
import json
import struct
import zlib


def canonical_deflate(data: bytes) -> bytes:
    """The canonical stream of §3.3: raw deflate, level 6, window 15, memLevel 8."""
    encoder = zlib.compressobj(6, zlib.DEFLATED, -15, 8, zlib.Z_DEFAULT_STRATEGY)
    return encoder.compress(data) + encoder.flush()


def pack(entries: list[tuple[str, bytes, bool]]) -> bytes:
    """Packs (path, bytes, executable) entries into a §3 archive."""
    body = b""
    directory = b""
    for path, data, executable in sorted(entries, key=lambda e: e[0].encode()):
        name = path.encode()
        compressed = canonical_deflate(data)
        crc = binascii.crc32(data) & 0xFFFFFFFF
        offset = len(body)
        # Local file header (§3.3): version 20, UTF-8 flag, deflate, 1980-01-01.
        body += struct.pack(
            "<IHHHHHIIIHH",
            0x04034B50, 20, 0x0800, 8, 0x0000, 0x0021,
            crc, len(compressed), len(data), len(name), 0,
        ) + name + compressed
        mode = (0o755 if executable else 0o644) << 16
        # Central directory header: made-by 0x031e, no extra, comment, or disk.
        directory += struct.pack(
            "<IHHHHHHIIIHHHHHII",
            0x02014B50, 0x031E, 20, 0x0800, 8, 0x0000, 0x0021,
            crc, len(compressed), len(data), len(name), 0, 0, 0, 0, mode, offset,
        ) + name
    # End of central directory (§3.4): single disk, no comment.
    eocd = struct.pack(
        "<IHHHHIIH", 0x06054B50, 0, 0, len(entries), len(entries),
        len(directory), len(body), 0,
    )
    return body + directory + eocd


ARCHIVE_VECTOR = [
    ("SOUL.md", b"# Soul\n\nBe brief.\n", False),
    ("agent.json", b'{\n  "name": "vector",\n  "version": "0.1.0",\n  "manifestVersion": 1,\n  "entrypoint": "bin/run.sh"\n}\n', False),
    ("bin/run.sh", b"#!/bin/sh\nexec echo vector\n", True),
    ("skills/empty.md", b"", False),
]


def noise(length: int) -> bytes:
    """§3.8 pseudo-noise: byte i is ((i * 2654435761) mod 2**32) >> 24."""
    return bytes(((i * 2654435761) & 0xFFFFFFFF) >> 24 for i in range(length))


def numbered_lines(count: int) -> bytes:
    """§3.8 numbered lines, `count` of them."""
    return "".join(
        f"line {i}: the quick brown fox jumps over the lazy dog\n" for i in range(count)
    ).encode()


COMPRESSION_VECTOR = [
    ("agent.json", ARCHIVE_VECTOR[1][1], False),
    ("data/noise.bin", noise(65536), False),
    ("docs/lines.txt", numbered_lines(20000), False),
]



def serialize_lockfile(name: str, version: str, manifest_version: int,
                       entries: list[tuple[str, bytes, bool]]) -> bytes:
    """The ai.lock.json bytes of §6.2 for the given files."""
    lock = {
        "lockfile_version": 1,
        "bundle": {"name": name, "version": version, "manifest_version": manifest_version},
        "files": [
            {"path": path, "sha256": hashlib.sha256(data).hexdigest(), "size": len(data)}
            for path, data, _ in sorted(entries, key=lambda e: e[0].encode())
        ],
    }
    # Two-space indent, ", " and ": " separators, non-ASCII kept as UTF-8,
    # and one trailing LF: the same bytes as JSON.stringify(value, null, 2).
    return (json.dumps(lock, indent=2, ensure_ascii=False) + "\n").encode()


if __name__ == "__main__":
    for label, entries in (("framing", ARCHIVE_VECTOR), ("compression", COMPRESSION_VECTOR)):
        archive = pack(entries)
        print(f"{label:12} {len(archive)} {hashlib.sha256(archive).hexdigest()}")
    # §6.3: the framing vector's files plus their lockfile, a complete agent file.
    lockfile = serialize_lockfile("vector", "0.1.0", 1, ARCHIVE_VECTOR)
    print(f"{'lockfile':12} {len(lockfile)} {hashlib.sha256(lockfile).hexdigest()}")
    agent_file = pack(ARCHIVE_VECTOR + [("ai.lock.json", lockfile, False)])
    print(f"{'agent-file':12} {len(agent_file)} {hashlib.sha256(agent_file).hexdigest()}")
