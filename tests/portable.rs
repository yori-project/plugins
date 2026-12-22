//! Stage from local Git objects with generated test images and a header-only Wasm module.
use ring::signature::{ED25519, UnparsedPublicKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
const MODULE: &[u8] = b"\0asm\x01\0\0\0";
const SOURCE: &str = "https://github.com/example/planner";

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap().trim().into()
}

fn commit(dir: &Path) -> String {
    git(dir, &["commit", "-qm", "Test revision"]);
    git(dir, &["rev-parse", "HEAD"])
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

struct Fixture {
    dir: PathBuf,
    source: String,
    review: String,
}
impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("portable-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let repo = dir.join("plugin");
        let image = repo.join("release");
        fs::create_dir_all(&image).unwrap();
        fs::create_dir_all(dir.join("drafts/planner")).unwrap();
        for root in [&dir, &repo] {
            git(root, &["init", "--quiet", "--object-format=sha1"]);
        }
        fs::write(repo.join("Cargo.toml"), "[package]\nname='planner'\nversion='1.2.3'").unwrap();
        fs::write(image.join("README.md"), "Reviewed preview").unwrap();
        fs::write(image.join("RELEASE-NOTES.md"), "First release").unwrap();
        let mut png = png::Encoder::new(fs::File::create(image.join("screenshot-1.png")).unwrap(), 1, 1);
        png.set_color(png::ColorType::Rgb);
        png.write_header().unwrap().write_image_data(&[1, 2, 3]).unwrap();
        git(&repo, &["add", "."]);
        let source = commit(&repo);
        git(&dir, &["update-index", "--add", "--cacheinfo", "160000", &source, "sources/planner"]);
        fs::write(
            dir.join(".gitmodules"),
            format!("[submodule \"sources/planner\"]\npath=sources/planner\nurl={SOURCE}.git\n"),
        )
        .unwrap();
        git(&dir, &["add", ".gitmodules"]);
        fs::write(dir.join("guest.wasm"), MODULE).unwrap();
        let review = format!(
            r#"name = "Planner"
repository = "{SOURCE}"
version = "v1.2.3"
source = "{source}"
digest = "{}"
publisher = "Example"
description = "Plan privately"
scopes = ["storage"]
official = false
"#,
            digest(MODULE)
        );
        let fixture = Self { dir, source, review };
        fixture.pin(&fixture.review);
        fixture
    }
    fn pin(&self, review: &str) {
        fs::write(self.dir.join("drafts/planner/portable.toml"), review).unwrap();
        git(&self.dir, &["add", "drafts"]);
        commit(&self.dir);
    }
    fn stage(&self, name: &str) -> bool {
        Command::new(env!("CARGO_BIN_EXE_registry"))
            .current_dir(&self.dir)
            .args(["portable-demo", "planner", "plugin", "guest.wasm", name])
            .status()
            .unwrap()
            .success()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).unwrap();
    }
}

fn json_file(root: &Path, name: &str) -> Value {
    serde_json::from_slice(&fs::read(root.join(name)).unwrap()).unwrap()
}
fn verify(envelope: &Value, domain: &str) -> Value {
    let key: Vec<u8> = serde_json::from_value(envelope["key"].clone()).unwrap();
    let payload = envelope["payload"].as_str().unwrap();
    let signature: Vec<u8> = serde_json::from_value(envelope["signature"].clone()).unwrap();
    UnparsedPublicKey::new(&ED25519, key).verify(format!("{domain}\n{payload}").as_bytes(), &signature).unwrap();
    serde_json::from_str(payload).unwrap()
}

