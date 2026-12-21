# Registry verification on dev

20 December 2026 · [Gate](gates/M10f.md) · [Design](designs/registry.md)

The initial checkout had no validator, operator or listings. The first
registry tests failed on missing modules. Later negative cases reproduced
acceptance of invisible RGBA and tRNS images, cumulative image overflow
and an absent registry tree. The Git-object intake test failed before
the command existed.

## Default checks

Run `just check`. Formatting, Clippy with warnings denied, six unit
tests and five CLI tests passed. Default coverage includes transparent
RGB and RGBA, visible pixels, four versus five compressed 2048-square
images across two entries, unsafe roots and malformed TOML, executable
headers, exact withdrawal, block persistence, duplicate issuance, altered
catalog and Git mode isolation. Production validation produced `[]`.
Both workflow files passed actionlint 1.7.7 locally.
The public staging and PR jobs have not been run on GitHub.

On 21 December three CLI regressions failed before the staging fixes.
A second initialization succeeded under a different output name. A
backward clock and a pending directory collision each consumed the only
successor. All three now pass, including a retry with the original
checkpoint and distinct dotted output names. The separate offline test
also passed in a fresh directory with a throwaway test authority. It
produced seven policy and catalog pairs using the existing sample files.
No production key, hosting or native platform validation was involved.

## Compiled offline acceptance

The additional test requires explicit synthetic inputs. It never
executes the release. In a private scratch build prepare the following
under ignored `target/sample/` using independently reproduced binaries
and a throwaway publisher key. Keep the operator seed outside source.

- Supply the two API 4 Notebook manifests as
  `notebook-x86_64-unknown-linux-musl.json` and
  `notebook-aarch64-apple-darwin.json`, with their matching executable
  basenames as named by each signed manifest. Supply `update.json`
  for the same Linux publisher at a higher test version with different
  executable bytes. Supply `notebook.png` from invented test content.
- Follow the same [asset limits](../CONTRIBUTING.md) as real submissions,
  including visible pixels after tRNS expansion, 256 KiB per static
  RGB8 or RGBA8 PNG, 2048 × 2048 max and 16 Mi pixels in total.
- Set `TEST_AUTHORITY` to the path of an independent raw 32-byte
  **test-only** seed. Run
  `cargo test --locked stage_sample -- --ignored` with a fresh
  `target/proof` destination. Never stage or distribute those outputs.

This check passed with actual compiled Linux and Apple silicon files and
simulated GitHub metadata, tag assets, notes and publisher signatures.
The test writes proposed PR references, checks each asset fails on byte
changes, rejects Linux for Mac distribution and validates the arm64
executable structure without platform trust claims. The signed Linux
catalog pairs for listing, approval, replacement and blocking matched
the scratch app inputs byte-for-byte. The same host process loaded
each generation, preserved a draft across replacement, previewed reports
and refused the blocked release after offline restart.

Independent reviews covered the design and implementation including
rollback, single-use signing, protected PR input, PNG compatibility and
withdrawal when a release has vanished. Registry setup, public delivery,
live release, native Mac acceptance and real key provisioning remain
outside this offline check.

## Distribution preparation · 21 December 2026

The new CLI tests caught missing public verification and acceptance of
approval with a publisher key identical to the policy authority. Local
Git intake also passed with an empty commit and a README-only tree.
The candidate test confirmed exact pins and refused a changed executable
and a missing screenshot. Seven default unit tests and eight CLI tests
passed, along with formatting, Clippy and actionlint. The opt-in compiled
Linux fixture above was outside this run.

An offline rehearsal used a locally compiled arm64 Notebook candidate,
a disposable publisher signature, real candidate metadata and a
simulated GitHub listing. Draft hashes matched independent SHA-256
measurements. A separate test authority signed six generations covering
empty bootstrap, unlisted approval, listing, withdrawal, block and renewal.
Public verification passed on each pair. Reapproval after renewal failed.
Reusing the publisher key for the authority rejected both approval and
listing while allowing an emergency block. No GitHub job, public upload,
production key or Apple trust decision was involved.
