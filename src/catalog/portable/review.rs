//! A committed draft of one portable plugin, for the test catalogue.
use crate::{
    manifest::{self, Scope},
    signed::hash,
    source::{self, Pin},
};
use anyhow::{Result, ensure};
use serde::Deserialize;

const REVIEW_LIMIT: usize = 4096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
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
        let tree = source::resolve("HEAD")?;
        let review = Self::read(id, &tree)?;
        ensure!(manifest::display_name(&review.name), "invalid name");
        ensure!(manifest::unique_scopes(&review.scopes), "duplicate scopes");
        ensure!(hash(module) == review.digest, "module differs from review");
        let pin = review.pin();
        pin.check_link(id, &tree)?;
        pin.check_source(repo)?;
        Ok(review)
    }

    pub fn read(id: &str, tree: &str) -> Result<Self> {
        let bytes = source::blob(".", tree, &format!("drafts/{id}/portable.toml"), REVIEW_LIMIT)?;
        Ok(toml::from_str(std::str::from_utf8(&bytes)?)?)
    }

    pub fn pin(&self) -> Pin {
        Pin {
            repository: self.repository.clone(),
            version: self.version.clone(),
            commit: self.source.clone(),
            digest: self.digest.clone(),
        }
    }
}
