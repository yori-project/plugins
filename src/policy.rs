use crate::{
    catalog,
    evidence::{Evidence, Reviewed, now},
    github::TARGET,
    manifest::Manifest,
    read,
    signed::{Envelope, LIMIT, POLICY, hash, pin},
};
use anyhow::{Result, bail, ensure};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};
use zeroize::Zeroizing;
const MAX_LEGACY_LIFETIME: u64 = 7 * 24 * 60 * 60;
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub generation: u64,
    pub issued: u64,
    // Missing must fail. Only a signed null means valid until replaced.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub expires: Option<u64>,
    pub approvals: Vec<String>,
    pub blocked: Vec<String>,
    pub catalog: String,
}
impl Policy {
    /// Apply one operator decision.
    ///
    /// Withdrawing and blocking ask for no evidence, so a bad release can
    /// always be stopped at once.
    pub fn decide(&mut self, operation: &[String], authority: &str, now: u64) -> Result<()> {
        match operation.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
            [] => Ok(()),
            ["withdraw", expected] => self.withdraw(expected),
            ["block", file, expected] => {
                let (release, manifest) = signed_release(file, expected)?;
                self.block(release.fingerprint(), manifest.digest);
                Ok(())
            }
            ["approve", file, expected] => {
                let (release, manifest) = signed_release(file, expected)?;
                self.approve(Reviewed::check(&release, &manifest, authority, None, now)?)
            }
            ["approve", file, expected, attestation, reviewer] => {
                let (release, manifest) = signed_release(file, expected)?;
                let attestation = read(Path::new(attestation), LIMIT)?;
                let evidence = Evidence { attestation: &attestation, reviewer };
                self.approve(Reviewed::check(&release, &manifest, authority, Some(&evidence), now)?)
            }
            _ => bail!(
                "expected approve RELEASE PIN [ATTESTATION REVIEWER_PUBLIC_KEY], block RELEASE PIN or withdraw PIN"
            ),
        }
    }

    pub fn approve(&mut self, release: Reviewed) -> Result<()> {
        let Reviewed { fingerprint, digest } = release;
        ensure!(!self.blocked.contains(&fingerprint) && !self.blocked.contains(&digest), "blocked");
        ensure!(!self.approvals.contains(&fingerprint), "already approved");
        self.approvals.push(fingerprint);
        self.approvals.sort();
        Ok(())
    }

    pub fn block(&mut self, fingerprint: String, digest: String) {
        self.approvals.retain(|s| s != &fingerprint);
        self.blocked.extend([fingerprint, digest]);
        self.blocked.sort();
        self.blocked.dedup();
    }
    pub fn withdraw(&mut self, fingerprint: &str) -> Result<()> {
        let index = self
            .approvals
            .binary_search_by(|v| v.as_str().cmp(fingerprint))
            .map_err(|_| anyhow::anyhow!("not approved"))?;
        self.approvals.remove(index);
        Ok(())
    }
    fn open(bytes: &[u8], authority: &str) -> Result<Self> {
        let signed = Envelope::verify(bytes, POLICY)?;
        ensure!(public_hex(&signed.key) == authority, "different authority");
        let list: Self = serde_json::from_str(&signed.payload)?;
        ensure!(list.generation > 0 && pin(&list.catalog), "invalid policy");
        if let Some(deadline) = list.expires {
            ensure!((1..=MAX_LEGACY_LIFETIME).contains(&deadline.saturating_sub(list.issued)), "invalid legacy expiry");
        }
        for set in [&list.approvals, &list.blocked] {
            ensure!(set.iter().all(|s| pin(s)) && set.windows(2).all(|w| w[0] < w[1]), "bad decisions");
        }
        ensure!(!list.approvals.iter().any(|s| list.blocked.binary_search(s).is_ok()), "conflicting decisions");
        Ok(list)
    }
    pub fn advance(&mut self, now: u64, bytes: &[u8]) -> Result<()> {
        ensure!(now >= self.issued, "clock moved backwards");
        self.catalog = hash(bytes);
        self.issued = now;
        self.expires = None;
        self.generation = self.generation.checked_add(1).ok_or_else(|| anyhow::anyhow!("generation overflow"))?;
        Ok(())
    }
    fn changes(&self, previous: &Self) -> bool {
        self.expires != previous.expires
            || self.catalog != previous.catalog
            || self.approvals != previous.approvals
            || self.blocked != previous.blocked
    }
    pub fn sign(&self, key: &Ed25519KeyPair) -> Result<Vec<u8>> {
        let bytes = Envelope::sign(key, serde_json::to_string(self)?, POLICY)?;
        Self::open(&bytes, &public_hex(key.public_key().as_ref()))?;
        Ok(bytes)
    }

    fn bound_catalog(&self, pair: &Path) -> Result<Vec<u8>> {
        let bytes = read(&pair.join("catalog.json"), catalog::MAX)?;
        ensure!(hash(&bytes) == self.catalog, "catalog does not match the signed policy");
        Ok(bytes)
    }

    fn check_publishers(&self, catalog: &[u8], authority: &str) -> Result<()> {
        for release in catalog::validate(catalog, TARGET)? {
            if public_hex(&release.publisher_key) == authority {
                ensure!(
                    self.blocked.contains(&release.fingerprint) && self.blocked.contains(&release.digest),
                    "authority used as publisher, block that release or remove it from the catalog"
                );
            }
        }
        Ok(())
    }
}

