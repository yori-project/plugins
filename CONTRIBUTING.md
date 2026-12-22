# Submit an extension

Most plugins should be [portable](docs/portable.md): one Rust module for
Mac and Linux with no Apple signing. Follow that guide from start to
finish. The rest of this page covers native Apple silicon releases, and
its limits on text, images and listings apply to both.

## Native releases

Prepare a public, stable GitHub release in your own repository. Use a
canonical tag such as `v1.2.3`, with three decimal u32 components and no
leading zeros. Never replace assets in place. Use a new tag for every
change. Include the following uploaded assets.

- `yori-panel-aarch64-apple-darwin.json`, a publisher-signed API 4 manifest
  up to 256 KiB. Use the publisher tool described in the Yori app's
  panel release guide. Sign exact UTF-8 JSON with Ed25519 and the
  `yori-panel-release-v1\n` domain. The envelope contains the 32-byte
  public key and 64-byte signature as integer arrays and the payload as
  a string. The fingerprint is lowercase SHA-256 over key bytes followed
  by exact payload bytes.
- The manifest's prebuilt Apple silicon executable, at most 2 MiB,
  named with the suffix `-aarch64-apple-darwin`. Supply a signed,
  notarised thin arm64 Mach-O. Automated checks screen its structure
  and digest. The app performs the platform trust and sandbox checks.
- `README.md` up to 16 KiB. Use short Markdown headings, paragraphs,
  bullets and plain text. Avoid HTML, external images and active content.
  Include public release notes in the GitHub release body, up to 4 KiB.
- One to three consecutive `screenshot-1.png`, `screenshot-2.png`,
  `screenshot-3.png` assets. Each must be a static RGB8 or RGBA8 PNG,
  at most 256 KiB and 2048 × 2048 with at least one visible pixel after
  transparency expansion, including tRNS. Decoder ceiling is 16 MiB plus
  64 KiB. The entire registry shares a 16 Mi pixel budget (16,777,216),
  a 2 MiB serialized catalog limit and 128 unique ids and repositories.
  Use small images of invented examples with no private content.

To generate a draft offline, place the exact uploaded files together
in a directory. Add `RELEASE-NOTES.md` there as a local copy of the
GitHub release body. Preserve its UTF-8 bytes, including line endings
and the presence or absence of a trailing newline. Upload the notes as
the release body only. Check the published body before submitting.

```sh
cargo build --locked
target/debug/registry candidate path/to/assets "Publisher" "Short description" > target/plugin.toml
```

The command checks
the signed manifest, executable structure and digest, text and images.
It cannot confirm Apple trust, GitHub contents or registry approval.

Copy the draft or use the [example format](drafts/notebook/plugin.toml) for
`community/<manifest-id>/plugin.toml`. Keep just this regular file,
at most 4096 bytes. Use the lowercase, canonical GitHub repository URL
without a trailing slash, a short public publisher name (60 printable
ASCII bytes) and description (180 printable ASCII bytes). Match the tag,
id, repository and signed fingerprint. Pin lowercase SHA-256 of the
exact README bytes, UTF-8 release body including line endings, and each
screenshot in order. No redirection URLs, scripts, binaries, secrets,
extra fields or approval flags.

Run `cargo run --locked -- validate . target/catalog.json`. Open a PR
describing behavior, permission use and refusal, publisher identity
and asset provenance. Yori maintainers alone submit to `official/`.
Listing does not approve an installation. Reviewers verify ownership
and rights to the submitted content separately.
