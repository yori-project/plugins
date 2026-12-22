# Portable panels

[Gate M10f](gates/M10f.md) · T10f.11

A portable panel is one Rust program compiled to Wasm. The same file runs
on Mac and Linux inside Yori's own runner and sandbox, so its author
needs no Apple account, signature or notarisation. The author signs the
release description with their own key. Yori's maintainers review the
source and decide on approval separately.

| Step | Who | Where |
| --- | --- | --- |
| Build and sign the release | Author | Their own machine |
| Validate the listing | Automatic check | Reads public files, builds nothing |
| Read and reproduce the source | Maintainer | A machine with no credentials |
| Approve, withdraw or block | Maintainer | The protected signing environment |

A passing validation shows only that the publisher claims a source. The
reproduction shows that the module came from it.

## Publish a portable plugin

You need x86-64 Linux with Bubblewrap for the final build. A virtual
machine is fine. Cargo mixes the build machine's type into the module, so
a Mac produces a working module with a different digest.

1. Write the panel with API 4. Notebook is the worked example. Commit
   `Cargo.lock`. Use only crates.io dependencies and crates inside your
   repository, one program in the root package, no `.cargo` folder and no
   links or submodules.
2. In a checkout of this repository run `rustup target add wasm32-wasip1`,
   then build your commit. The output folder must not exist yet.

   ```sh
   cargo build --locked
   target/debug/registry build ../my-plugin "$(git -C ../my-plugin rev-parse HEAD)" ../release
   ```

   This builds twice without a network, refuses builds that differ and
   prints the digest of `panel-v4.wasm`.
3. Create a publisher key once and back it up offline. Every update must
   use it. With another key Yori treats the plugin as a different
   publisher and refuses the update.
4. Write `payload.json` with exactly these fields, then sign it with the
   publisher tool described in the Yori app's panel release guide. Save
   the result as `yori-panel-wasm32-wasip1.json`.

   ```json
   {"api":4,"id":"my-plugin","name":"My plugin",
    "repository":"https://github.com/me/my-plugin","version":"v1.0.0",
    "target":"wasm32-wasip1","asset":"panel-v4.wasm",
    "source":"<full commit>","digest":"<sha256>","scopes":["storage"]}
   ```
5. Publish a GitHub release tagged with that version. Attach
   `panel-v4.wasm`, the signed file, `README.md` and `screenshot-1.png`.
   Put the release notes in the release body. The version must match the
   root package in `Cargo.toml`. Never replace a published file.
6. Generate your listing from a folder with the same files plus
   `RELEASE-NOTES.md`.

   ```sh
   mkdir -p community/my-plugin
   target/debug/registry candidate ../release "Me" "What it does" > community/my-plugin/plugin.toml
   ```
7. Add your source as a submodule at the released commit and commit both
   together. Then open a pull request.

   ```sh
   git submodule add --name sources/my-plugin https://github.com/me/my-plugin.git sources/my-plugin
   git -C sources/my-plugin checkout <full commit>
   git add sources/my-plugin community/my-plugin
   ```

For an update repeat steps 2 and 4–6 with a higher version and the same
key. Then move the existing submodule instead of adding one:

```sh
git submodule update --init -- sources/my-plugin
git -C sources/my-plugin fetch origin
git -C sources/my-plugin checkout <new commit>
git add sources/my-plugin community/my-plugin
```

People can also install a release by its GitHub URL without a listing,
after an explicit warning.

## Review a portable plugin

**Never check out the pull request.** Its copy of these tools would run
on your machine. Stay on the current `main` and let the tool read the
request's commit.

1. Read the source at the pinned commit, or the diff from the last pin.
   Include `Cargo.lock`, build scripts, procedural macros and the reason
   for each permission.
2. On x86-64 Linux with no credentials and no signing key, fetch the
   request and a plain clone of the plugin, then reproduce it.

   ```sh
   git switch main && git pull
   git fetch origin refs/pull/<number>/head
   git clone --no-checkout https://github.com/me/my-plugin.git ../review
   just reproduce my-plugin ../review "$(git rev-parse FETCH_HEAD)"
   ```

   This fails unless the source is that commit and version and two
   isolated builds both match the pinned digest.
3. Only after it passes, follow the [operator guide](operator.md) to
   approve the exact fingerprint. Blocking never needs a reproduction.

The builder reads raw Git objects, so the source's own Git settings
cannot change what is built. It uses this repository's pinned Rust
toolchain and ignores the plugin's. Submitted code runs only with no
network, terminal, home folder or environment, and a read-only source. Cargo's
download step alone has a network, and no submitted code runs in it.

## Rehearse in the test harness

`registry portable-demo <id> <source> <module> <new folder>` makes a
signed catalogue for the app's test harness from
`drafts/<id>/portable.toml`. Its keys exist only for that run and are
never written down, so no released app trusts it. For Notebook:

```sh
git submodule update --init -- sources/notebook
just reproduce notebook sources/notebook
target/debug/registry portable-demo notebook sources/notebook target/reproduced/panel-v4.wasm target/fixture
```

`listed.json`, `approvals.json` and `blocked.json` are the three policy
answers to try in turn. Pin the printed checksums of `root.json` and
`packages.json` when building the harness.