pub fn verify(pair: &Path, authority: &str) -> Result<()> {
    let envelope = read(&pair.join("approvals.json"), LIMIT)?;
    let policy = Policy::open(&envelope, authority)?;
    let now = now()?;
    ensure!(now >= policy.issued && policy.expires.is_none_or(|end| now < end), "policy outside validity period");
    let catalog = policy.bound_catalog(pair)?;
    policy.check_publishers(&catalog, authority)?;
    println!("verified generation {} · approvals {} · catalog {}", policy.generation, hash(&envelope), policy.catalog);
    Ok(())
}
pub fn stage(previous: &str, input: &str, out: &Path, authority: &str, operation: &[String]) -> Result<()> {
    let key = signing_key(authority)?;
    let now = now()?;
    let (current, bytes) = prepare_generation(previous, input, authority)?;
    let mut policy = current.clone();
    ensure!(previous != "init" || operation.is_empty(), "initialize without decisions");
    policy.decide(operation, authority, now)?;
    policy.check_publishers(&bytes, authority)?;
    policy.advance(now, &bytes)?;
    ensure!(policy.changes(&current), "catalog and decisions are unchanged");
    publish_pair(out, &bytes, || {
        if previous == "init" {
            reserve(Path::new("."), &format!("bootstrap-{authority}"), out)?;
        } else {
            reserve(Path::new(previous), "successor", out)?;
        }
        policy.sign(&key)
    })?;
    println!("staged generation {} · catalog {}", policy.generation, policy.catalog);
    Ok(())
}
fn prepare_generation(previous: &str, input: &str, authority: &str) -> Result<(Policy, Vec<u8>)> {
    let policy = if previous == "init" {
        Policy::default()
    } else {
        Policy::open(&read(&Path::new(previous).join("approvals.json"), LIMIT)?, authority)?
    };
    let bytes = if input == "reuse" {
        policy.bound_catalog(Path::new(previous))?
    } else {
        read(Path::new(input), catalog::MAX)?
    };
    Ok((policy, bytes))
}
fn signed_release(file: &str, expected: &str) -> Result<(Envelope, Manifest)> {
    let (release, manifest) = Envelope::release(&read(Path::new(file), LIMIT)?, TARGET)?;
    ensure!(release.fingerprint() == expected, "different release");
    Ok((release, manifest))
}
pub fn public_hex(key: &[u8]) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}
/// The private half of `authority`, from standard input.
pub fn signing_key(authority: &str) -> Result<Ed25519KeyPair> {
    let mut seed = Zeroizing::new(Vec::new());
    std::io::stdin().take(33).read_to_end(&mut seed)?;
    let key =
        Ed25519KeyPair::from_seed_unchecked(&seed).map_err(|_| anyhow::anyhow!("expected 32-byte seed on stdin"))?;
    ensure!(public_hex(key.public_key().as_ref()) == authority, "wrong signing key");
    Ok(key)
}
pub fn publish_pair(out: &Path, bytes: &[u8], sign: impl FnOnce() -> Result<Vec<u8>>) -> Result<()> {
    ensure!(!out.try_exists()?, "choose a new output directory");
    let pending = out.with_added_extension("pending");
    fs::create_dir(&pending)?;
    // Reserve the destination before signing. After signing, retain partial files for recovery.
    let signed = match sign() {
        Ok(signed) => signed,
        Err(error) => {
            fs::remove_dir(&pending)?;
            return Err(error);
        }
    };
    for (name, content) in [("catalog.json", bytes), ("approvals.json", signed.as_slice())] {
        let mut f = fs::File::create_new(pending.join(name))?;
        f.write_all(content)?;
        f.sync_all()?;
    }
    fs::File::open(&pending)?.sync_all()?;
    fs::rename(&pending, out)?;
    fs::File::open(out.join(".."))?.sync_all()?;
    Ok(())
}

fn reserve(directory: &Path, name: &str, out: &Path) -> Result<()> {
    let mut guard = fs::File::create_new(directory.join(name))?;
    guard.write_all(out.as_os_str().as_encoded_bytes())?;
    guard.sync_all()?;
    fs::File::open(directory)?.sync_all()?;
    Ok(())
}
