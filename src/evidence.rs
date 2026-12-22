//! A reviewer's signed word that a portable release was rebuilt from its
//! source. The machine that builds holds no key, the one that signs policy
//! never builds, and approval trusts only the reviewer it was configured with.
use crate::{
    catalog,
    manifest::{Manifest, PORTABLE_ASSET, PORTABLE_TARGET},
    policy::{public_hex, signing_key},
    read,
    signed::{Envelope, LIMIT, hash, pin},
    source::Pin,
};
use anyhow::{Context, Result, ensure};
use ring::signature::Ed25519KeyPair;
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub const RECORD: &str = "reproduction.json";
const DOMAIN: &str = "yori-panel-reproduction-v1\n";
const FRESH: u64 = 7 * 24 * 60 * 60;

/// What `reproduce` rebuilt. Unsigned, so it proves nothing by itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    repository: String,
    version: String,
    source: String,
    digest: String,
    built: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Attestation {
    /// The release's own fingerprint, which covers its publisher's key.
    fingerprint: String,
    record: Record,
}

impl Record {
    pub fn now(pin: &Pin) -> Result<Self> {
        Ok(Self {
            repository: pin.repository.clone(),
            version: pin.version.clone(),
            source: pin.commit.clone(),
            digest: pin.digest.clone(),
            built: now()?,
        })
    }

    fn check(&self, release: &Manifest) -> Result<()> {
        let ours = [&self.repository, &self.version, &self.source, &self.digest];
        ensure!(
            ours == [&release.repository, &release.version, &release.revision, &release.digest],
            "the reproduction is of another release"
        );
        Ok(())
    }
}

/// Sign, with the reviewer's key from standard input, that the build in
/// `reproduction` is the signed `release`.
///
/// `built` is the record's hash as `reproduce` printed it. Anyone can write a
/// record, so the reviewer states which one their own build produced.
pub fn attest(release: &Path, reproduction: &Path, built: &str, reviewer: &str) -> Result<()> {
    let (envelope, manifest) = Envelope::release(&read(release, LIMIT)?, PORTABLE_TARGET)?;
    let record = read(&reproduction.join(RECORD), LIMIT)?;
    ensure!(hash(&record) == built, "this is not the record your build printed");
    let record: Record = serde_json::from_slice(&record)?;
    let module = read(&reproduction.join(PORTABLE_ASSET), catalog::MAX)?;
    ensure!(hash(&module) == record.digest, "the module is not the one recorded");
    let signed = sign(&signing_key(reviewer)?, &envelope, &manifest, record)?;
    std::io::stdout().write_all(&signed)?;
    Ok(())
}

pub fn sign(key: &Ed25519KeyPair, release: &Envelope, manifest: &Manifest, record: Record) -> Result<Vec<u8>> {
    ensure!(manifest.portable(), "expected a portable release");
    record.check(manifest)?;
    let attestation = Attestation { fingerprint: release.fingerprint(), record };
    Envelope::sign(key, serde_json::to_string(&attestation)?, DOMAIN)
}

pub struct Evidence<'a> {
    pub attestation: &'a [u8],
    /// The reviewer's public key, from the signer's own configuration.
    pub reviewer: &'a str,
}

/// A release the policy may approve. Only `check` makes one.
pub struct Reviewed {
    pub fingerprint: String,
    pub digest: String,
}

impl Reviewed {
    pub fn check(
        release: &Envelope,
        manifest: &Manifest,
        authority: &str,
        evidence: Option<&Evidence>,
        now: u64,
    ) -> Result<Self> {
        ensure!(public_hex(&release.key) != authority, "authority used as publisher");
        if manifest.portable() {
            let evidence = evidence.context("a portable release needs its reviewer's reproduction attestation")?;
            evidence.vouches_for(release, manifest, authority, now)?;
        } else {
            ensure!(evidence.is_none(), "only a portable release has reproduction evidence");
        }
        Ok(Self { fingerprint: release.fingerprint(), digest: manifest.digest.clone() })
    }
}

impl Evidence<'_> {
    fn vouches_for(&self, release: &Envelope, manifest: &Manifest, authority: &str, now: u64) -> Result<()> {
        ensure!(pin(self.reviewer), "no reviewer key is configured");
        ensure!(
            self.reviewer != authority && self.reviewer != public_hex(&release.key),
            "the reviewer needs a key of their own"
        );
        let signed = Envelope::verify(self.attestation, DOMAIN)?;
        ensure!(public_hex(&signed.key) == self.reviewer, "attested by another key");
        let attestation: Attestation = serde_json::from_str(&signed.payload)?;
        ensure!(attestation.fingerprint == release.fingerprint(), "the attestation is for another release");
        attestation.record.check(manifest)?;
        let age = now.checked_sub(attestation.record.built).context("reproduced in the future")?;
        ensure!(age <= FRESH, "the reproduction is older than seven days, so run it again");
        Ok(())
    }
}

pub fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

#[cfg(test)]
mod tests;
