# Contributing to Folivox

Folivox is a fork of [Foliate](https://github.com/johnfactotum/foliate). If a bug also
happens in Foliate, report it there.

## Setup

```
git clone --recurse-submodules https://github.com/ErRusso/folivox.git
cd folivox
npm ci
./run.sh
```

You need `gjs`, GTK 4, libadwaita, `webkitgtk-6.0`, `cargo` (Rust 1.92 or later),
`espeak-ng` and `curl`. Building the engine also needs `cmake` and the ALSA headers.

## Rules

- `main` takes changes through pull requests only. The checks must pass.
- Keep one topic in each pull request.
- Write commit messages in the imperative: "Add", "Fix", "Remove".
- JavaScript: 4 spaces, single quotes, no semicolons. `npm run lint` checks this.
- Rust: run the commands below.
- Do not edit `src/foliate-js`. It is a submodule.

## Checks

```
npm run lint
cd tts-engine
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

With sound and a downloaded voice, also run the client test:

```
cargo build --release
FOLIVOX_TTS_ENGINE=$PWD/target/release/folivox-tts gjs -m test-client.js
```

Say in the pull request what you tried in the app.

## Updating foliate-js

`src/reader/narration.js` uses internals of `tts.js`. After an update, listen to a
book: play, pause, skip, and go back across a chapter start.

## Translations

The files are in `po/`. The template is `po/io.github.errusso.Folivox.pot`.
