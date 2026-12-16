# CLAUDE.md

Folivox: a fork of Foliate (GJS, GTK 4, libadwaita, WebKitGTK) with local AI voices.
The engine is Rust (`tts-engine/`, binary `folivox-tts`).

## Workflow

Work on a branch and open a pull request into `main`. Direct pushes are blocked.

## Commands

```bash
./run.sh          # build the engine and start the app
npm run lint
cd tts-engine && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked
```

## Map

- `src/player.js`: the player bar. `src/kokoro.js`: talks to the engine.
- `src/reader/narration.js`: sentences and chapter moves, on top of foliate-js `tts.js`.
- `tts-engine/src/`: `synth.rs` (Kokoro, Piper), `g2p/` (text to phonemes), `catalog.rs`
  (voice downloads with pinned revisions and checksums).

## Engine protocol

`folivox-tts serve` reads JSON lines: `{"cmd":"speak","id","ssml","voice","speed"}` and
`{"cmd":"stop"}`. It answers with `mark`, `end` and `error` events. Other commands:
`catalog`, `install VOICE`, `wav VOICE OUT.wav TEXT`. Voices live in
`~/.local/share/folivox` (override: `FOLIVOX_TTS_DATA`).

## Intentional behaviour

- Speech is made at speed 1.0 and then time-stretched (`tempo.rs`). Kokoro drops sounds
  at higher speeds.
- Moves in the book go through one queue (`Player.#move`), so fast key presses do not
  restart at the top of the page.
- Internal type names still start with `Foliate`, to keep updates from Foliate easy.
- Do not edit `src/foliate-js` (submodule).

## Testing the app

Unit tests do not cover the app. Drive it on a headless compositor with a null audio
sink, or try it by hand. Never say that audio is correct if nobody heard it.
