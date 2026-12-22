//! A disposable catalogue for the app's test harness, signed with keys that
//! live only for one run.
mod review;
use super::{Entry, LIMIT, MAX, NOTES_LIMIT, README_LIMIT, STANDARD, check_module};
use crate::{
    manifest::{API, PORTABLE_ASSET, PORTABLE_TARGET},
    policy::{Policy, Release},
    read,
    signed::{Envelope, hash},
    source::blob,
};
use anyhow::{Result, ensure};
use base64::Engine;
pub use review::Review;
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::json;
use std::{
    fs,
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn stage(id: &str, repo: &str, module: &Path, out: &Path) -> Result<()> {
    let bytes = read(module, MAX)?;
    check_module(&bytes)?;
    let review = Review::load(id, repo, &bytes)?;
    let entry = preview(id, repo, &review)?;
    let files = fixture(&entry, review.digest)?;
    write(out, &files, &bytes)?;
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
        release: Envelope::sign_sample(&ephemeral()?, payload.to_string())?,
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

fn fixture(entry: &Entry, digest: String) -> Result<Vec<(&'static str, Vec<u8>)>> {
    let authority = ephemeral()?;
    let key = authority.public_key().as_ref();
    ensure!(key != entry.release.key, "authority used as publisher");
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let root = serde_json::to_vec(&json!({"key":key, "now":now}))?;
    let catalog = serde_json::to_vec(&[entry])?;
    ensure!(catalog.len() <= MAX, "catalog too large");
    let packages = serde_json::to_vec(&[&entry.release])?;
    let release = Release { fingerprint: entry.release.fingerprint(), digest };
    let mut files = decisions(&authority, now, &catalog, release)?;
    files.extend([("catalog.json", catalog), ("packages.json", packages), ("root.json", root)]);
    Ok(files)
}

fn decisions(
    authority: &Ed25519KeyPair,
    now: u64,
    catalog: &[u8],
    release: Release,
) -> Result<Vec<(&'static str, Vec<u8>)>> {
    let mut policy = Policy::default();
    policy.advance(now, catalog)?;
    let listed = policy.sign(authority)?;
    policy.change("approve", release.clone())?;
    policy.advance(now, catalog)?;
    let approved = policy.sign(authority)?;
    policy.change("block", release)?;
    policy.advance(now, catalog)?;
    Ok(vec![("listed.json", listed), ("approvals.json", approved), ("blocked.json", policy.sign(authority)?)])
}

fn write(out: &Path, files: &[(&str, Vec<u8>)], module: &[u8]) -> Result<()> {
    ensure!(!out.try_exists()?, "choose a new output directory");
    let pending = out.with_added_extension("pending");
    fs::create_dir(&pending)?;
    for (name, bytes) in files.iter().map(|(name, b)| (*name, b.as_slice())).chain([(PORTABLE_ASSET, module)]) {
        let mut file = fs::File::create_new(pending.join(name))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        println!("{name} {}", hash(bytes));
    }
    commit_directory(&pending, out)
}

fn commit_directory(pending: &Path, out: &Path) -> Result<()> {
    fs::File::open(pending)?.sync_all()?;
    fs::rename(pending, out)?;
    fs::File::open(out.join(".."))?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests;
