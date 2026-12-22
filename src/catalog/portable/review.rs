//! All review evidence comes from immutable Git objects. No worktree files or builds.
use crate::{
    manifest::{self, Scope},
    references::git,
    signed::{hash, pin},
};
use anyhow::{Result, ensure};
use serde::Deserialize;

const REVIEW_LIMIT: usize = 4096;
const METADATA_LIMIT: usize = 64 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Review {
    pub name: String,
    pub version: String,
    pub repository: String,
    pub source: String,
    pub digest: String,
    pub scopes: Vec<Scope>,
    pub official: bool,
    pub publisher: String,
    pub description: String,
}

impl Review {
    pub fn load(id: &str, repo: &str, module: &[u8]) -> Result<Self> {
        ensure!(manifest::segment(id), "invalid id");
        let tree = String::from_utf8(git(&["rev-parse", "HEAD^{commit}"], 65)?)?;
        let tree = tree.trim();
        let bytes = blob(".", tree, &format!("drafts/{id}/portable.toml"), REVIEW_LIMIT)?;
        let review: Self = toml::from_str(std::str::from_utf8(&bytes)?)?;
        review.validate(module)?;
        review.check_link(id, tree)?;
        review.check_source(repo)?;
        Ok(review)
    }

    fn check_source(&self, repo: &str) -> Result<()> {
        // Git reports every gitlink as a commit even when its target is a tree or tag.
        let kind = git(&["-C", repo, "cat-file", "-t", &self.source], REVIEW_LIMIT)?;
        ensure!(kind == b"commit\n", "source pin must identify a commit");
        let cargo = blob(repo, &self.source, "Cargo.toml", METADATA_LIMIT)?;
        let manifest: Cargo = toml::from_str(std::str::from_utf8(&cargo)?)?;
        ensure!(self.version == format!("v{}", manifest.package.version), "wrong source version");
        Ok(())
    }

    fn validate(&self, module: &[u8]) -> Result<()> {
        ensure!(manifest::repository(&self.repository) && manifest::version(&self.version), "invalid reference");
        ensure!(manifest::display_name(&self.name), "invalid name");
        ensure!(manifest::unique_scopes(&self.scopes), "duplicate scopes");
        ensure!(
            self.source.len() == 40 && self.source.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "invalid commit"
        );
        ensure!(pin(&self.digest) && hash(module) == self.digest, "module differs from review");
        Ok(())
    }

    fn check_link(&self, id: &str, tree: &str) -> Result<()> {
        let path = format!("sources/{id}");
        let link = git(&["ls-tree", "--full-tree", tree, "--", &path], REVIEW_LIMIT)?;
        ensure!(link == format!("160000 commit {}\t{path}\n", self.source).as_bytes(), "wrong submodule pin");
        let config = blob_id(".", tree, ".gitmodules", METADATA_LIMIT)?;
        for (field, expected) in [("path", path.clone()), ("url", format!("{}.git", self.repository))] {
            let key = format!("submodule.{path}.{field}");
            let value = git(&["config", "--no-includes", "--blob", &config, "--get-all", &key], REVIEW_LIMIT)?;
            ensure!(value == format!("{expected}\n").as_bytes(), "submodule {field} mismatch");
        }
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

pub(super) fn blob(repo: &str, commit: &str, path: &str, limit: usize) -> Result<Vec<u8>> {
    let oid = blob_id(repo, commit, path, limit)?;
    git(&["-C", repo, "cat-file", "blob", &oid], limit)
}

fn blob_id(repo: &str, commit: &str, path: &str, limit: usize) -> Result<String> {
    let record =
        String::from_utf8(git(&["-C", repo, "ls-tree", "--full-tree", "-l", commit, "--", path], REVIEW_LIMIT)?)?;
    let (oid, name) = crate::references::regular_blob(&record, limit)?;
    ensure!(name == format!("{path}\n"), "unexpected source path");
    Ok(oid.to_string())
}
