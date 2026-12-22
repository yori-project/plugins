//! Review public references or sign a previously validated catalog offline.
mod catalog;
mod evidence;
mod github;
mod macho;
mod manifest;
mod policy;
mod references;
mod rehearsal;
mod reproduce;
mod signed;
mod source;
#[cfg(test)]
mod tests;

use anyhow::{Result, bail, ensure};
use rehearsal::Releases;
use std::{fs, io::Read, path::Path};

const USAGE: &str = "expected one of
  build SOURCE COMMIT DIRECTORY
  candidate DIRECTORY PUBLISHER DESCRIPTION
  fingerprint RELEASE
  validate ROOT CATALOG [COMMIT]
  references COMMIT DIRECTORY
  reproduce ID SOURCE DIRECTORY [COMMIT]
  reproduce-release RELEASE SOURCE DIRECTORY
  attest RELEASE REPRODUCTION RECORD_SHA256 REVIEWER_PUBLIC_KEY
  stage PREVIOUS CATALOG OUTPUT PUBLIC_KEY [DECISION]
  verify PAIR PUBLIC_KEY
  portable-demo ID SOURCE MODULE OUTPUT
  rehearse RELEASES ROOT CATALOG COMMIT
  pack PUBLIC_KEY RELEASES OUTPUT PAIR...";

fn main() -> Result<()> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let words = arguments.iter().map(String::as_str).collect::<Vec<_>>();
    match words.as_slice() {
        ["fingerprint", release] => print_fingerprint(Path::new(release)),
        ["attest", release, reproduction, built, reviewer] => {
            evidence::attest(Path::new(release), Path::new(reproduction), built, reviewer)
        }
        ["stage", previous, catalog, out, authority, ..] => {
            policy::stage(previous, catalog, Path::new(out), authority, &arguments[5..])
        }
        ["verify", pair, authority] => policy::verify(Path::new(pair), authority),
        ["portable-demo", id, source, module, out] => {
            catalog::portable::stage(id, source, Path::new(module), Path::new(out))
        }
        ["rehearse", releases, root, out, commit] => validate(root, commit, out, &Releases(releases.into())),
        ["pack", authority, releases, out, ..] => {
            rehearsal::pack(authority, &Releases(releases.into()), Path::new(out), &arguments[4..])
        }
        other => prepare_release(other),
    }
}

fn print_fingerprint(release: &Path) -> Result<()> {
    let bytes = read(release, signed::LIMIT)?;
    let (verified, _) = signed::Envelope::release(&bytes, github::TARGET)?;
    println!("{}", verified.fingerprint());
    Ok(())
}

fn prepare_release(arguments: &[&str]) -> Result<()> {
    match arguments {
        ["build", source, commit, out] => reproduce::build(source, commit, Path::new(out)),
        ["reproduce", id, source, out] => reproduce::check(id, "HEAD", source, Path::new(out)),
        ["reproduce", id, source, out, commit] => reproduce::check(id, commit, source, Path::new(out)),
        ["reproduce-release", release, source, out] => {
            reproduce::check_release(Path::new(release), source, Path::new(out))
        }
        ["candidate", root, publisher, description] => print_candidate(Path::new(root), publisher, description),
        ["validate", root, out] => validate(root, "HEAD", out, &github::Github),
        ["validate", root, out, commit] => validate(root, commit, out, &github::Github),
        ["references", commit, out] => references::extract(commit, Path::new(out)),
        _ => bail!(USAGE),
    }
}

fn print_candidate(root: &Path, publisher: &str, description: &str) -> Result<()> {
    print!("{}", catalog::candidate::generate(root, publisher, description)?);
    Ok(())
}

fn validate(root: &str, commit: &str, out: &str, releases: &impl github::Source) -> Result<()> {
    fs::write(out, catalog::build(Path::new(root), commit, releases)?)?;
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
