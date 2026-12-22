//! Review public references or sign a previously validated catalog offline.
mod catalog;
mod github;
mod macho;
mod manifest;
mod policy;
mod references;
mod reproduce;
mod signed;
mod source;
#[cfg(test)]
mod tests;

use anyhow::{Result, bail, ensure};
use std::{fs, io::Read, path::Path};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let arguments = args.collect::<Vec<_>>();
    match (command.as_str(), arguments.as_slice()) {
        ("portable-demo", [id, source, module, out]) => {
            catalog::portable::stage(id, source, Path::new(module), Path::new(out))
        }
        ("candidate", [root, publisher, description]) => {
            print!("{}", catalog::candidate::generate(Path::new(root), publisher, description)?);
            Ok(())
        }
        ("verify", [pair, authority]) => policy::verify(Path::new(pair), authority),
        ("references", [commit, out]) => references::extract(commit, Path::new(out)),
        ("validate", [root, out]) => validate(root, "HEAD", out),
        ("validate", [root, out, commit]) => validate(root, commit, out),
        ("build", [source, commit, out]) => reproduce::build(source, commit, Path::new(out)).map(drop),
        ("reproduce", [id, source, out]) => reproduce::check(id, "HEAD", source, Path::new(out)),
        ("reproduce", [id, source, out, commit]) => reproduce::check(id, commit, source, Path::new(out)),
        ("stage", [previous, catalog, out, authority, operation @ ..]) => {
            policy::stage(previous, catalog, Path::new(out), authority, operation)
        }
        _ => bail!(
            "expected portable-demo ID SOURCE MODULE OUTPUT, candidate DIRECTORY PUBLISHER DESCRIPTION, references SHA DIRECTORY, validate ROOT CATALOG [COMMIT], build SOURCE COMMIT DIRECTORY, reproduce ID SOURCE DIRECTORY [COMMIT], verify PAIR PUBLIC_KEY or stage PREVIOUS CATALOG OUTPUT PUBLIC_KEY [ACTION MANIFEST PIN]"
        ),
    }
}
fn validate(root: &str, commit: &str, out: &str) -> Result<()> {
    fs::write(out, catalog::build(Path::new(root), commit, &github::Github)?)?;
    Ok(())
}
fn read(path: &Path, max: usize) -> Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    ensure!(meta.is_file() && meta.len() <= max as u64, "expected bounded regular file");
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(max as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= max, "input too large");
    Ok(bytes)
}
