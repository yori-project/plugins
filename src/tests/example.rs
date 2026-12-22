use super::*;
use crate::{
    evidence::Reviewed,
    github::Source,
    policy::Policy,
    signed::{Envelope, hash},
};
use ring::signature::Ed25519KeyPair;
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path};
const TARGET: &str = "x86_64-unknown-linux-musl";
const NOTES: &str = "Refined board controls and keyboard navigation.";
const NOW: u64 = 1797746118;
struct Offline {
    target: &'static str,
    assets: BTreeMap<String, Vec<u8>>,
}
impl Source for Offline {
    fn target(&self) -> &str {
        self.target
    }
    fn fetch(&self, _: &str, tag: &str, asset: Option<&str>, _: usize) -> Result<Vec<u8>> {
        if let Some(name) = asset {
            return Ok(self.assets[name].clone());
        }
        let assets=self.assets.iter().map(|(name,bytes)|json!({"name":name,"size":bytes.len(),"state":"uploaded","digest":format!("sha256:{}",hash(bytes))})).collect::<Vec<_>>();
        Ok(serde_json::to_vec(
            &json!({"id":1,"author":{"login":"example"},"tag_name":tag,"draft":false,"prerelease":false,"body":NOTES,"assets":assets}),
        )?)
    }
}
fn submission(root: &Path, file: &str, target: &'static str) -> Result<(Vec<u8>, Reviewed)> {
    let sample = Path::new("target/sample");
    let bytes = fs::read(sample.join(file))?;
    let (signed, m) = Envelope::release(&bytes, target)?;
    let fingerprint = signed.fingerprint();
    let readme=b"# Notebook\nKeep notes beside your work.\n\n## Getting started\n- Use List to search across notes.\n- Drag cards between columns in Board.\n- Allow private storage to restore drafts.\n".to_vec();
    let image = fs::read(sample.join("notebook.png"))?;
    let folder = root.join("official/notebook");
    fs::create_dir_all(&folder)?;
    fs::write(
        folder.join("plugin.toml"),
        format!(
            r#"repository = "{}"
version = "{}"
fingerprint = "{fingerprint}"
publisher = "Yori Project"
description = "Capture ideas, search notes and organise your board offline."
readme = "{}"
notes = "{}"
screenshots = ["{}"]
"#,
            m.repository,
            m.version,
            hash(&readme),
            hash(NOTES.as_bytes()),
            hash(&image)
        ),
    )?;
    let mut source = Offline {
        target,
        assets: BTreeMap::from([
            (format!("yori-panel-{target}.json"), bytes),
            (m.asset.clone(), fs::read(sample.join(&m.asset))?),
            ("README.md".into(), readme),
            ("screenshot-1.png".into(), image),
        ]),
    };
    let catalog = catalog::build(root, "HEAD", &source)?;
    assert_eq!(catalog::validate(&catalog, github::TARGET).is_ok(), target == github::TARGET);
    for name in source.assets.clone().keys() {
        let saved = source.assets[name].clone();
        source.assets.get_mut(name).unwrap()[0] ^= 1;
        assert!(catalog::build(root, "HEAD", &source).is_err());
        source.assets.insert(name.clone(), saved);
    }
    Ok((catalog, Reviewed::check(&signed, &m, "", None, NOW)?))
}
#[test]
#[ignore = "requires the compiled offline sample and synthetic test authority"]
fn stage_sample() -> Result<()> {
    let seed = fs::read(std::env::var_os("TEST_AUTHORITY").unwrap())?;
    let key = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let root = Path::new("target/proof");
    fs::create_dir(root)?;
    let (catalog, old) = submission(&root.join("pr"), &format!("notebook-{TARGET}.json"), TARGET)?;
    let (update, new) = submission(&root.join("update-pr"), "update.json", TARGET)?;
    let (mac, _) = submission(&root.join("apple-pr"), "notebook-aarch64-apple-darwin.json", github::TARGET)?;
    fs::write(root.join("apple-catalog.json"), mac)?;
    let mut policy = Policy { generation: 9, ..Default::default() };
    let write = |p: &mut Policy, name: &str, bytes: &[u8]| -> Result<()> {
        p.advance(NOW, bytes)?;
        policy::publish_pair(&root.join(name), bytes, || p.sign(&key))
    };
    write(&mut policy, "unlisted", b"[]")?;
    let pin = old.fingerprint.clone();
    let again = Reviewed { fingerprint: pin.clone(), digest: old.digest.clone() };
    policy.approve(old)?;
    write(&mut policy, "approved-url", b"[]")?;
    policy.withdraw(&pin)?;
    write(&mut policy, "withdrawn", b"[]")?;
    write(&mut policy, "listed", &catalog)?;
    policy.approve(again)?;
    write(&mut policy, "approved", &catalog)?;
    write(&mut policy, "update", &update)?;
    policy.block(new.fingerprint, new.digest);
    write(&mut policy, "blocked", &update)
}
