# Install

These steps install everything in this repository, get the `aex` CLI, and
check that they work. They are for people and for coding agents. Run them in
order. If a step fails, stop and report it.

What the repository holds is in [README.md](README.md). Context for coding
agents is in [AGENTS.md](AGENTS.md).

**To build agents, you don't need this repository.** With Node 22 or later,
install `aex` from npm, link the build-agent skill for your coding agent, and
sign in to Agency:

```sh
npm install --global @5d-tech/aex-cli
aex skills install
aex login
```

Using your own model instead? See
[Choose a PIC profile](docs/content/pages/cli/aex.mdx#choose-a-pic-profile).
Agents take the SDK from npm.
Example agents are in [5d-tech/agents](https://github.com/5d-tech/agents).
These steps are for working on the protocols, the docs and the tools here.
`aex` is built in
[5d-tech/packages](https://github.com/5d-tech/packages), which takes this
repository as its `vendor/protocols` submodule.

**Coding agents: ask the user first** before you replace an existing `aex`,
before you publish an agent, and before you use `--public`. Never ask for
passwords or tokens, and never print the files under
`~/.config/aex/credentials/`.

## 1. Check the tools

```sh
git --version
bun --version    # must be 1.3 or later
node --version   # must be 22 or later
```

If Bun is missing or too old, install it with
`curl -fsSL https://bun.sh/install | bash`, then open a new shell or add
`~/.bun/bin` to `PATH`. If Node is missing or older than 22, ask the user how
they manage Node versions before you install one.

## 2. Get the repository

If you are not already in a clone:

```sh
git clone https://github.com/5d-tech/protocols
cd protocols
```

Run every later command from the repository root unless a step says
otherwise.

## 3. Install the dependencies

```sh
bun install
```

This installs every workspace (`docs` and the tools).

## 4. Get aex

First check `aex --version`. If it works, aex is already installed: ask the
user before you replace it. To install the npm release:

```sh
npm install --global @5d-tech/aex-cli
```

To build aex from source, clone
[5d-tech/packages](https://github.com/5d-tech/packages) and follow its
instructions. Its build script links `~/.local/bin/aex` to that clone.

Check it:

```sh
aex --version
aex --help
```

## 5. Check the repository

```sh
bun run typecheck
bun run test
```

Both must pass.

The Rust crates (`axe/packages/rust`: the RT client and its test support)
need `rustup`. Check them only if the user wants them, or if you change Rust
code:

```sh
rustup --version          # if missing, ask the user before you install it
rustup toolchain install  # the version rust-toolchain.toml pins
cargo test --workspace
```

## 6. Choose a PIC profile

Run `aex pic add` to choose Agency, provider configuration or a custom PIC.
The [architecture overview](docs/content/pages/cli/architecture.mdx)
explains the three choices. Run `aex pic list` to see the default. Use `aex pic list --json` in scripts.
To use your own providers, run `aex setup` in a terminal. Choose an account,
a model and a memory provider. Save the profile as `personal` for the local
example below. See [local PIC providers](https://github.com/5d-tech/packages/blob/main/cli/README.md#local-pic-providers)
for environment variables and scripted setup.

### Sign in to an index

Sign in for the built-in `agency` profile, private downloads or publishing.
Sign in as well if a profile uses Agency for models or context. With your
own providers, you can run a folder or agent file without an index login.

An index hosts published agents and can run them. `aex` uses
`https://app.agency` (Agency) by default. To use a different index, run
`aex config set platform <url>` first, or pass `--platform <url>` to each
command. If the user has not said which index to use, ask.

```sh
aex login
```

This opens a browser where the user approves the sign-in. On a machine
without a browser, run `aex login --no-browser` and give the user the URL and
the code it prints. Wait for the user to finish, then check with
`aex whoami`.

`aex` keeps its configuration and credentials in `~/.config/aex/` (or
`$XDG_CONFIG_HOME/aex/`). An earlier build used `~/.config/silver/`; the
first run of a new build copies those files, so the user stays signed in.

## 7. Make, run and publish an agent

```sh
aex init my-agent            # a chat agent: agent.json, package.json, src/agent.ts
(cd my-agent && npm install && npm run build)   # dist/agent.js
aex pack my-agent            # writes my-agent.axe
aex check my-agent.axe        # checks the file against its lockfile
```

`aex pack` names the file after `name` in `agent.json`, not after the folder.
Outside a clone of 5d-tech/agents, `aex init` writes an agent that builds with
npm and esbuild.

To run an agent locally, `aex run` boots it in a microVM with the
`microsandbox` package that aex depends on. The package ships
binaries for macOS on Apple silicon, Linux (x64 and arm64, glibc) and
Windows; only macOS on Apple silicon has been tested. The first run downloads
the runtime image `ghcr.io/5d-tech/silver/agrt:latest`.

```sh
# Choose one run mode
aex run my-agent --pic personal   # local models and tools
aex run my-agent --pic agency     # Agency models and tools
aex run my-agent --api-url <openai-compatible-url> --api-token <key> --model <model>
```

A direct endpoint supplies inference alone. Use an address the VM can reach.
For a local server on `127.0.0.1`, choose a custom endpoint during `aex setup`
so the provider connects from your machine.

In a terminal, `aex run` opens a chat by default. Use `--web` to open
a browser or `--serve` to print the local URL without opening chat.
The printed URL omits the run bearer. `aex chat <url>` works with agents
that accept unauthenticated sessions.

To publish to the index (the user must be signed in):

```sh
aex publish my-agent         # private; add --public to list it
```

Ask the user before you publish, and again before you use `--public`.

## 8. Use the Portal SDK in another project

`@portal-protocol/core` is on npm. Import it as `@portal-protocol/core/v1`. Its source
and tests are in
[5d-tech/packages](https://github.com/5d-tech/packages/tree/main/packages/portal-protocol).
An agent file that uses it ships one prebuilt file: `bun build src/agent.ts
--target bun --outfile agent.bundle.js`, or esbuild for Node. See
[`chess`](https://github.com/5d-tech/agents/tree/main/chess) in 5d-tech/agents
and the docs page
[`docs/content/pages/protocols/portal/client-server.mdx`](docs/content/pages/protocols/portal/client-server.mdx).

## Next

- The docs site has a quickstart:
  [`docs/content/pages/tutorials/first-agent.mdx`](docs/content/pages/tutorials/first-agent.mdx). To
  read the site locally, run `cd docs && bun run dev` and open
  `http://localhost:3001/docs`.
- The [aex README](https://github.com/5d-tech/packages/blob/main/cli/README.md)
  lists every `aex` command and option.
- [5d-tech/agents](https://github.com/5d-tech/agents) has complete agents.
  Clone it, run `bun install`, then for example `(cd chess && bun run build)`
  and `aex run chess`.
