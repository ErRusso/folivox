# Builds the voice engine with cargo. Cargo downloads its crates, ONNX Runtime
# and the Japanese dictionary, so this step needs the network.
custom_target('folivox-tts',
    output: 'folivox-tts',
    command: [
        find_program('sh'), '-c',
        'CARGO_TARGET_DIR="$2" "$0" build --release --locked --manifest-path "$1" && cp "$2/release/folivox-tts" "$3"',
        find_program('cargo'),
        meson.current_source_dir() / 'Cargo.toml',
        meson.current_build_dir() / 'target',
        '@OUTPUT@',
    ],
    console: true,
    build_by_default: true,
    build_always_stale: true,
    install: true,
    install_dir: get_option('bindir'),
)
