# Operator acceptance tests

Run `cargo test --locked`. The tests exercise the public command in a
private temporary workspace with synthetic credentials. They never
publish. See [verification](../docs/verification.md) for the separate
compiled sample.
