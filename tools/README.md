# Tools

Build, test, and release helpers for the repository. Run them through the
dispatcher at the root, which lists everything when called without arguments:

```bash
./fc
./fc test
./fc healthcheck web
```

| Tool | What it does |
| --- | --- |
| `build_web` | Builds the npm package with wasm-pack into `platforms/web/pkg` (`--debug` for a debug build) |
| `build_py` | Builds Python wheels with maturin |
| `build_ios` | Builds the iOS xcframework and regenerates the Swift bindings |
| `build_android` | Builds the Android `.so` per ABI and regenerates the Kotlin bindings |
| `sync_js` | Syncs the JavaScript lockfiles to the published package floor |
| `check` | Pre-push validator: formatting, clippy, tests, and lockfile checks |
| `clippy` | Formats, then runs clippy across the workspace (`fix` to autofix) |
| `test` | Runs clippy, every workspace test, and the crate doctests |
| `coverage` | Runs `cargo llvm-cov` for the workspace |
| `healthcheck` | Runs the platform healthchecks (`web`, `py`, `ios`, `android`, or all) |
| `run_web` | Serves the web examples (`gallery`, `repl`, or `visual`) |
| `run_py` | Builds the wheel into a venv and runs a Python example |
| `run_docs` | Serves the documentation website (`preview` for the built site) |
| `capture` | Captures tutorial figures and playground thumbnails as WebP, and records the README's playground animations |
| `playground_demos` | Builds the Rust program of each playground demo and runs it headless into a `TextureTarget` |
| `example` | Interactive picker for the Rust examples |
| `bump_version` | Bumps the crate version across every manifest and badge |
| `signatures` | Compares `generated/signatures.txt` with the last release tag's copy, and fails a patch release that removes or changes a line |
| `notices` | Writes `DEPENDENCY_NOTICES.md` with cargo-about, the license of every Rust crate the binary packages link |

`js/` holds the Node helpers behind `sync_js`, `capture`, `playground_demos` and the docs dependency gate.
`shell/` holds the bash functions the tools source, such as `stop_tree`.
The Rust modules that `build.rs` includes stay in `scripts/`.

The bash tools run on Linux CI with bash 5 and on a Mac with bash 3.2. In a UTF-8 locale,
bash 3.2 reads a non-ASCII byte right after `$NAME` as part of the name, so `"$PORT…"` fails
under `set -u` where `"${PORT}…"` works.
