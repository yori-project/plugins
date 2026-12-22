# Review and stage a registry generation

The public registry holds references only. An operator decision is
independent of the listing. Review the publisher key, repository control,
Apple team, platform signature, notarisation, source, reproducible binary
digest, requested permissions and refusal behavior before approving.
Review the rendered README, images and release notes. Never run software
from a submission on the signing runner. Approve a portable release only
after its source was read and [reproduced](portable.md#review-a-portable-plugin)
at the exact digest, on a machine without the signing key. The tool
requires the reviewer's attestation of that reproduction. An unlisted release can be
approved or blocked with its public signed manifest and fingerprint.

## Initial setup

1. Protect the default branch, disallow bypasses and require independent
   maintainer review of the toolchain, lockfile, workflows, official
   provenance, decisions and package changes. Require reference validation.
   The read-only `pull_request` workflow runs base tooling on bounded
   regular reference blobs at the immutable head SHA. It leaves source
   submodules uninitialised. Review workflow changes directly because
   the PR can change its own checks. Keep token permissions read-only,
   with no secrets or shared caches. Test changes to tooling in isolation before
   review. The initial trusted workflow requires a separately reviewed
   bootstrap commit in an empty repository.
2. Establish a dedicated Ed25519 policy authority through the release
   process. Provision its **public** key in the app once, independently
   from the app-owned sandbox probe. Keep publisher keys separate.
   Use an offline signer or configure a protected GitHub environment named
   `registry-signing` restricted to the protected default branch. Require
   reviewers, prevent self-review and administrative bypasses. Set
   `REGISTRY_PUBLIC_KEY_HEX` to the 64 lowercase hex digits of the public key.
   The workflow expects the private 32-byte seed in an environment secret
   named `REGISTRY_SEED_BASE64`, in standard base64. Never put it in a
   repository, command argument, artifact or log. See GitHub's
   [environment controls](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments)
   and [workflow safeguards](https://docs.github.com/en/actions/reference/security/secure-use).
3. Configure the Yori-controlled public HTTPS directory
   `https://yori-project.github.io/panels/` for exact static JSON bytes,
   direct HTTP 200 responses without redirects and short cache lifetimes.
   Serve `catalog.json` and `approvals.json`. The latter signs the SHA-256
   of the first. Confirm control and test with an isolated client before
   enabling distribution. Deploy block-aware app readers before changing
   policy schema. Older readers cannot enforce these denials.
4. Establish a reviewer key that a maintainer other than the policy signer
   holds, on a machine that never builds submissions. Set its public half
   as `REGISTRY_REVIEWER_KEY_HEX` in the protected environment. Until it is
   set no portable release can be approved. Blocks and withdrawals still work.
5. Bootstrap a new authority once using the offline procedure below.
   Never restart an existing sequence. Record the published policy file's
   SHA-256 as `APPROVALS_SHA256` in the protected environment.

## Offline staging

Build the reviewed tool with `cargo build --locked`. The commands below
are independent examples for a secure operator. Each signing invocation
reads exactly 32 raw bytes from its protected standard input. Supply the
pinned public key in `authority` and exact release fingerprint in `pin`.
Keep `current` as the single authoritative directory of both files, with
a backed-up high-water generation and trusted clock. Verify its checkpoint
before use. Choose one operation per generation.

```sh
tool=target/debug/registry
"$tool" validate . target/catalog.json
"$tool" stage init target/catalog.json first "$authority"
"$tool" stage current target/catalog.json next "$authority"
"$tool" stage current target/catalog.json next "$authority" approve release.json "$pin"
"$tool" stage current target/catalog.json next "$authority" approve portable.json "$pin" attestation.json "$reviewer"
"$tool" stage current reuse next "$authority" withdraw "$pin"
"$tool" stage current reuse next "$authority" block release.json "$pin"
```

With no `community` or `official` listings, validation produces `[]`.
This allows a first generation with no approvals while a publisher
prepares an unlisted release. The second command is bootstrap only.
Run it from one protected, persistent working directory for the authority.
It exclusively creates
`bootstrap-<public-key-hex>` there before signing. Retain this reservation
with the authority records. A different working directory or machine
cannot see this reservation. Never initialize the same authority there.
Use the absolute path to the reviewed tool when outside the checkout.

The third command changes the catalog without changing decisions.
The fourth approves a native release,
the fifth a portable one. Take `reviewer` from the protected
configuration, never from the attestation. The last two work without contacting
the publisher. Withdrawal needs only the fingerprint. For emergency
blocking use a previously retained signed manifest even if the release
is gone. The block remains for that fingerprint and digest, including
republished bytes. Removing a listing does not revoke approval or block it.
The tool refuses approval or listing with the policy authority as publisher.
If that key was misused, an emergency block can still cover the fingerprint
and binary digest while the listing remains visible.

Staging verifies the prior signature, key, schema, lifetime and catalog
binding on reuse. It checks the clock and creates `<output>.pending`
before reserving a single successor by exclusive file creation in the
prior directory. Only then does it sign, write the pair and rename the
pending directory. Never sign two branches from copied checkpoints. Never
remove the reservation to retry. Preserve the authoritative copy and
recover the staged files if interrupted. The run summary retains the
public envelope in base64 as a second copy. A new catalog is archived
before signing. For reuse, keep the previously verified catalog. Only
use a recovered envelope after signature verification with a catalog
matching its signed digest. If a signature may exist and
cannot be recovered, keep the reservation and stop issuance under that
authority. Never reuse its generation. Authority replacement requires
separate review and must retain all blocks.

### Independent verification

Use the pinned public key from the protected configuration, never a key
supplied alongside the staged files. These checks require no private key.

```sh
"$tool" verify first "$authority"
"$tool" verify next "$authority"
```

Verify every pair before handoff. The command checks the signature,
validity interval, catalog hash and catalog contents. It reports the
generation and both SHA-256 hashes. A valid pair can still be
old. Compare the previous pair to the independent protected checkpoint
and require exactly one generation of advancement. To migrate an earlier
timed policy, first update readers. Older apps cannot read the new
record, including when cached. Use **publish** with **reuse** and
no fingerprint. This works even if the trusted checkpoint has expired.
Require an explicit null expiry, identical catalog bytes and identical
approvals and blocks. An unchanged successor is refused after migration.

## Protected workflow and publication handoff

### First generation

For a new authority held by the protected environment, use **initialise**
once in place of the offline bootstrap. Start from an empty catalogue
with both public URLs returning 404. Leave the fingerprint blank and
reuse off. Before approving, create a permanent `REGISTRY_BOOTSTRAP`
environment variable with this exact value, separated by slashes.

```text
run_id/commit_sha/authority_public_key_hex/sha256_of_the_two_bytes_[]
```

Never replace this reservation. It binds the reviewed first attempt
even after the hosted machine disappears. Keep the verified pair and
pending digest outside workflow storage before deploying. If signing may
have occurred and the result is lost, retire the authority. Never retry
initialisation. Record `APPROVALS_SHA256` after verifying both live files.

### Notebook reproduction

Use `registry fingerprint RELEASE` to verify the signed release and read
its fingerprint. After merging the listing, reproduce it on the isolated
builder. Review the record and commit it as
`decisions/<fingerprint>.record.json` alongside the release envelope.
Dispatch **Attest reviewed Notebook build** with the fingerprint and the
record hash printed by the builder. Before granting manual approval,
compare both inputs with the independent build and release.

Protect `registry-review` separately with main only, manual review and
no bypass. Only this environment holds `REGISTRY_REVIEWER_SEED_BASE64`.
Pin its public key as `REGISTRY_REVIEWER_KEY_HEX` in both environments.
The reviewer checks the signed manifest and the public module against
the record without running the module. Use the returned attestation for
the next step within seven days of the rebuild.

### Subsequent generations

Keep the verified publisher envelope as `decisions/<fingerprint>.json`
on the reviewed branch for approval or blocking. To approve a portable
release, add the attestation as `decisions/<fingerprint>.reproduction.json`.
Dispatch **Stage reviewed
registry** on that branch. Use **reuse** when the upstream is unavailable.
For a listing change use **publish** with a blank fingerprint.
Before granting environment
approval verify the immutable commit and exact operation. Check that no
previous pair is outstanding. Set the protected `REGISTRY_RESERVATION`
for that one waiting workflow run to the following slash-separated string.

```text
run_id/commit_sha/approvals_sha256/operation/fingerprint/reuse
```

Use lower-case true or false for reuse and retain both slashes around
an empty fingerprint. The reservation rejects reruns, concurrent
dispatches and changed inputs. Only a protected reviewer may replace it.
Do not authorize a new reservation until the previous signed pair has
been accounted for and the published checkpoint advanced.

After signing, a separate step verifies the pair with the protected public
key before the job stages the two public files. A separate protected publisher
must independently review the diff and exact generation, confirm the
previous checkpoint has not changed, verify both hashes and the signature,
and atomically deploy the pair. If the host cannot switch both together,
make an emergency block visible first. A mismatched catalog fails closed.
Read back the exact served bytes before advancing the checkpoint. Preserve
the new pair securely and clear the reservation. On failed artifact upload
or publication stop issuance and reconcile the signed generation with
the authority. Never publish a lower generation or a fork. Publish only
when listings or decisions change. A disconnected client can use its
last verified untimed policy indefinitely. It learns new blocks on
refresh or review. Running sessions are not killed.

No deployment target or key is provisioned by these instructions.
