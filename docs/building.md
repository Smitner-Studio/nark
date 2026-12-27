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

All but the Mac app itself needs no Mac. `scripts/libs.sh` checks the format of all code, and runs
clippy and the tests of the other four; without a cargo it takes the one in `flake.nix`. On Linux clippy
reads the app as well, for which `rustup target add aarch64-apple-darwin` is enough. That finds what does
not fit together. Whether it works, only a Mac can say.

`task film`, with [Task](https://taskfile.dev), lets the built app draw its two short films, each as a GIF and
an MP4, into `target/film`; it needs ffmpeg. `write.gif` is the front page's `docs/tell.gif`, and `hover.gif` its `docs/hover.gif`. Their page,
`crates/nark/test/shop.png`, is drawn by the example `proof` of `crates/marks`.

- `crates/marks` draws the marks and finds the edges.
- `crates/flow` is what the app does, without any window.
- `crates/agents` tells the agents.
- `crates/seen` is what a person sees of a text; nothing else goes to an agent.
- `crates/nark` is the Mac app. Where to look in it:
  - **The key:** `hotkey.rs` hears it. `app.rs` hands it to the flow and does what the flow says; the menu
    and the small window are there as well.
  - **What it does to your Mac** is all in `outside.rs`: the picture, the layer over the screen, the clipboard,
    the notice. The self-test puts a page there, and so works the app itself.
  - **The layer** over the screen: `layer.rs`, on it the button (`button.rs`) and the open comment
    (`note.rs`); what moves stands in `motion.rs`. `guard.rs` sees to it that the layer never stays.
  - **The picture:** `capture.rs` takes it, and `clients.rs` knows the programs that must never be in one.
    `finish.rs` makes the finished one and puts it on the clipboard.
  - **The letter:** `crates/flow` writes it, `crates/agents` hands it over, and `teller.rs` is what one sees
    and hears of that.
  - Drawing is in `look.rs`, `paint.rs`, `letters.rs` and `sign.rs`; the self-test in `selftest.rs`,
    `walk.rs` and `scripts.rs`. It is part of the app on purpose: only the signed app has the hardened
    runtime, so only there does it prove anything about it.
- `crates/wayland` is the beginning of Nark on Linux, with a workspace of its own: `nark-linux` takes a
  picture of the screen through the desktop portal, puts the layer over it, and leaves the finished
  picture on the clipboard. If `~/.config/nark/agents.json` names an agent, that one gets the letter,
  and notices of the desk say when it was told and when it has read it. It needs `wl-copy` of
  wl-clipboard and is meant for a key of the desk; `task package` builds it as a package for Nix.
  `task still` photographs the layer, `task hand` works it, and `task whole` goes from the screen to the
  clipboard, all on a desk without a monitor; they need Linux and Nix.
