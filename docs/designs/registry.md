# Design T10f.7–9 · public registry and Extensions

Gate [M10f](../gates/M10f.md) · Built on dev 2026-12-20

## Promises

1. A PR supplies references only. The operator stages a deterministic
   bounded catalog from verified versioned API 4 assets. A listing,
   Yori maintenance, release approval and local grants are independent.
2. Only explicitly reviewed verified releases open. A known signed block
   survives rollback, offline restart, expiry and attempted withdrawal.
3. Failed updates preserve the previous install and snapshot. An update
   cannot silently change identity or inherit grants.
4. The native page offers search, navigation and inert details. Reporting
   discloses public fields only by explicit browser action. No daemon,
   shared wire, guest API or terminal state enters these flows.

## Proposed state and messages

Official and community directories key strict plugin.toml references by
id. Pin canonical GitHub repo, vX.Y.Z, publisher release fingerprint,
description, publisher and hashes for README.md, PNG screenshots and
release notes. Fetch a tagged public GitHub release and named assets,
check uploaded sizes, signature, metadata and executable digest without
executing assets. Only Apple silicon in production. A separate test
build reads synthetic releases offline. Keep Notebook draft outside
both roots until a real release exists.

Use a content-bound public JSON catalog (up to 2 MiB, 128 unique ids
and repositories) with reviewed metadata, publisher envelope and inline
images. Render bounded plain Markdown blocks, no active links or HTML.
Proposed fixed Yori HTTPS catalog beside approvals.json. One global
fetch per artifact, no user choices. Extend signed approval payload with
catalog SHA-256 and sorted blocked fingerprints and executable digests.
Require generation, issue time and an explicit expiry field. A signed
null lasts until replaced. Enforce the original seven-day maximum for
earlier numeric deadlines. Older readers reject null,
so provision only after coordinated host upgrade. Require block-aware
policy for launch. Keep one verified private cache under lock. Reject
forks, rollback, dropping known blocks and approval conflicts. A new
policy takes effect even if catalog fails. Only matching catalog bytes
may be displayed. Offline use requires a valid cached policy.
A known block takes priority even when expired. Unavailable, stale or
invalid policy prevents launch, distinct from publisher failure.

## Transitions and failures

1. Read-only PR validation uses trusted base code and parses only
   contributor references. No secrets or execution of PR code. Protected
   operator verifies previous signed generation against its own key,
   regenerates catalog and explicitly approves, withdraws or permanently
   blocks a signed release. Renewal carries decisions forward. Stage a
   complete pair for review, never publish partial output. Protect the
   previous generation and serialize publication externally.
2. Workspace opens Extensions with keyboard and pointer navigation.
   Close a running guest only with explicit consent about unsaved work.
   Keep search and return location in memory. Bound scrolling and text.
   Open details before installation. Build a fixed issue URL with encoded
   public fields, category and editable browser description. Security
   opens only private advisory creation. No automatic submission.
3. Explicit URL and catalog review use the existing worker. Verify
   expected exact identity again before install. Compare versions
   numerically against installed index, reject substitution and downgrade.
   Recheck current policy on launch and activation. Late worker results
   cannot target a new panel. Separate release cache directories keep old
   bytes while staging. Atomically replace the signed index after verified
   launch and a valid first view, checking previous identity under lock.
   A crash before commit may leave unused bytes. Keep snapshots separate
   and unchanged on failure. Removal works even when execution is denied.
4. Strict bounds and authenticated catalog precede decoding. A cut
   connection cannot replace good cache bytes. Serialize writes, reject
   competing updates on mismatch. Disk errors stop activation. There is
   no cross-device state or daemon dependency. A block takes effect at
   the next policy check, without remote termination of running sessions.
   No defense against local destruction of all trust state or signing
   authority compromise. Native signing and sandbox checks stay mandatory.

## Questions for the owner

None outstanding. Endpoints, formats, storage and limits are implementation
recommendations.

## Review

Independent registry, privacy and Notebook reviewers, 2026-12-20.
Adopt their conditions. Retain blocks on both fingerprint and executable
digest, including emergency block with previous catalog. Serialize refresh
under a durable guard before accepting a newer policy, requiring fresh
recovery after interrupted commits. Bind reviews to signed generation.
Compare-and-swap removals too. Keep the opening snapshot untouched until
a subsequent accepted edit. Preserve the live session while browsing.
Preview only public report fields. Execute trusted base tooling only on
PR data with a locked toolchain. Pin the signing authority separately.

### Implementation review

Independent reviewers checked the operator, privacy boundary, Notebook
navigation and scratch evidence. The operator reserves one successor,
can withdraw by fingerprint alone and can block using a retained manifest
without fetching the publisher. The PR job reads bounded regular Git
blobs using the default branch validator. A 16 Mi pixel aggregate ceiling
and visibility checks including tRNS match the app decoder. Default CI
tests cover both.

A per-repository session lock and previous fingerprint check now precede
vault access. Refresh writes a durable marker before retrieval. Signature
and generation are checked under lock at spawn, opening and activation.
Only after durable selection can the superseded executable be removed.
An interruption may leave unselected bytes. Failed cleanup is logged
without identifiers. Removing a blocked install needs no launch.
Navigation restores hidden state, preserves drafts and separates removal
from review. Compact removal is on the first review page. The app
presents a verified list only for the matching signed catalog digest.
The [verification report](../verification.md) separates controlled checks
from outstanding production acceptance.

### Offline release handoff · 21 December 2026

Independent design review accepted these checks under the distribution
preparation gate. Keep the existing staged artifact format and limits.

1. The reviewed PR validator must materialize an empty reference root
   when the Git tree has no listings. Produce a two-byte empty JSON
   array. Bootstrap once offline with no approvals, then use the same
   publication and decision process as a populated registry.
2. A candidate directory contains the exact publisher envelope, signed
   executable, README, release notes and consecutive numbered images.
   Verify the API 4 release and executable digest before building the
   ordinary bounded catalog entry. Validate as the public reader does.
   Emit the reference only on success. No fetch, execution, approval
   or automatic submission. Keep platform checks in the app. Verify
   again against actual public GitHub bytes when reviewing a listing.
3. Verify staged pairs with an independently pinned public authority,
   without a seed. Require current validity, strict signature and schema,
   exact catalog binding and compatible content. A candidate must never
   be its own trust root. Publication still requires comparing against
   the prior protected checkpoint and independently reviewing the diff.
   Verification does not mutate a checkpoint or authorize publication.
4. Reject approving an envelope signed by the authority itself. A
   matching publisher in a catalog must be blocked by digest and
   fingerprint before it can be staged. Preserve the emergency block
   operation, including on a retained release envelope. Reject misuse
   before reserving a successor. On any verification failure after
   staging, retain the reservation and reconcile it before retrying.
