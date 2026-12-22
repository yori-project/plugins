//! Cargo downloads with a network, so a source may only name crates.io.
use crate::read;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{fs, path::Path};
use toml::{Table, Value};

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
const LIMIT: usize = 1024 * 1024;

/// The lock says what is downloaded. Cargo contacts a place that only a
/// manifest names before it notices that the lock lacks it.
pub(super) fn check(source: &Path) -> Result<()> {
    locked(&read(&source.join("Cargo.lock"), LIMIT).context("a committed Cargo.lock")?)?;
    manifests(source)
}

fn manifests(folder: &Path) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            manifests(&path)?;
        } else if path.file_name().is_some_and(|name| name == "Cargo.toml") {
            declared(&read(&path, LIMIT)?).with_context(|| format!("{}", path.display()))?;
        }
    }
    Ok(())
}

fn declared(manifest: &[u8]) -> Result<()> {
    let manifest: Table = toml::from_str(std::str::from_utf8(manifest)?)?;
    if let Some(patches) = manifest.get("patch").and_then(Value::as_table) {
        ensure!(patches.keys().all(|source| source == "crates-io"), "patches a source other than crates.io");
    }
    ensure!(!names_a_place(&manifest), "names a dependency outside crates.io");
    Ok(())
}

/// Whether any table in it has the keys of such a dependency. In a list of
/// dependencies the same words are names of crates.
fn names_a_place(table: &Table) -> bool {
    table.iter().any(|(name, value)| match value {
        Value::Table(inner) if name.ends_with("dependencies") => inner.values().any(is_place),
        value => is_place(value),
    })
}

fn is_place(value: &Value) -> bool {
    let Some(table) = value.as_table() else { return false };
    ["git", "registry", "registry-index"].iter().any(|key| table.get(*key).is_some_and(Value::is_str))
        || names_a_place(table)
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
fn locked(lock: &[u8]) -> Result<()> {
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
