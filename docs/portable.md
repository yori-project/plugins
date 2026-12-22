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

1. [Write the panel](write-a-panel.md). Commit
   `Cargo.lock`. Every `Cargo.toml` may name only crates.io dependencies
   and crates inside your repository. Keep one program in the root package,
   no `.cargo` folder and no links or submodules.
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
   publisher and refuses the update. The key is 32 random bytes, and only
   its owner may read it.

   ```sh
   (umask 077 && openssl rand -out publisher.seed 32)
   ```
4. Write `payload.json` with exactly these fields, then sign it with the
   `panel-catalog` tool from the Yori app's repository. Its
   [release guide](https://github.com/yori-project/yori/blob/main/crates/app/panels/README.md)
   says how to build it. The key is read from standard input.

   ```sh
   panel-catalog seal payload.json < publisher.seed > yori-panel-wasm32-wasip1.json
   ```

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
   isolated builds both match the pinned digest. A refused build leaves
   nothing behind, so fix the cause and run it again. When it passes, the
   output folder holds the module and `reproduction.json`, and the last
   line printed is the hash of that record. Write the hash down there. For
   a release without a listing, use
   `registry reproduce-release <signed file> <clone> <new folder>`.
3. On your own machine, which holds the reviewer key and never builds
   submissions, attest what you saw. Take the record's hash from step 2,
   never from the author or the pull request.

   ```sh
   target/debug/registry attest release.json reproduced <record hash> "$reviewer" < reviewer.seed > attestation.json
   ```
4. Follow the [operator guide](operator.md) to approve the exact
   fingerprint with that attestation within seven days. Blocking and
   withdrawing never need one.

The attestation is your word that you ran the build and that it matched.
It is refused if it covers another release, source or digest, is older
than seven days or was signed by the publisher's or the policy's own key.

The builder reads raw Git objects, so the source's own Git settings
cannot change what is built. It uses this repository's pinned Rust
toolchain and ignores the plugin's. Submitted code runs only with no
network, terminal, home folder or environment, and a read-only source. Cargo's
download step alone has a network, and no submitted code runs in it.

Each step is also limited: 15 minutes, 4 GiB of memory including every
file it writes, 1,024 processes and 4 MiB of log. This needs a systemd
user session, as on a normal Linux login. Where the limits cannot be set,
nothing is built. `just builder-check` tests them with hostile builds.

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

The folders `listed`, `approved` and `blocked` are the three answers of
the public directory, to try in turn. Pin the SHA-256 of `root.json` and
`packages.json` when building the harness.

To rehearse the real path instead, with a listing, two versions and your
own disposable keys, work in a scratch clone of this repository:

1. Put each release's files in `releases/<owner>/<repository>/<tag>/`,
   with its `RELEASE-NOTES.md`. This folder stands in for GitHub.
2. Commit the listing and source as in **Publish a portable plugin**, then
   validate that commit with
   `registry rehearse releases . <catalog file> HEAD`.
3. Reproduce, attest and stage as a reviewer and operator would. Name the
   pairs `listed`, `approved`, `updated` and `blocked`.
4. `registry pack <policy public key> releases <new folder> listed approved updated blocked`
   writes the harness's input.
