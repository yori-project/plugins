//! Build a portable plugin from its pinned source, away from every key.
//! Validation and signing never call this.
mod export;
mod sandbox;
use crate::{
    catalog,
    manifest::{PORTABLE_ASSET, PORTABLE_TARGET},
    read,
    signed::hash,
    source,
};
use anyhow::{Context, Result, ensure};
use sandbox::{Network, Sandbox};
use serde::Deserialize;
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
const LOCK_LIMIT: usize = 1024 * 1024;

/// Fail unless the pin for `id` in this catalogue commit is what its source
/// builds. A commit under review is only read, never checked out.
pub fn check(id: &str, commit: &str, repo: &str, out: &Path) -> Result<()> {
    let tree = source::resolve(commit)?;
    let pin = catalog::pin_for(id, &tree)?;
    pin.check_link(id, &tree)?;
    pin.check_source(repo)?;
    let digest = build(repo, &pin.commit, out)?;
    ensure!(digest == pin.digest, "the source builds {digest}, but the reference pins {}", pin.digest);
    println!("{id} {} reproduces its pinned module", pin.version);
    Ok(())
}

/// Build one commit twice without a network. Keep the module only if both
/// builds agree, and return its digest.
pub fn build(repo: &str, commit: &str, out: &Path) -> Result<String> {
    source::check_commit(repo, commit)?;
    ensure!(!out.try_exists()?, "choose a new output directory");
    let work = Workspace::create(&out.with_added_extension("pending"))?;
    export::commit(repo, commit, &work.source)?;
    check_dependencies(&read(&work.source.join("Cargo.lock"), LOCK_LIMIT).context("a committed Cargo.lock")?)?;
    let sandbox = Sandbox::new(&work.source, &work.cargo, work.root.join("log"))?;
    sandbox.cargo(Network::Allowed, &work.first, &["fetch", "--locked"])?;
    let first = work.compile(&sandbox, &work.first)?;
    let second = work.compile(&sandbox, &work.second)?;
    ensure!(first == second, "two builds of the same source differ");
    fs::create_dir(out)?;
    fs::write(out.join(PORTABLE_ASSET), &first)?;
    let digest = hash(&first);
    println!("{digest}  {}", out.join(PORTABLE_ASSET).display());
    Ok(digest)
}

struct Workspace {
    root: PathBuf,
    source: PathBuf,
    cargo: PathBuf,
    first: PathBuf,
    second: PathBuf,
}

impl Workspace {
    fn create(root: &Path) -> Result<Self> {
        let private = |path: &Path| fs::DirBuilder::new().mode(0o700).create(path);
        private(root).context("an earlier build left its workspace, or the parent folder is missing")?;
        let root = root.canonicalize()?;
        let [source, cargo, first, second] = ["source", "cargo", "first", "second"].map(|name| root.join(name));
        for path in [&source, &cargo, &first, &second] {
            private(path)?;
        }
        Ok(Self { root, source, cargo, first, second })
    }

    fn compile(&self, sandbox: &Sandbox, target: &Path) -> Result<Vec<u8>> {
        let build = ["build", "--locked", "--offline", "--release", "--target", PORTABLE_TARGET];
        sandbox.cargo(Network::Denied, target, &build)?;
        built_module(target)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Err(why) = fs::remove_dir_all(&self.root) {
            eprintln!("could not remove {}: {why}", self.root.display());
        }
    }
}

/// The one program a finished build left. The build owned this folder, so
/// never follow a link inside it.
fn built_module(target: &Path) -> Result<Vec<u8>> {
    let release = target.join(PORTABLE_TARGET).join("release");
    ensure!(release.canonicalize()? == release, "the build replaced its output folder with a link");
    let mut modules = Vec::new();
    for entry in fs::read_dir(&release)? {
        let path = entry?.path();
        if path.extension().is_some_and(|kind| kind == "wasm") {
            modules.push(path);
        }
    }
    let [module] = modules.as_slice() else { anyhow::bail!("expected exactly one program in the package") };
    let bytes = read(module, catalog::MAX)?;
    catalog::check_module(&bytes)?;
    Ok(bytes)
}

#[derive(Deserialize)]
struct Lock {
    #[serde(default)]
    package: Vec<Locked>,
    /// Patches nothing uses. Cargo would still contact their source.
    patch: Option<toml::Table>,
}
#[derive(Deserialize)]
struct Locked {
    name: String,
    source: Option<String>,
    checksum: Option<String>,
}

/// Path dependencies have no source. Outside the export they do not exist
/// in the sandbox.
fn check_dependencies(lock: &[u8]) -> Result<()> {
    let lock: Lock = toml::from_str(std::str::from_utf8(lock)?)?;
    ensure!(lock.patch.is_none(), "Cargo.lock holds an unused patch");
    for package in lock.package {
        let trusted = match &package.source {
            None => true,
            Some(source) => source == CRATES_IO && package.checksum.is_some(),
        };
        ensure!(trusted, "{} is not a checksummed crates.io dependency", package.name);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
