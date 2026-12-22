//! Inspect objects without a candidate worktree, filters or executable files.
use crate::manifest;
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
};
const MAX_TREE: usize = 32768;
const MAX_REFERENCE: usize = 4096;
pub fn extract(commit: &str, output: &Path) -> Result<()> {
    ensure!(oid(commit), "expected full Git object id");
    let bytes = git(&["ls-tree", "--full-tree", "-rlz", commit, "--", "official", "community"], MAX_TREE)?;
    let tree = std::str::from_utf8(&bytes)?;
    let blobs = tree.split_terminator('\0').map(blob).collect::<Result<Vec<_>>>()?;
    ensure!(blobs.len() <= 128, "too many references");
    fs::create_dir(output)?;
    for (hash, path) in blobs {
        let file = output.join(path);
        let content = git(&["cat-file", "blob", hash], MAX_REFERENCE)?;
        fs::create_dir_all(file.parent().context("missing parent")?)?;
        fs::write(file, content)?;
    }
    Ok(())
}
fn oid(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn blob(line: &str) -> Result<(&str, &str)> {
    let (hash, path) = regular_blob(line, MAX_REFERENCE)?;
    let parts = path.split('/').collect::<Vec<_>>();
    let ["official" | "community", id, "plugin.toml"] = parts.as_slice() else {
        anyhow::bail!("invalid registry path")
    };
    ensure!(manifest::segment(id), "invalid registry id");
    Ok((hash, path))
}
pub(crate) fn regular_blob(line: &str, limit: usize) -> Result<(&str, &str)> {
    let (meta, path) = line.split_once('\t').context("invalid Git record")?;
    let fields = meta.split_ascii_whitespace().collect::<Vec<_>>();
    let ["100644", "blob", hash, size] = fields.as_slice() else { anyhow::bail!("only regular references allowed") };
    ensure!(oid(hash) && size.parse::<usize>()? <= limit, "invalid reference size or hash");
    Ok((hash, path))
}
pub(crate) fn git(args: &[&str], max: usize) -> Result<Vec<u8>> {
    let mut child = Command::new("git")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .args(args)
        .stdout(Stdio::piped())
        .spawn()?;
    let mut bytes = vec![];
    child.stdout.take().context("missing pipe")?.take(max as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(child.wait()?.success() && bytes.len() <= max, "Git failed or exceeded limit");
    Ok(bytes)
}
