# Folivox

Read e-books, or let them read to you. Folivox is a fork of
[Foliate](https://github.com/johnfactotum/foliate) by John Factotum, with local AI
voices. License: GPL-3.0-or-later, as Foliate.

## Run

```
./run.sh
```

It needs what Foliate needs, plus `cargo`, `espeak-ng` and `curl`.

## Install and package

```
meson setup build
sudo ninja -C build install
```

The build needs the network: cargo downloads crates, ONNX Runtime and the
Japanese dictionary. It needs Rust 1.92 or later.

- Flatpak: `flatpak-builder --user --install --force-clean build-flatpak io.github.errusso.Folivox.json`
- Snap: `snapcraft`
- Debian: `dpkg-buildpackage -us -uc`. If your `rustc` package is older than
  1.92, install Rust with `rustup` and add `-d`.

These builds are for your own use. Flathub and Debian do not allow downloads
during a build.

## Listen

The player bar is under the book. Play starts at the page on screen.
`Ctrl`+`Shift`+`Space` plays and pauses. The headphones button hides the bar.

The voice button holds language, model, voice and speed.
A voice is downloaded the first time you use it (Kokoro: about 325 MB once,
then 0.5 MB for each voice; Piper: 20 to 130 MB for each voice).

## Voices

- **Kokoro**: English, Spanish, French, Hindi, Italian, Japanese, Portuguese
  (Brazil) and Chinese.
- **Piper**: many more, such as Russian and German.

Each voice has its own license. Look at its model card before you publish audio.

## Limits

- Japanese and Chinese: a word with several readings can be read wrongly.
- Chinese: English words inside the text are read poorly.
- Piper voices with several speakers are not listed.

## Test

```
cd tts-engine
cargo test
cargo build --release
FOLIVOX_TTS_ENGINE=$PWD/target/release/folivox-tts gjs -m test-client.js
```
