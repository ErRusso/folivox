#!/bin/sh
# Builds the voice engine and runs Folivox from the source tree.
set -eu
cd "$(dirname "$(readlink -f "$0")")"
cargo build --release --manifest-path tts-engine/Cargo.toml
glib-compile-schemas data
FOLIVOX_TTS_ENGINE="$PWD/tts-engine/target/release/folivox-tts" GSETTINGS_SCHEMA_DIR=data exec gjs -m src/main.js "$@"
