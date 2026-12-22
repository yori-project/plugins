# Stage a portable panel locally

[Gate M10f](gates/M10f.md) · T10f.10 · 22 December 2026

Try a submodule-based review of a single plugin. Each run creates its own
disposable publisher and catalogue keys. No private key is written to
disk. No command in the validator builds submitted code, downloads a Git
dependency or publishes a release. Production validation rejects the
portable manifest.

## Review a source or update it

1. Follow the [source guide](../sources/README.md) to register
   `sources/<id>` with a public HTTPS GitHub URL ending in `.git`. Keep
   the submodule name equal to the path. For an update, review the diff
   from the last pin and move the gitlink to the reviewed commit.
2. Review the source, lockfile, build scripts, permissions and preview.
   Use the version from the root Cargo package. Require a new version
   for changes. Check the first numbered screenshot, README and release
   notes under `release/` at that commit.
3. Reproduce the module in a clean, isolated builder with no credentials.
   Keep this separate from signing. Cargo can execute build scripts and
   procedural macros even when building for Wasm.
4. Commit the submodule pointer and
   [review record](../drafts/notebook/portable.toml) together under
   `drafts/<id>/portable.toml`. Record the canonical repository without
   the `.git` suffix, full commit, version with a leading v, SHA-256 and
   permissions. Only maintainers assign official status. Review any
   changes to the publisher and permissions before accepting an update.

## Reproduce the Notebook example

Start in the catalogue root with the reviewed submodule initialised.
Use Rust 1.99.1 with the wasm32-wasip1 standard library installed and
locked dependencies cached. The plugin has its own workspace and API
crate. Export the entire commit, then invoke Cargo inside the export.
Run only after source review on a disposable builder.

```sh
work=$(mktemp -d)
source_commit=$(git rev-parse HEAD:sources/notebook)
mkdir "$work/first" "$work/second"
git -C sources/notebook archive "$source_commit" | tar -xf - -C "$work/first"
git -C sources/notebook archive "$source_commit" | tar -xf - -C "$work/second"
```

Run the following in each export, changing `first` to `second` for the
second build. Remap the dependency cache and source directory so the
module contains no builder-specific paths.

```sh
(
  cd "$work/first" &&
  CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$(pwd -P)=/src" \
    cargo build --locked --offline --release --target wasm32-wasip1
)
```

Compare both files and confirm the independently reviewed digest.
Supply only a regular module file to the offline staging command.
Run it from the trusted catalogue checkout. The source argument can
also be a standalone local Git clone containing the reviewed commit.

```sh
asset=target/wasm32-wasip1/release/yori-notebook-plugin.wasm
cmp "$work/first/$asset" "$work/second/$asset"
shasum -a 256 "$work/first/$asset"
cargo run --offline --locked -- portable-demo notebook sources/notebook "$work/first/$asset" "$work/fixture"
```

## Review the handoff

The command reads the catalogue HEAD once, checks the committed
submodule path, URL, source revision and version, and verifies the
prebuilt module header, length and digest. The digest records the
reviewer's build result. The command itself cannot prove that the
module came from source. Full Wasm validation belongs to the runtime.

Use a fresh private output directory. Treat any partial pending
directory as failed. Compare the printed checksums to the staged
files before independently pinning `root.json` and `packages.json` in
the harness. Install only in a disposable test home.

- `panel-v4.wasm` is the guest for both platforms. Its signed manifest
  binds the reviewed source, module, scopes and version.
- `catalog.json` contains the signed release and preview metadata.
- Test policy responses in sequence. `listed.json` lists the plugin
  without approval, `approvals.json` approves the exact release, and
  `blocked.json` blocks both its fingerprint and the module digest.

Each invocation creates fresh identities. These fixtures cannot test
publisher continuity across runs or grant access to native private data.
The current rehearsal covers one plugin and its first screenshot.
