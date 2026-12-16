<img src="data/io.github.errusso.Folivox.svg" width="96" alt="">

# Folivox

[![CI](https://github.com/ErRusso/folivox/actions/workflows/ci.yml/badge.svg)](https://github.com/ErRusso/folivox/actions/workflows/ci.yml)
[![Debian package](https://github.com/ErRusso/folivox/actions/workflows/deb.yml/badge.svg)](https://github.com/ErRusso/folivox/actions/workflows/deb.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](COPYING)

Read e-books, or let them read to you. Folivox is a fork of
[Foliate](https://github.com/johnfactotum/foliate) by John Factotum, with local AI
voices.

![Folivox reads a book and highlights the sentence](data/screenshots/folivox.png)

## Download

Get the Debian package from the
[latest release](https://github.com/ErRusso/folivox/releases/latest). It needs
Ubuntu 25.10 or later, or another system with GJS 1.82 and libadwaita 1.8.

## Run

```
git clone --recurse-submodules https://github.com/ErRusso/folivox.git
cd folivox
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
- Snap: does not build yet. The app needs newer libraries than the Snap runtime
  with WebKitGTK has. `snapcraft.yaml` is ready for when that runtime exists.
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

## Contribute

See [CONTRIBUTING.md](CONTRIBUTING.md). Questions are in the [FAQ](docs/faq.md) and
[troubleshooting](docs/troubleshooting.md).

## Licenses

Folivox is GPL-3.0-or-later, as Foliate. It uses
[foliate-js](https://github.com/johnfactotum/foliate-js) (MIT),
[Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) (Apache-2.0),
[Piper voices](https://huggingface.co/rhasspy/piper-voices) (a license for each voice),
ONNX Runtime (MIT) and espeak-ng (GPL-3.0).
