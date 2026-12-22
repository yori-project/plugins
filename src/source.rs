//! A plugin's reviewed source, read only from immutable Git objects.
use crate::{
    manifest::{self, Manifest},
    references::{git, regular_blob},
    signed,
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;

const RECORD_LIMIT: usize = 4096;
const METADATA_LIMIT: usize = 64 * 1024;

pub struct Pin {
    pub repository: String,
    /// The release tag, `v` and the package's own version.
    pub version: String,
    pub commit: String,
    pub digest: String,
}

impl Pin {
    /// What a signed portable release says it was built from.
    pub fn of(release: &Manifest) -> Result<Self> {
        ensure!(release.portable(), "expected a portable release");
        Ok(Self {
            repository: release.repository.clone(),
            version: release.version.clone(),
            commit: release.revision.clone(),
            digest: release.digest.clone(),
        })
    }

    fn validate(&self) -> Result<()> {
        ensure!(manifest::repository(&self.repository) && manifest::version(&self.version), "invalid reference");
        ensure!(manifest::commit(&self.commit), "invalid commit");
        ensure!(signed::pin(&self.digest), "invalid digest");
        Ok(())
    }

    /// The catalogue commit `tree` holds `sources/<id>` at this commit of this
    /// repository.
    pub fn check_link(&self, id: &str, tree: &str) -> Result<()> {
        self.validate()?;
        let path = format!("sources/{id}");
        let link = git(&["ls-tree", "--full-tree", tree, "--", &path], RECORD_LIMIT)?;
        ensure!(link == format!("160000 commit {}\t{path}\n", self.commit).as_bytes(), "wrong submodule pin");
        let config = blob_id(".", tree, ".gitmodules", METADATA_LIMIT)?;
        for (field, expected) in [("path", path.clone()), ("url", format!("{}.git", self.repository))] {
            let key = format!("submodule.{path}.{field}");
            let value = git(&["config", "--no-includes", "--blob", &config, "--get-all", &key], RECORD_LIMIT)?;
            ensure!(value == format!("{expected}\n").as_bytes(), "submodule {field} mismatch");
        }
        Ok(())
    }

    /// The local clone `repo` has this commit, and it is this version.
    pub fn check_source(&self, repo: &str) -> Result<()> {
        self.validate()?;
        check_commit(repo, &self.commit)?;
        let cargo = blob(repo, &self.commit, "Cargo.toml", METADATA_LIMIT)?;
        let manifest: Cargo = toml::from_str(std::str::from_utf8(&cargo)?)?;
        ensure!(self.version == format!("v{}", manifest.package.version), "wrong source version");
        Ok(())
    }
}

#[derive(Deserialize)]
struct Cargo {
    package: Package,
}
#[derive(Deserialize)]
struct Package {
    version: String,
}

/// Git reports every gitlink as a commit even when its target is a tree or tag.
pub fn check_commit(repo: &str, commit: &str) -> Result<()> {
    ensure!(manifest::commit(commit), "expected a full lowercase commit");
    let kind = git(&["-C", repo, "cat-file", "-t", commit], RECORD_LIMIT)?;
    ensure!(kind == b"commit\n", "source pin must identify a commit");
    Ok(())
}

/// The full id of a commit in the catalogue this runs in.
pub fn resolve(reference: &str) -> Result<String> {
    ensure!(reference == "HEAD" || manifest::commit(reference), "expected HEAD or a full commit");
    let id = git(&["rev-parse", "--verify", &format!("{reference}^{{commit}}")], 65)?;
    Ok(String::from_utf8(id)?.trim().to_owned())
}

pub fn blob(repo: &str, commit: &str, path: &str, limit: usize) -> Result<Vec<u8>> {
    let oid = blob_id(repo, commit, path, limit)?;
    git(&["-C", repo, "cat-file", "blob", &oid], limit)
}

fn blob_id(repo: &str, commit: &str, path: &str, limit: usize) -> Result<String> {
    let record =
        String::from_utf8(git(&["-C", repo, "ls-tree", "--full-tree", "-l", commit, "--", path], RECORD_LIMIT)?)?;
    let (oid, name) = regular_blob(&record, limit).with_context(|| format!("cannot read {path}"))?;
    ensure!(name == format!("{path}\n"), "unexpected source path");
    Ok(oid.to_string())
}
