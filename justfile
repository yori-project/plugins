check:
    cargo fmt --all --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    cargo build --locked
    target/debug/registry validate . target/catalog.json

# The isolated builder's own tests, which need its sandbox: Bubblewrap and `rustup target add wasm32-wasip1`.
builder-check:
    cargo test --locked --bin registry sandbox -- --ignored
    cargo test --locked --test reproduce -- --ignored

# Rebuild a plugin from a clone of its source, as pinned by a catalogue commit. Run from main, never from a pull request's checkout.
reproduce id source commit="HEAD" out="target/reproduced":
    cargo build --locked
    target/debug/registry reproduce {{ quote(id) }} {{ quote(source) }} {{ quote(out) }} {{ quote(commit) }}
