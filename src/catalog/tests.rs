use super::*;
use crate::signed::RELEASE;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::json;
pub fn png_bytes(side: u32, kind: png::ColorType, transparent: bool) -> Vec<u8> {
    let mut result = vec![];
    let mut encoder = png::Encoder::new(&mut result, side, side);
    encoder.set_color(kind);
    encoder.set_depth(png::BitDepth::Eight);
    if kind == png::ColorType::Rgb && transparent {
        encoder.set_trns(vec![0; 6])
    }
    let count = side as usize * side as usize * kind.samples();
    let mut pixels = vec![0; count];
    if kind == png::ColorType::Rgba && !transparent {
        pixels[3] = 1;
    }
    encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    result
}
fn row(id: &str, bytes: &[u8], n: usize) -> serde_json::Value {
    let key = Ed25519KeyPair::from_seed_unchecked(&[25; 32]).unwrap();
    let payload=json!({"name":"Example","version":"v1.0.0","repository":format!("https://github.com/sample/{id}"),"team":"DEMO123456","api":4,"target":crate::github::TARGET,"asset":"sample-aarch64-apple-darwin","scopes":[],"id":id,"digest":"a".repeat(64)}).to_string();
    let release = Envelope {
        key: key.public_key().as_ref().try_into().unwrap(),
        signature: key.sign(format!("{RELEASE}{payload}").as_bytes()).as_ref().to_vec(),
        payload,
    };
    json!({"publisher":"Example","description":"Example","official":false,"release":release,"readme":"# Example","notes":"New","screenshots":vec![STANDARD.encode(bytes);n]})
}
#[test]
fn invisible_pixels_including_rgb_transparency_are_refused() {
    for kind in [png::ColorType::Rgb, png::ColorType::Rgba] {
        for transparent in [false, true] {
            let sample = row("one", &png_bytes(4, kind, transparent), 1);
            assert_eq!(
                validate(&serde_json::to_vec(&[sample]).unwrap(), crate::github::TARGET).is_ok(),
                !transparent,
                "{kind:?} transparent={transparent}"
            );
        }
    }
}
#[test]
fn pixel_limit_is_global_even_across_plugins() {
    let image = png_bytes(2048, png::ColorType::Rgb, false);
    for n in [2, 3] {
        let sample = vec![row("one", &image, 2), row("two", &image, n)];
        assert_eq!(validate(&serde_json::to_vec(&sample).unwrap(), crate::github::TARGET).is_ok(), n == 2);
    }
}

#[test]
fn local_candidate_has_exact_pins_and_rejects_inconsistent_files() {
    let root = std::env::temp_dir().join(format!("candidate-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let image = png_bytes(4, png::ColorType::Rgb, false);
    let executable: Vec<_> =
        [0xfeedfacfu32, 0x0100000c, 0, 2, 2, 40, 0, 0, 0x80000028, 24, 0, 0, 0, 0, 0x1d, 16, 72, 4, 0]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
    let mut entry = row("sample", &image, 1);
    let mut payload: serde_json::Value = serde_json::from_str(entry["release"]["payload"].as_str().unwrap()).unwrap();
    payload["digest"] = json!(hash(&executable));
    let payload = payload.to_string();
    let key = Ed25519KeyPair::from_seed_unchecked(&[25; 32]).unwrap();
    entry["release"]["signature"] = json!(key.sign(format!("{RELEASE}{payload}").as_bytes()).as_ref());
    entry["release"]["payload"] = json!(payload);
    let manifest = serde_json::to_vec(&entry["release"]).unwrap();
    let target = crate::github::TARGET;
    fs::write(root.join(format!("yori-panel-{target}.json")), &manifest).unwrap();
    let binary = root.join(format!("sample-{target}"));
    fs::write(&binary, &executable).unwrap();
    fs::write(root.join("README.md"), "# Example\n").unwrap();
    fs::write(root.join("RELEASE-NOTES.md"), "Hello\r\n").unwrap();
    fs::write(root.join("screenshot-1.png"), &image).unwrap();
    let candidate = || candidate::generate(&root, "Example", "Description");
    let reference: Reference = toml::from_str(&candidate().unwrap()).unwrap();
    assert_eq!(reference.fingerprint, Envelope::release(&manifest, target).unwrap().0.fingerprint());
    assert_eq!(reference.readme, hash(b"# Example\n"));
    assert_eq!(reference.notes, hash(b"Hello\r\n"));
    assert_eq!(reference.screenshots, [hash(&image)]);
    fs::write(root.join("screenshot-3.png"), &image).unwrap();
    assert!(candidate().is_err());
    fs::remove_file(root.join("screenshot-3.png")).unwrap();
    fs::write(&binary, [0]).unwrap();
    assert!(candidate().is_err());
    fs::remove_dir_all(root).unwrap();
}
