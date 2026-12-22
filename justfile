check:
    cargo fmt --all --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    cargo build --locked
    target/debug/registry validate . target/catalog.json

# The isolated builder's own tests, which need its sandbox: Bubblewrap and `rustup target add wasm32-wasip1`.
builder-check:
    cargo test --locked --test reproduce -- --ignored

# Rebuild a listed or drafted plugin from its pinned source. Never run this where a key is.
reproduce id out="target/reproduced":
    cargo build --locked
    target/debug/registry reproduce {{ quote(id) }} {{ quote("sources" / id) }} {{ quote(out) }}
