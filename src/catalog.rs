pub mod candidate;
pub mod portable;
use crate::{
    github::Source,
    manifest::{self, PORTABLE_TARGET},
    read,
    signed::{Envelope, LIMIT, hash, pin},
    source::{self, Pin},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
pub const MAX: usize = 2 * 1024 * 1024;
const PIXELS: usize = 16 * 1024 * 1024;
const README_LIMIT: usize = 16384;
const NOTES_LIMIT: usize = 4096;
const SCREENSHOTS: std::ops::RangeInclusive<usize> = 1..=3;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    repository: String,
    version: String,
    fingerprint: String,
    publisher: String,
    description: String,
    readme: String,
    notes: String,
    screenshots: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    portable: Option<Portable>,
}
/// What the publisher claims a portable module was built from. Only
/// `reproduce` shows that it was.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Portable {
    source: String,
    digest: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    official: bool,
    publisher: String,
    description: String,
    release: Envelope,
    readme: String,
    notes: String,
    screenshots: Vec<String>,
}
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: usize,
    digest: Option<String>,
}

/// Resolve every reference in `root`. Portable ones are checked against the
/// submodules of `commit`, in the repository this runs in.
pub fn build(root: &Path, commit: &str, source: &impl Source) -> Result<Vec<u8>> {
    ensure!(root.symlink_metadata()?.is_dir(), "expected a registry directory");
    let mut entries = BTreeMap::new();
    let mut total = 0;
    for kind in ["official", "community"] {
        let dir = root.join(kind);
        match dir.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            meta => ensure!(meta?.is_dir(), "unsafe root"),
        }
        for item in fs::read_dir(dir)? {
            let item = item?;
            ensure!(item.file_type()?.is_dir() && entries.len() < 128, "invalid registry directory");
            let id = item.file_name().into_string().map_err(|_| anyhow::anyhow!("invalid id"))?;
            let path = item.path();
            ensure!(fs::read_dir(&path)?.count() == 1, "only plugin.toml allowed");
            let bytes = read(&path.join("plugin.toml"), 4096)?;
            let reference: Reference = toml::from_str(std::str::from_utf8(&bytes)?)?;
            reference.check_submodule(&id, commit)?;
            let entry = reference.resolve(&id, kind == "official", source)?;
            total += serde_json::to_vec(&entry)?.len();
            ensure!(total <= MAX && entries.insert(id, entry).is_none(), "catalog limit or duplicate id");
        }
    }
    let bytes = serde_json::to_vec(&entries.into_values().collect::<Vec<_>>())?;
    validate(&bytes, source.target())?;
    Ok(bytes)
}
pub struct Publication {
    pub publisher_key: [u8; 32],
    pub fingerprint: String,
    pub digest: String,
}