#[test]
fn the_reviewed_commit_supplies_the_preview_and_three_distinct_policy_decisions() {
    let f = Fixture::new("signed");
    fs::write(f.dir.join("plugin/release/README.md"), "Uncommitted changes").unwrap();
    fs::write(f.dir.join("drafts/planner/portable.toml"), "Broken draft").unwrap();
    assert!(f.stage("staged"));
    assert!(!f.stage("staged"));
    let path = f.dir.join("staged");
    let catalog = json_file(&path, "catalog.json");
    let catalog_hash = digest(&fs::read(path.join("catalog.json")).unwrap());
    let package = &json_file(&path, "packages.json")[0];
    let authority = json_file(&path, "root.json");
    assert_ne!(package["key"], authority["key"]);
    assert_eq!(catalog[0]["release"], *package);
    assert_eq!(catalog[0]["readme"], "Reviewed preview");
    let manifest = verify(package, "yori-panel-release-v1");
    assert_eq!(manifest["source"], f.source);
    assert_eq!(manifest["target"], "wasm32-wasip1");
    assert!(manifest.get("team").is_none());
    assert_eq!(manifest["digest"], digest(&fs::read(path.join("panel-v4.wasm")).unwrap()));
    assert_eq!(manifest["scopes"], json!(["storage"]));
    let mut bytes: Vec<u8> = serde_json::from_value(package["key"].clone()).unwrap();
    bytes.extend_from_slice(package["payload"].as_str().unwrap().as_bytes());
    let fingerprint = digest(&bytes);
    for (generation, name) in [(1, "listed.json"), (2, "approvals.json"), (3, "blocked.json")] {
        let response = json_file(&path, name);
        assert_eq!(response["key"], authority["key"]);
        let policy = verify(&response, "yori-panel-approvals-v1");
        assert_eq!(policy["catalog"], catalog_hash);
        assert_eq!(policy["generation"], generation);
        assert_eq!(policy["approvals"], if generation == 2 { json!([fingerprint]) } else { json!([]) });
        let mut blocked = vec![fingerprint.clone(), digest(MODULE)];
        blocked.sort();
        assert_eq!(policy["blocked"], if generation == 3 { json!(blocked) } else { json!([]) });
    }
    let key: Vec<u8> = serde_json::from_value(authority["key"].clone()).unwrap();
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    let trusted_by = |authority: &str| {
        let mut verify = Command::new(env!("CARGO_BIN_EXE_registry"));
        verify.current_dir(&f.dir).args(["verify", "staged", authority]).status().unwrap().success()
    };
    // `verify` reads the approved response, and only for the key that signed it.
    assert!(trusted_by(&hex));
    assert!(!trusted_by(&"ab".repeat(32)));
}

#[test]
fn rejects_unreviewed_bytes_version_source_or_permissions() {
    let f = Fixture::new("pins");
    for module in [b"wasm".to_vec(), [MODULE, b"x"].concat(), vec![0; 2 * 1024 * 1024]] {
        fs::write(f.dir.join("guest.wasm"), module).unwrap();
        assert!(!f.stage("staged"));
    }
    fs::write(f.dir.join("guest.wasm"), MODULE).unwrap();
    for (old, new) in [
        ("1.2.3", "1.2.4"),
        (&f.source[..], &"1".repeat(40)),
        (SOURCE, "https://github.com/another/planner"),
        ("storage", "terminal"),
        ("storage", "storage\", \"storage"),
    ] {
        f.pin(&f.review.replace(old, new));
        assert!(!f.stage("staged"));
    }
    assert!(!f.dir.join("staged").exists());
    assert!(!f.dir.join("staged.pending").exists());
}

#[test]
fn a_gitlink_must_point_directly_to_a_commit() {
    let f = Fixture::new("object-types");
    let repo = f.dir.join("plugin");
    git(&repo, &["tag", "-a", "release", "-m", "Sample tag"]);
    for reference in ["HEAD^{tree}", "refs/tags/release"] {
        let object = git(&repo, &["rev-parse", reference]);
        git(&f.dir, &["update-index", "--cacheinfo", "160000", &object, "sources/planner"]);
        f.pin(&f.review.replace(&f.source, &object));
        assert!(!f.stage("staged"), "{reference} was accepted as a commit");
        assert!(!f.dir.join("staged").exists());
    }
}

#[test]
fn replacement_refs_cannot_change_the_reviewed_source() {
    let f = Fixture::new("replace");
    let repo = f.dir.join("plugin");
    fs::write(repo.join("release/README.md"), "Substituted preview").unwrap();
    git(&repo, &["add", "release"]);
    let replacement = commit(&repo);
    git(&repo, &["replace", &f.source, &replacement]);
    assert_eq!(git(&repo, &["show", &format!("{}:release/README.md", f.source)]), "Substituted preview");
    assert!(f.stage("staged"));
    assert_eq!(json_file(&f.dir.join("staged"), "catalog.json")[0]["readme"], "Reviewed preview");
}

#[test]
fn a_listing_must_name_the_submodule_of_the_commit_under_review() {
    let f = Fixture::new("listing");
    let folder = f.dir.join("community/planner");
    fs::create_dir_all(&folder).unwrap();
    let pin = "c".repeat(64);
    let listing = format!(
        "repository = '{SOURCE}'\nversion = 'v1.2.3'\nfingerprint = '{pin}'\npublisher = 'Example'\n\
         description = 'Plan'\nreadme = '{pin}'\nnotes = '{pin}'\nscreenshots = ['{pin}']\n\
         [portable]\nsource = '{}'\ndigest = '{pin}'\n",
        "1".repeat(40)
    );
    fs::write(folder.join("plugin.toml"), listing).unwrap();
    for commit in ["HEAD", &git(&f.dir, &["rev-parse", "HEAD"])] {
        let output = Command::new(env!("CARGO_BIN_EXE_registry"))
            .current_dir(&f.dir)
            .args(["validate", ".", "catalog.json", commit])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("wrong submodule pin"));
    }
}
