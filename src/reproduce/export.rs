//! Write a commit's raw blobs. `git archive` and a checkout would both let
//! the source's own attributes change what is built.
use crate::references::git;
use anyhow::{Context, Result, ensure};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Component, Path},
};

const TREE_LIMIT: usize = 1024 * 1024;
const FILES: usize = 4096;
const TOTAL: usize = 64 * 1024 * 1024;

pub(super) fn commit(repo: &str, commit: &str, out: &Path) -> Result<()> {
    let tree = String::from_utf8(git(&["-C", repo, "ls-tree", "--full-tree", "-rlz", commit], TREE_LIMIT)?)?;
    let entries = tree.split_terminator('\0').map(Entry::parse).collect::<Result<Vec<_>>>()?;
    ensure!(entries.len() <= FILES && entries.iter().map(|e| e.size).sum::<usize>() <= TOTAL, "source too large");
    for entry in entries {
        let path = out.join(entry.path);
        fs::create_dir_all(path.parent().context("missing parent")?)?;
        entry.create(&path)?.write_all(&git(&["-C", repo, "cat-file", "blob", entry.oid], entry.size)?)?;
    }
    Ok(())
}

struct Entry<'a> {
    executable: bool,
    oid: &'a str,
    size: usize,
    path: &'a str,
}

impl<'a> Entry<'a> {
    fn parse(line: &'a str) -> Result<Self> {
        let (meta, path) = line.split_once('\t').context("invalid Git record")?;
        let fields = meta.split_ascii_whitespace().collect::<Vec<_>>();
        let [mode @ ("100644" | "100755"), "blob", oid, size] = fields.as_slice() else {
            anyhow::bail!("{path} is a link or nested repository")
        };
        let parts = Path::new(path).components().collect::<Vec<_>>();
        ensure!(parts.iter().all(|part| matches!(part, Component::Normal(_))), "unsafe source path");
        // Cargo would let this file choose the compiler, linker and registry.
        ensure!(!parts.iter().any(|part| part.as_os_str() == ".cargo"), "{path} would change how Cargo builds");
        Ok(Self { executable: *mode == "100755", oid, size: size.parse()?, path })
    }

    fn create(&self, path: &Path) -> Result<File> {
        let mode = if self.executable { 0o755 } else { 0o644 };
        Ok(OpenOptions::new().write(true).create_new(true).mode(mode).open(path)?)
    }
}
