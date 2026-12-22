# Contributing

## Setup

Follow steps 1 to 3 of [INSTALL.md](INSTALL.md): Bun 1.3 or later, Node 22
or later, then `bun install` at the repository root. For the Rust crates,
install [rustup](https://rustup.rs), then run `rustup toolchain install` at
the repository root to install the version that `rust-toolchain.toml` pins.

What each folder holds is in [AGENTS.md](AGENTS.md).

## Before you open a pull request

```sh
bun run format         # Biome writes fixes, then the anti-slop gate runs
bun run typecheck
bun run test
(cd docs && bun run build && bun run check-links)   # when you change docs/

# when you change Rust code
cargo fmt --all
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

CI runs the same checks, with `bun run format:check` instead of
`bun run format` and `cargo fmt --all --check` instead of `cargo fmt --all`.

## Rules

- **This repository is public.** Anyone can read what you push, including
  branch names, commit messages and pull request text. Keep private
  repository names, internal ticket numbers (Linear issue IDs) and internal
  links out of all of them, and describe a change by what it does here.
- **aex is in 5d-tech/packages.** Changes to `aex` go to
  [5d-tech/packages](https://github.com/5d-tech/packages), which has its own
  rules in `cli/AGENTS.md`.
- **Agent files are byte-for-byte reproducible.** Entries are compressed only
  through `packages/axe-protocol/src/bundle/deflate.ts` in
  [5d-tech/packages](https://github.com/5d-tech/packages) (pako, the
  reference zlib), never through a platform zlib. See section 3 of
  [file-format.md](axe/specs/file-format.md).
- **The anti-slop gate.** `scripts/anti-slop-gate.ts` runs custom Oxlint rules
  that keep unparsed input out of typed code. Non-test code must have zero
  findings. Test code is held to `scripts/anti-slop.baseline.json`, a
  per-file count that may only fall; after you reduce one, run
  `bun run lint:anti-slop:update`.
- **Specs and code change together.** A wire or format change updates the
  spec in `portal/specs/` or `axe/specs/`, and its conformance vectors, in
  the same pull request. The SDK side goes in 5d-tech/packages, which runs
  the vectors from a protocols checkout beside it, on a branch with the same
  name so its CI tests the two together. This pull request merges first.
- **Docs link to specs.** READMEs and the docs site link to the spec for a
  normative rule; they do not restate it.
- **Comments.** Each file starts with a comment that says what it is for, and
  each function has a doc comment.
