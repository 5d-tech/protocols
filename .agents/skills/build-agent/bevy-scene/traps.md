# Bevy-in-a-scene traps

Found building a road-trip game (Bevy 0.20, wasm32, WebGL2). Each one cost
real time.

## Size

| Step | Effect |
|---|---|
| `default-features = false` + hand-picked features | the largest single win |
| `opt-level = "z"`, `lto`, `codegen-units = 1`, `panic = "abort"`, `strip` | |
| nightly `-Zbuild-std=std,panic_abort`, `-Zlocation-detail=none`, `-Cpanic=immediate-abort` | removes panic strings and machinery |
| `wasm-opt -Oz` | |
| gzip the wasm, ship as `*.gz.wasm`, decompress with `DecompressionStream` | 11.8 MiB raw → 3.5 MiB shipped |

- A host need not compress what it serves, so ship compressed bytes
  yourself. `.gz` is not a scene type, hence the `.wasm` name.
- Keep a budget (8 MiB; see build.md) so the scene still loads quickly once
  assets are added.

## Silent failures

- **`-Zfmt-debug=none` breaks rendering with no error.** Shader code formats
  with Debug. Never add it.
- `bevy_log` is not in the feature list, so render errors are silent. When
  the world is blank, add `bevy_log` temporarily, rebuild, read the console.
- Bevy's winit loop throws "Using exceptions for control flow" on purpose.
  `app.js` swallows exactly that message. Anything else is a real failure:
  show a friendly message in the page.

## Assets

- `.glb`/`.gltf` are not scene file types, and gltf support costs bytes.
  Build meshes in code. For a few hand-made models, export vertex data to
  `.json` and build the `Mesh` from it.
- Textures: `.png`, `.webp`, `.jpg` are allowed. Load them through the page
  if needed (e.g. a canvas drawn in JS passed as RGBA bytes, as the road-trip
  game's billboards do) to avoid pulling in image decoders.
- Tonemapping LUTs need `ktx2`/`zstd`: the template turns tonemapping off.
- Audio: Bevy audio costs bytes. Web Audio in `app.js` is lighter.

## Versions

- `wasm-bindgen` in Cargo.toml must equal the CLI version exactly
  (`=0.2.129` with CLI 0.2.129). A mismatch fails at bindgen time.
- WebGL2 only (`webgl2` feature). Do not assume WebGPU in a scene frame.

## Input and the page

- `prevent_default_event_handling: false` keeps browser keys and lets HTML
  buttons over the canvas work.
- Touch: add on-screen controls in HTML. Phones are a real target.
- Bevy keeps rendering while the scene is hidden; browsers throttle
  `requestAnimationFrame` in hidden frames, which is usually enough.

## Testing

- `cargo test` covers pure logic (layout, command parsing). Keep game rules
  in plain functions so they are testable natively.
- Headless Chrome renders WebGL with SwiftShader: slow and not
  representative. Check frame rate on a real GPU and a real phone.
- The dev stub (open the page with no host) tests the page with a mock agent;
  `aex run --web` tests the real thing. Real model turns took 27 s to 2 min in
  the road-trip game: design the waiting.
