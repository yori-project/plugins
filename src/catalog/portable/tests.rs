//! A production listing of a portable release, answered as GitHub would.
use super::*;
use crate::{catalog, github::Source, signed::hash};
use std::{cell::RefCell, collections::BTreeMap, fs};

const REPOSITORY: &str = "https://github.com/example/planner";

struct Published(RefCell<BTreeMap<String, Vec<u8>>>);
impl Source for Published {
    fn target(&self) -> &str {
        crate::github::TARGET
    }
    fn fetch(&self, _: &str, tag: &str, asset: Option<&str>, _: usize) -> Result<Vec<u8>> {
        let assets = self.0.borrow();
        if let Some(name) = asset {
            return Ok(assets[name].clone());
        }
        let listed: Vec<_> =
            assets.iter().map(|(name, b)| json!({"name":name,"size":b.len(),"state":"uploaded"})).collect();
        Ok(json!({"tag_name":tag,"draft":false,"prerelease":false,"body":"First","assets":listed})
            .to_string()
            .into_bytes())
    }
}

fn reference(source: &str, digest: &str, fingerprint: &str, image: &[u8]) -> catalog::Reference {
    let text = json!({
        "repository":REPOSITORY,"version":"v1.0.0","fingerprint":fingerprint,"publisher":"Example",
        "description":"Plan privately","readme":hash(b"# Planner"),"notes":hash(b"First"),
        "screenshots":[hash(image)],"portable":{"source":source,"digest":digest}
    });
    serde_json::from_value(text).unwrap()
}

fn release(module: &[u8], source: &str) -> Envelope {
    let payload = json!({
        "api":API,"id":"planner","name":"Planner","repository":REPOSITORY,"version":"v1.0.0",
        "target":PORTABLE_TARGET,"asset":PORTABLE_ASSET,"scopes":[],"source":source,"digest":hash(module)
    });
    Envelope::sign_release(&ephemeral().unwrap(), payload.to_string()).unwrap()
}

fn published(module: &[u8], release: &Envelope, image: &[u8]) -> Published {
    Published(RefCell::new(BTreeMap::from([
        ("yori-panel-wasm32-wasip1.json".into(), serde_json::to_vec(release).unwrap()),
        (PORTABLE_ASSET.into(), module.to_vec()),
        ("README.md".into(), b"# Planner".to_vec()),
        ("screenshot-1.png".into(), image.to_vec()),
    ])))
}

#[test]
fn a_listing_needs_the_same_source_digest_and_module_as_its_signed_release() {
    let module = b"\0asm\x01\0\0\0".as_slice();
    let (source, other) = ("a".repeat(40), "b".repeat(40));
    let image = catalog::tests::png_bytes(4, png::ColorType::Rgb, false);
    let release = release(module, &source);
    let github = published(module, &release, &image);
    let resolve = |source: &str, digest: &str| {
        reference(source, digest, &release.fingerprint(), &image).resolve("planner", false, &github)
    };
    let entry = resolve(&source, &hash(module)).unwrap();
    assert!(resolve(&other, &hash(module)).is_err());
    assert!(resolve(&source, &hash(b"another module")).is_err());
    github.0.borrow_mut().insert(PORTABLE_ASSET.into(), [module, b"x"].concat());
    assert!(resolve(&source, &hash(module)).is_err());
    let catalog = serde_json::to_vec(&[entry]).unwrap();
    let listed = catalog::validate(&catalog, crate::github::TARGET).unwrap();
    assert_eq!(listed[0].digest, hash(module));
}

#[test]
fn a_published_module_the_app_would_refuse_is_never_listed() {
    let source = "a".repeat(40);
    let image = catalog::tests::png_bytes(4, png::ColorType::Rgb, false);
    let mut oversize = b"\0asm\x01\0\0\0".to_vec();
    oversize.resize(MAX - 3, 0);
    for module in [oversize, b"native program".to_vec()] {
        let release = release(&module, &source);
        let github = published(&module, &release, &image);
        let reference = reference(&source, &hash(&module), &release.fingerprint(), &image);
        assert!(reference.resolve("planner", false, &github).is_err());
    }
}

#[test]
fn approving_a_portable_release_needs_evidence_and_blocking_does_not() {
    let folder = std::env::temp_dir().join(format!("portable-decision-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    let release = release(b"module", &"a".repeat(40));
    let file = folder.join("release.json");
    fs::write(&file, serde_json::to_vec(&release).unwrap()).unwrap();
    let decide = |policy: &mut Policy, action: &str| {
        let operation = [action.to_owned(), file.display().to_string(), release.fingerprint()];
        policy.decide(&operation, "authority", now().unwrap())
    };
    let (_, manifest) = Envelope::release(&serde_json::to_vec(&release).unwrap(), PORTABLE_TARGET).unwrap();
    let mut policy = Policy::default();
    assert!(decide(&mut policy, "approve").unwrap_err().to_string().contains("attestation"));
    policy.approve(reproduced(&release, &manifest, "authority", now().unwrap()).unwrap()).unwrap();
    assert_eq!(policy.approvals, [release.fingerprint()]);
    decide(&mut policy, "block").unwrap();
    assert!(policy.approvals.is_empty());
    assert!(policy.blocked.contains(&release.fingerprint()) && policy.blocked.contains(&hash(b"module")));
    assert!(decide(&mut policy, "approve").is_err());
    fs::remove_dir_all(folder).unwrap();
}
