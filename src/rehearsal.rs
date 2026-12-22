//! Local stand-ins for the two public services, so that a whole release can
//! be rehearsed: a folder in place of GitHub, and signed policies packed for
//! the app's test harness in place of the public directory.
use crate::{
    catalog,
    evidence::now,
    github::{Source, TARGET},
    policy, read,
    signed::{Envelope, LIMIT, RELEASE, hash},
};
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const NOTES: &str = "RELEASE-NOTES.md";

/// Published releases as `<owner>/<repository>/<tag>/<asset>`, each with its
/// release notes beside its assets.
pub struct Releases(pub PathBuf);

impl Source for Releases {
    fn target(&self) -> &str {
        TARGET
    }
    fn fetch(&self, repository: &str, tag: &str, asset: Option<&str>, limit: usize) -> Result<Vec<u8>> {
        let path = repository.strip_prefix("https://github.com/").context("unexpected repository")?;
        let release = self.0.join(path).join(tag);
        if let Some(name) = asset {
            return read(&release.join(name), limit);
        }
        let mut assets = Vec::new();
        for file in fs::read_dir(&release).with_context(|| format!("no release {}", release.display()))? {
            let file = file?;
            let name = file.file_name().into_string().ok().context("unexpected asset name")?;
            if name != NOTES {
                assets.push(json!({"name":name,"size":file.metadata()?.len(),"state":"uploaded"}));
            }
        }
        let body = String::from_utf8(read(&release.join(NOTES), limit)?)?;
        let release = json!({"tag_name":tag,"draft":false,"prerelease":false,"body":body,"assets":assets});
        Ok(serde_json::to_vec(&release)?)
    }
}

impl Releases {
    /// Every signed release below the folder, with its asset.
    fn all(&self) -> Result<Vec<(Envelope, Vec<u8>)>> {
        let mut found = Vec::new();
        for owner in folders(&self.0)? {
            for repository in folders(&owner)? {
                for tag in folders(&repository)? {
                    found.extend(signed_in(&tag)?);
                }
            }
        }
        Ok(found)
    }
}

fn folders(path: &Path) -> Result<Vec<PathBuf>> {
    let mut found = fs::read_dir(path)?.map(|entry| Ok(entry?.path())).collect::<Result<Vec<_>>>()?;
    found.retain(|path| path.is_dir());
    found.sort();
    Ok(found)
}

fn signed_in(release: &Path) -> Result<Vec<(Envelope, Vec<u8>)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(release)? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if !(name.starts_with("yori-panel-") && name.ends_with(".json")) {
            continue;
        }
        let bytes = read(&path, LIMIT)?;
        let target = name.trim_start_matches("yori-panel-").trim_end_matches(".json");
        let (envelope, manifest) = Envelope::release(&bytes, target)?;
        let asset = read(&release.join(&manifest.asset), catalog::MAX)?;
        ensure!(hash(&asset) == manifest.digest, "{} differs from its signed release", manifest.asset);
        found.push((envelope, asset));
    }
    Ok(found)
}

/// One answer the public directory would give.
pub struct Step {
    pub name: String,
    pub catalog: Vec<u8>,
    pub approvals: Vec<u8>,
}

/// Pack signed policies and local releases for the app's test harness. The
/// harness pins `root.json` and `packages.json` when it is built.
pub fn pack(authority: &str, releases: &Releases, out: &Path, pairs: &[String]) -> Result<()> {
    ensure!(!pairs.is_empty(), "expected at least one signed pair");
    let steps = pairs.iter().map(|pair| signed_pair(Path::new(pair), authority)).collect::<Result<Vec<_>>>()?;
    let key: [u8; 32] = Envelope::verify(&steps[0].approvals, crate::signed::POLICY)?.key;
    write(out, &key, now()?, &releases.all()?, &steps)
}

fn signed_pair(pair: &Path, authority: &str) -> Result<Step> {
    policy::verify(pair, authority)?;
    Ok(Step {
        name: pair.file_name().context("expected a pair's folder")?.to_string_lossy().into_owned(),
        catalog: read(&pair.join("catalog.json"), catalog::MAX)?,
        approvals: read(&pair.join("approvals.json"), LIMIT)?,
    })
}

pub fn write(out: &Path, authority: &[u8], now: u64, releases: &[(Envelope, Vec<u8>)], steps: &[Step]) -> Result<()> {
    ensure!(!out.try_exists()?, "choose a new output directory");
    let pending = out.with_added_extension("pending");
    fs::create_dir(&pending)?;
    let packages: Vec<_> = releases.iter().map(|(release, _)| release).collect();
    for package in &packages {
        Envelope::verify(&serde_json::to_vec(package)?, RELEASE)?;
    }
    save(&pending.join("root.json"), &serde_json::to_vec(&json!({"key":authority,"now":now}))?)?;
    save(&pending.join("packages.json"), &serde_json::to_vec(&packages)?)?;
    for (_, asset) in releases {
        save(&pending.join(hash(asset)), asset)?;
    }
    for step in steps {
        let folder = pending.join(&step.name);
        fs::create_dir(&folder)?;
        save(&folder.join("catalog.json"), &step.catalog)?;
        save(&folder.join("approvals.json"), &step.approvals)?;
    }
    fs::File::open(&pending)?.sync_all()?;
    fs::rename(&pending, out)?;
    Ok(())
}

fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}
