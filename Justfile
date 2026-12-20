set shell := ["bash", "-c"]

check:
    cargo check --workspace
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings

    cd web && RUSTC_BOOTSTRAP=1 cargo check --target wasm32-unknown-unknown -p lacuna-app

test *args:
    cargo test --workspace -- {{ args }}

build:
    cd web && RUSTC_BOOTSTRAP=1 trunk build --config trunk.toml

serve:
    cd web && RUSTC_BOOTSTRAP=1 trunk serve --config trunk.toml
