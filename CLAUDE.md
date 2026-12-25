# Duck Surgeon: notes for Claude

- `crates/duck-core` is the DSP (no plugin or GUI code), `crates/duck-plugin` the VST3/CLAP
  and the vizia editor.
- Commits: only when asked, no Claude attribution, author email from `git config user.email`.
- Parameter IDs, types, enum orders and the order of the factory curves are frozen: see
  `crates/duck-plugin/src/compat.rs`.
- Nothing on the audio thread may allocate, lock or add latency.
- To see the UI: build with `--features demo` and set `DUCK_SNAPSHOT` (see
  `widgets/snapshot.rs`).

```sh
cargo fmt && cargo clippy --workspace --all-targets --features duck_plugin/demo -- -D warnings && cargo test --workspace
./scripts/validate.sh        # after bundling: clap-validator and pluginval
```