pub fn validate(bytes: &[u8], target: &str) -> Result<Vec<Publication>> {
    ensure!(bytes.len() <= MAX, "catalog too large");
    let entries: Vec<Entry> = serde_json::from_slice(bytes)?;
    ensure!(entries.len() <= 128, "too many entries");
    let mut pixels = PIXELS;
    let mut ids = BTreeSet::new();
    let mut repos = BTreeSet::new();
    let mut publications = Vec::new();
    for entry in entries {
        let (_, m) = Envelope::release(&serde_json::to_vec(&entry.release)?, target)?;
        ensure!(ids.insert(m.id) && repos.insert(m.repository), "duplicate identity");
        entry.validate_content(&mut pixels)?;
        publications.push(Publication {
            publisher_key: entry.release.key,
            fingerprint: entry.release.fingerprint(),
            digest: m.digest,
        });
    }
    Ok(publications)
}
impl Entry {
    fn validate_content(&self, pixels: &mut usize) -> Result<()> {
        ensure!(line(&self.publisher, 60) && line(&self.description, 180), "invalid attribution");
        ensure!(text(&self.readme, README_LIMIT) && text(&self.notes, NOTES_LIMIT), "invalid release copy");
        ensure!(SCREENSHOTS.contains(&self.screenshots.len()), "expected one to three screenshots");
        for image in &self.screenshots {
            png(&STANDARD.decode(image)?, pixels)?;
        }
        Ok(())
    }
}
fn line(value: &str, max: usize) -> bool {
    text(value, max) && value.bytes().all(|b| b == b' ' || b.is_ascii_graphic())
}
fn text(value: &str, max: usize) -> bool {
    !value.trim().is_empty()
        && value.len() <= max
        && value.chars().all(|c| {
            matches!(c, '\n' | '\r' | '\t')
                || (!c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        })
}
impl Reference {
    fn resolve(self, id: &str, official: bool, source: &impl Source) -> Result<Entry> {
        let tag = self.fetch_release(source)?;
        let release = self.verify_binary(id, &tag, source)?;
        let asset = |name: &str, max| tag.asset(source, &self.repository, name, max);
        let readme = asset("README.md", README_LIMIT)?;
        ensure!(hash(&readme) == self.readme && hash(tag.body.as_bytes()) == self.notes, "copy mismatch");
        let mut screenshots = vec![];
        for (i, pin) in self.screenshots.iter().enumerate() {
            let bytes = asset(&format!("screenshot-{}.png", i + 1), LIMIT)?;
            ensure!(&hash(&bytes) == pin, "image mismatch");
            screenshots.push(STANDARD.encode(bytes));
        }
        Ok(Entry {
            official,
            publisher: self.publisher,
            description: self.description,
            release,
            readme: String::from_utf8(readme)?,
            notes: tag.body,
            screenshots,
        })
    }
    fn pin(&self) -> Result<Pin> {
        let portable = self.portable.as_ref().context("not a portable plugin")?;
        Ok(Pin {
            repository: self.repository.clone(),
            version: self.version.clone(),
            commit: portable.source.clone(),
            digest: portable.digest.clone(),
        })
    }
    fn check_submodule(&self, id: &str, commit: &str) -> Result<()> {
        if self.portable.is_some() {
            self.pin()?.check_link(id, &source::resolve(commit)?)?;
        }
        Ok(())
    }
    fn fetch_release(&self, source: &impl Source) -> Result<Release> {
        ensure!(manifest::repository(&self.repository) && manifest::version(&self.version), "invalid reference");
        ensure!(pin(&self.fingerprint) && SCREENSHOTS.contains(&self.screenshots.len()), "missing pins");
        let bytes = source.fetch(&self.repository, &self.version, None, 1024 * 1024)?;
        let tag: Release = serde_json::from_slice(&bytes)?;
        ensure!(tag.tag_name == self.version && !tag.draft && !tag.prerelease, "wrong release");
        Ok(tag)
    }
    fn verify_binary(&self, id: &str, tag: &Release, source: &impl Source) -> Result<Envelope> {
        let asset = |name: &str, max| tag.asset(source, &self.repository, name, max);
        let target = if self.portable.is_some() { PORTABLE_TARGET } else { source.target() };
        let bytes = asset(&format!("yori-panel-{target}.json"), LIMIT)?;
        let (release, m) = Envelope::release(&bytes, source.target())?;
        ensure!(release.fingerprint() == self.fingerprint && m.id == id, "wrong release identity");
        ensure!(m.repository == self.repository && m.version == self.version, "wrong release source");
        ensure!(m.target == target, "wrong release type");
        if let Some(portable) = &self.portable {
            ensure!(m.revision == portable.source && m.digest == portable.digest, "release differs from its reference");
        }
        check_executable(&asset(&m.asset, MAX)?, &m)?;
        Ok(release)
    }
}
fn check_executable(executable: &[u8], manifest: &manifest::Manifest) -> Result<()> {
    ensure!(hash(executable) == manifest.digest, "executable mismatch");
    if manifest.portable() {
        check_module(executable)?;
    }
    if manifest.target == crate::github::TARGET {
        crate::macho::validate(executable)?;
    }
    Ok(())
}
/// The size and header the app accepts. The runner validates the rest.
pub fn check_module(bytes: &[u8]) -> Result<()> {
    ensure!(bytes.len() <= MAX - size_of::<u32>() && bytes.starts_with(b"\0asm\x01\0\0\0"), "expected Wasm module");
    Ok(())
}
impl Release {
    fn asset(&self, source: &impl Source, repo: &str, name: &str, max: usize) -> Result<Vec<u8>> {
        let mut matching = self.assets.iter().filter(|a| a.name == name);
        let asset = matching.next().context("missing asset")?;
        ensure!(
            matching.next().is_none() && asset.state == "uploaded" && (1..=max).contains(&asset.size),
            "invalid asset"
        );
        let bytes = source.fetch(repo, &self.tag_name, Some(name), asset.size)?;
        ensure!(bytes.len() == asset.size, "asset truncated");
        if let Some(digest) = &asset.digest {
            ensure!(*digest == format!("sha256:{}", hash(&bytes)), "asset digest mismatch");
        }
        Ok(bytes)
    }
}
fn png(bytes: &[u8], remaining: &mut usize) -> Result<()> {
    ensure!(bytes.len() <= LIMIT, "image too large");
    let mut decoder =
        png::Decoder::new_with_limits(std::io::Cursor::new(bytes), png::Limits { bytes: 2048 * 2048 * 4 + 64 * 1024 });
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let info = reader.info();
    ensure!(info.width <= 2048 && info.height <= 2048 && info.animation_control.is_none(), "unsupported dimensions");
    ensure!(
        info.bit_depth == png::BitDepth::Eight && matches!(info.color_type, png::ColorType::Rgb | png::ColorType::Rgba),
        "expected RGB8 or RGBA8"
    );
    *remaining =
        remaining.checked_sub((info.width * info.height) as usize).context("total screenshot pixels exceeded")?;
    let mut buffer = vec![0; reader.output_buffer_size().context("image size")?];
    let frame = reader.next_frame(&mut buffer)?;
    if frame.color_type == png::ColorType::Rgba {
        ensure!(buffer[..frame.buffer_size()].as_chunks::<4>().0.iter().any(|p| p[3] != 0), "invisible screenshot");
    }
    reader.finish()?;
    Ok(())
}

/// The pin a committed listing or draft holds for `id`.
pub fn pin_for(id: &str) -> Result<Pin> {
    ensure!(manifest::segment(id), "invalid id");
    let tree = source::resolve("HEAD")?;
    for kind in ["official", "community"] {
        if let Ok(bytes) = source::blob(".", &tree, &format!("{kind}/{id}/plugin.toml"), 4096) {
            let reference: Reference = toml::from_str(std::str::from_utf8(&bytes)?)?;
            return reference.pin();
        }
    }
    Ok(portable::Review::read(id, &tree)?.pin())
}

#[cfg(test)]
mod tests;
