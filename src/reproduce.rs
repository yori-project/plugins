//! Build a portable plugin from its pinned source, away from every key.
//! Validation and signing never call this.
mod export;
mod sandbox;
use crate::{
    catalog,
    evidence::{RECORD, Record},
    manifest::{PORTABLE_ASSET, PORTABLE_TARGET},
    read,
    signed::{self, Envelope, hash},
    source::{self, Pin},
};
use anyhow::{Context, Result, ensure};
use sandbox::{Limits, Network, Sandbox};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::Write,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Stdio,
};

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
const LOCK_LIMIT: usize = 1024 * 1024;
const DOWNLOAD_LIMIT: u64 = 512 * 1024 * 1024;

/// Fail unless the pin for `id` in this catalogue commit is what its source
/// builds. A commit under review is only read, never checked out.
pub fn check(id: &str, commit: &str, repo: &str, out: &Path) -> Result<()> {
    let tree = source::resolve(commit)?;
    let pin = catalog::pin_for(id, &tree)?;
    pin.check_link(id, &tree)?;
    matching(&pin, repo, out)
}

/// The same for a release that has no listing, from its signed manifest.
pub fn check_release(release: &Path, repo: &str, out: &Path) -> Result<()> {
    let (_, manifest) = Envelope::release(&read(release, signed::LIMIT)?, PORTABLE_TARGET)?;
    matching(&Pin::of(&manifest)?, repo, out)
}

fn matching(pin: &Pin, repo: &str, out: &Path) -> Result<()> {
    pin.check_source(repo)?;
    let work = Workspace::create(out)?;
    let module = work.build(repo, &pin.commit)?;
    let digest = hash(&module);
    ensure!(digest == pin.digest, "the source builds {digest}, but the reference pins {}", pin.digest);
    let record = serde_json::to_vec(&Record::now(pin)?)?;
    work.publish(&[(PORTABLE_ASSET, &module), (RECORD, &record)])?;
    println!("{} {} reproduces its pinned module {digest}", pin.repository, pin.version);
    println!("record {}", hash(&record));
    Ok(())
}

/// Build one commit twice without a network. Keep the module only if both
/// builds agree.
pub fn build(repo: &str, commit: &str, out: &Path) -> Result<()> {
    let work = Workspace::create(out)?;
    let module = work.build(repo, commit)?;
    work.publish(&[(PORTABLE_ASSET, &module)])?;
    println!("{}  {}", hash(&module), out.join(PORTABLE_ASSET).display());
    Ok(())
}

/// Everything on disk while a build runs, beside where its result will go.
/// Submitted code can write to none of it.
struct Workspace {
    root: PathBuf,
    out: PathBuf,
}

/// Downloading runs no submitted code. Its result crosses to the builds as
/// one archive, which only a sandbox opens.
const DOWNLOAD: &str = "cargo fetch --locked >&2; exec tar -C /cargo -cf - .";
const COMPILE: &str = r#"tar -C /cargo -xf -
cargo build --locked --offline --release --target wasm32-wasip1 </dev/null >&2"#;
/// Print the one program a finished build left, never through a link.
const COLLECT: &str = r#"
cd -P /target/wasm32-wasip1/release
[ "$PWD" = /target/wasm32-wasip1/release ] || { echo "the build replaced its output folder" >&2; exit 1; }
set -- *.wasm
[ "$#" = 1 ] && [ -f "$1" ] && [ ! -L "$1" ] || { echo "expected exactly one program in the package" >&2; exit 1; }
exec cat -- "$1""#;

impl Workspace {
    fn create(out: &Path) -> Result<Self> {
        ensure!(!out.try_exists()?, "choose a new output directory");
        let root = out.with_added_extension("pending");
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .context("an earlier build left its workspace, or the parent folder is missing")?;
        Ok(Self { root: root.canonicalize()?, out: out.to_owned() })
    }

    fn build(&self, repo: &str, commit: &str) -> Result<Vec<u8>> {
        source::check_commit(repo, commit)?;
        let source = self.root.join("source");
        fs::create_dir(&source)?;
        export::commit(repo, commit, &source)?;
        check_dependencies(&read(&source.join("Cargo.lock"), LOCK_LIMIT).context("a committed Cargo.lock")?)?;
        let sandbox = Sandbox::new(&source, Limits::BUILD)?;
        let archive = self.root.join("dependencies.tar");
        println!("downloading dependencies");
        let mut file = File::create_new(&archive)?;
        sandbox.run(Network::Allowed, DOWNLOAD, Stdio::null(), (&mut file, DOWNLOAD_LIMIT))?;
        let compile = |which| {
            println!("{which} build");
            let mut module = Vec::new();
            let input = File::open(&archive)?.into();
            sandbox.run(Network::Denied, &[COMPILE, COLLECT].concat(), input, (&mut module, catalog::MAX as u64))?;
            catalog::check_module(&module)?;
            anyhow::Ok(module)
        };
        let first = compile("first")?;
        ensure!(first == compile("second")?, "two builds of the same source differ");
        Ok(first)
    }

    /// One rename, so an output folder is always complete.
    fn publish(&self, files: &[(&str, &[u8])]) -> Result<()> {
        let result = self.root.join("result");
        fs::create_dir(&result)?;
        for (name, bytes) in files {
            let mut file = File::create_new(result.join(name))?;
            file.write_all(bytes)?;
            file.sync_all()?;
        }
        fs::rename(result, &self.out)?;
        Ok(())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Err(why) = fs::remove_dir_all(&self.root) {
            eprintln!("could not remove {}: {why}", self.root.display());
        }
    }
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
