//! A disposable catalogue for the app's test harness, signed with keys that
//! live only for one run.
mod review;
use super::{Entry, LIMIT, MAX, NOTES_LIMIT, README_LIMIT, STANDARD, check_module};
use crate::{
    evidence::{self, Evidence, Record, Reviewed, now},
    manifest::{API, Manifest, PORTABLE_ASSET, PORTABLE_TARGET},
    policy::{Policy, public_hex},
    read,
    rehearsal::{self, Step},
    signed::Envelope,
    source::{Pin, blob},
};
use anyhow::{Result, ensure};
use base64::Engine;
pub use review::Review;
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::json;
use std::path::Path;

pub fn stage(id: &str, repo: &str, module: &Path, out: &Path) -> Result<()> {
    let bytes = read(module, MAX)?;
    check_module(&bytes)?;
    let review = Review::load(id, repo, &bytes)?;
    let entry = preview(id, repo, &review)?;
    let authority = ephemeral()?;
    let now = now()?;
    let steps = decisions(&authority, now, &entry)?;
    rehearsal::write(out, authority.public_key().as_ref(), now, &[(entry.release, bytes)], &steps)?;
    println!("Staged {id} {} at {} for local testing", review.version, review.source);
    Ok(())
}

fn preview(id: &str, repo: &str, review: &Review) -> Result<Entry> {
    let payload = json!({
        "api":API,"id":id,"name":review.name,"repository":review.repository,
        "version":review.version,"target":PORTABLE_TARGET,"asset":PORTABLE_ASSET,"scopes":review.scopes,
        "source":review.source,"digest":review.digest,
    });
    let file = |path, limit| blob(repo, &review.source, path, limit);
    let entry = Entry {
        official: review.official,
        publisher: review.publisher.clone(),
        description: review.description.clone(),
        release: Envelope::sign_release(&ephemeral()?, payload.to_string())?,
        readme: String::from_utf8(file("release/README.md", README_LIMIT)?)?,
        notes: String::from_utf8(file("release/RELEASE-NOTES.md", NOTES_LIMIT)?)?,
        screenshots: vec![STANDARD.encode(file("release/screenshot-1.png", LIMIT)?)],
    };
    let mut pixels = super::PIXELS;
    entry.validate_content(&mut pixels)?;
    Ok(entry)
}

fn ephemeral() -> Result<Ed25519KeyPair> {
    let private =
        Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| anyhow::anyhow!("key generation failed"))?;
    Ed25519KeyPair::from_pkcs8(private.as_ref()).map_err(|_| anyhow::anyhow!("invalid disposable key"))
}

/// A policy that lists the release, then one that approves it, then one
/// that blocks it.
fn decisions(authority: &Ed25519KeyPair, now: u64, entry: &Entry) -> Result<Vec<Step>> {
    let catalog = serde_json::to_vec(&[entry])?;
    ensure!(catalog.len() <= MAX, "catalog too large");
    let key = public_hex(authority.public_key().as_ref());
    let (release, manifest) = Envelope::release(&serde_json::to_vec(&entry.release)?, PORTABLE_TARGET)?;
    let mut policy = Policy::default();
    let mut steps = Vec::new();
    let mut step = |policy: &mut Policy, name: &str| -> Result<()> {
        policy.advance(now, &catalog)?;
        steps.push(Step { name: name.into(), catalog: catalog.clone(), approvals: policy.sign(authority)? });
        Ok(())
    };
    step(&mut policy, "listed")?;
    policy.approve(reproduced(&release, &manifest, &key, now)?)?;
    step(&mut policy, "approved")?;
    policy.block(release.fingerprint(), manifest.digest);
    step(&mut policy, "blocked")?;
    Ok(steps)
}

/// The draft's digest stands for a reproduction by a reviewer who exists
/// only for this run.
fn reproduced(release: &Envelope, manifest: &Manifest, authority: &str, now: u64) -> Result<Reviewed> {
    let reviewer = ephemeral()?;
    let attestation = evidence::sign(&reviewer, release, manifest, Record::now(&Pin::of(manifest)?)?)?;
    let evidence = Evidence { attestation: &attestation, reviewer: &public_hex(reviewer.public_key().as_ref()) };
    Reviewed::check(release, manifest, authority, Some(&evidence), now)
}

#[cfg(test)]
mod tests;
