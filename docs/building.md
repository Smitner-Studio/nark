# Build and test

`scripts/setup.sh` is these three: `scripts/build.sh`, `scripts/bundle.sh` (makes and signs the app in
`target/`) and `scripts/install.sh`. To test:

```sh
scripts/build.sh
scripts/build.sh test --locked --workspace
target/debug/nark --selftest crates/nark/test/page.png target/selftest
```

The last works the app from inside without a window, and draws what it shows into `target/selftest`:
the layer, the small window in each of its states, and the notices. Limits for a busy machine, and how
to build with a compiler from Nix, stand at the top of `scripts/build.sh`.

- `crates/marks` draws the marks and finds the edges.
- `crates/flow` is what the app does, without any window.
- `crates/agents` tells the agents.
- `crates/seen` is what a person sees of a text; nothing else goes to an agent.
- `crates/nark` is the Mac app.
