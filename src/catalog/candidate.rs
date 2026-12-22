//! Prepare a reference from the exact local release assets. Reviewers
//! must still validate the reference against the published GitHub release.
use super::*;
use crate::github::TARGET;

pub fn generate(root: &Path, publisher: &str, description: &str) -> Result<String> {
    ensure!(root.symlink_metadata()?.is_dir(), "expected a release directory");
    let (release, manifest) = signed_executable(root)?;
    let images = screenshots(root)?;
    let entry = Entry {
        official: false,
        publisher: publisher.into(),
        description: description.into(),
        release,
        readme: read_text(&root.join("README.md"), README_LIMIT)?,
        notes: read_text(&root.join("RELEASE-NOTES.md"), NOTES_LIMIT)?,
        screenshots: images.iter().map(|image| STANDARD.encode(image)).collect(),
    };
    validate(&serde_json::to_vec(&[&entry])?, TARGET)?;
    let portable =
        manifest.portable().then(|| Portable { source: manifest.revision.clone(), digest: manifest.digest.clone() });
    let reference = Reference {
        repository: manifest.repository,
        version: manifest.version,
        fingerprint: entry.release.fingerprint(),
        publisher: entry.publisher,
        description: entry.description,
        readme: hash(entry.readme.as_bytes()),
        notes: hash(entry.notes.as_bytes()),
        screenshots: images.iter().map(|image| hash(image)).collect(),
        portable,
    };
    Ok(toml::to_string(&reference)?)
}

fn signed_executable(root: &Path) -> Result<(Envelope, manifest::Manifest)> {
    let [native, portable] = [TARGET, PORTABLE_TARGET].map(|t| root.join(format!("yori-panel-{t}.json")));
    let path = match (native.try_exists()?, portable.try_exists()?) {
        (true, false) => native,
        (false, true) => portable,
        _ => anyhow::bail!("expected one signed manifest, native or portable"),
    };
    let envelope = read(&path, LIMIT)?;
    let (release, manifest) = Envelope::release(&envelope, TARGET)?;
    check_executable(&read(&root.join(&manifest.asset), MAX)?, &manifest)?;
    Ok((release, manifest))
}

fn read_text(path: &Path, limit: usize) -> Result<String> {
    Ok(String::from_utf8(read(path, limit)?)?)
}

fn screenshots(root: &Path) -> Result<Vec<Vec<u8>>> {
    let mut count = 0;
    for entry in fs::read_dir(root)? {
        if entry?.file_name().as_encoded_bytes().starts_with(b"screenshot-") {
            count += 1;
        }
    }
    ensure!(SCREENSHOTS.contains(&count), "expected one to three numbered screenshots");
    (1..=count).map(|n| read(&root.join(format!("screenshot-{n}.png")), LIMIT)).collect()
}
