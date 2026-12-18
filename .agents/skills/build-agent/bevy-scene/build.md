# Building the game into a scene

Run these from `game/`. The output folder `../scene/dist` is what the agent
installs with `show_scene` `path` = `scene/dist`. Turn the steps into a script
for your project once they work for you.

## 0. Tools (once)

```sh
rustup toolchain install nightly
rustup target add wasm32-unknown-unknown
rustup +nightly target add wasm32-unknown-unknown
rustup +nightly component add rust-src
cargo install wasm-bindgen-cli --version 0.2.129   # MUST equal the pin in Cargo.toml
brew install binaryen                               # wasm-opt (or your OS package)
```

## 1. Compile to wasm

Nightly rebuilds std without panic locations and panic machinery, a large
size win:

```sh
RUSTFLAGS="-Zlocation-detail=none -Zunstable-options -Cpanic=immediate-abort" \
  cargo +nightly build --release --target wasm32-unknown-unknown \
  --target-dir target/nightly -Zbuild-std=std,panic_abort
# → target/nightly/wasm32-unknown-unknown/release/game.wasm
```

On stable (bigger output): `cargo build --release --target wasm32-unknown-unknown`
→ `target/wasm32-unknown-unknown/release/game.wasm`.

**Never add `-Zfmt-debug=none`**: shader code formats with Debug, and the
world silently stops rendering.

## 2. Bindings

```sh
rm -rf ../scene/dist && mkdir -p ../scene/dist
wasm-bindgen --target web --no-typescript --out-dir ../scene/dist --out-name game \
  target/nightly/wasm32-unknown-unknown/release/game.wasm
```

## 3. Shrink

```sh
wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int \
  --enable-sign-ext --enable-reference-types --enable-mutable-globals \
  ../scene/dist/game_bg.wasm -o ../scene/dist/game_bg.wasm
```

## 4. Gzip under a .wasm name

The harness publishes the wasm as a session file, and the person downloads
it every time a chat opens the scene, so smaller loads faster. `.gz` is not a
scene file type. `web/app.js` fetches `game_bg.gz.wasm` and decompresses it
with `DecompressionStream`.

```sh
gzip -9 -n -c ../scene/dist/game_bg.wasm > ../scene/dist/game_bg.gz.wasm
rm ../scene/dist/game_bg.wasm
```

## 5. The page

```sh
cp web/index.html web/*.js ../scene/dist/
find ../scene/dist -name '.*' -delete      # dot-files can invalidate a bundle
```

A scene bundle may hold only one `.html` file (its entry).

## 6. Check

```sh
grep -rEl '\beval\(|new Function\(' ../scene/dist --include='*.js'   # must print nothing
du -sh ../scene/dist; find ../scene/dist -type f | wc -l            # aim for under 8 MiB; at most 512 files
```

The template built this way came to about 3.5 MiB (11.8 MiB of wasm before
gzip).

## 7. Try it

- Without an agent: serve `../scene/dist` with any static server and open it.
  With no host, the page's bridge runs the dev stub and answers with
  `web/mock.js`.
- For real: `aex run .. --web` from `game/`, reload once (replay), and
  decline the scene once.
