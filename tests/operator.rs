//! Run the public operator contract with two synthetic keys, entirely offline.
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn key() -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap()
}
fn stage(root: &Path, prev: &str, name: &str, op: &[&str]) -> bool {
    let authority: String = key().public_key().as_ref().iter().map(|b| format!("{b:02x}")).collect();
    let mut child = Command::new(env!("CARGO_BIN_EXE_registry"))
        .current_dir(root)
        .args(["stage", prev, if prev == "init" { "catalog.json" } else { "reuse" }, name, &authority])
        .args(op)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&[7; 32]).unwrap();
    child.wait().unwrap().success()
}
fn publisher(root: &Path, pair: Ed25519KeyPair) -> String {
    let payload=json!({"api":4,"id":"sample","name":"Sample","repository":"https://github.com/example/sample","team":"DEMO123456","scopes":[],"asset":"sample-aarch64-apple-darwin","target":"aarch64-apple-darwin","version":"v1.0.0","digest":"b".repeat(64)}).to_string();
    let signature = pair.sign(format!("yori-panel-release-v1\n{payload}").as_bytes());
    let envelope = json!({"key":pair.public_key().as_ref(),"payload":payload,"signature":signature.as_ref()});
    fs::write(root.join("release"), envelope.to_string()).unwrap();
    Sha256::digest([pair.public_key().as_ref(), payload.as_bytes()].concat())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn read(root: &Path, name: &str) -> Value {
    let signed: Value = serde_json::from_slice(&fs::read(root.join(name).join("approvals.json")).unwrap()).unwrap();
    serde_json::from_str(signed["payload"].as_str().unwrap()).unwrap()
}
fn replace_first_policy(root: &Path, policy: Value) {
    let file = root.join("first/approvals.json");
    let mut envelope: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let payload = policy.to_string();
    envelope["signature"] = json!(key().sign(format!("yori-panel-approvals-v1\n{payload}").as_bytes()).as_ref());
    envelope["payload"] = json!(payload);
    fs::write(file, envelope.to_string()).unwrap();
}

fn block_sample(root: &Path, output: &str) -> bool {
    let pin = publisher(root, Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap());
    stage(root, "first", output, &["block", "release", &pin])
}

#[test]
fn fingerprint_requires_a_verified_release() {
    with_initial_policy("fingerprint", |root| {
        let pin = publisher(root, Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap());
        let fingerprint = || {
            Command::new(env!("CARGO_BIN_EXE_registry"))
                .current_dir(root)
                .args(["fingerprint", "release"])
                .output()
                .unwrap()
        };
        let result = fingerprint();
        assert!(result.status.success());
        assert_eq!(String::from_utf8(result.stdout).unwrap().trim(), pin);
        let file = root.join("release");
        let changed = fs::read_to_string(&file).unwrap().replace("Sample", "Changed");
        fs::write(file, changed).unwrap();
        let result = fingerprint();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
    });
}

#[test]
fn no_weekly_publication_or_implicit_unlimited_approval() {
    with_initial_policy("on-change", |root| {
        let policy = read(root, "first");
        assert_eq!(policy.get("expires"), Some(&Value::Null));
        assert!(!stage(root, "first", "unchanged", &[]));
        assert!(!root.join("first/successor").exists());
        let mut omitted = policy;
        omitted.as_object_mut().unwrap().remove("expires");
        replace_first_policy(root, omitted);
        let authority: String = key().public_key().as_ref().iter().map(|b| format!("{b:02x}")).collect();
        assert!(!verify(root, "first", &authority));
    });
}

#[test]
fn stage_and_reserve_a_single_successor() {
    let root = std::env::temp_dir().join(format!("registry-operator-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let root = root.as_path();
    fs::write(root.join("catalog.json"), "[]").unwrap();
    let pin = publisher(root, Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap());
    assert!(stage(root, "init", "first", &[]));
    assert!(!stage(root, "first", "wrong", &["approve", "release", &"f".repeat(64)]));
    assert!(stage(root, "first", "second", &["approve", "release", &pin]));
    assert_eq!(read(root, "second")["approvals"], json!([pin]));
    assert!(!stage(root, "first", "fork", &["block", "release", &pin]));
    assert!(stage(root, "second", "third", &["withdraw", &pin]));
    assert_eq!(read(root, "third")["approvals"], json!([]));
    assert!(stage(root, "third", "fourth", &["block", "release", &pin]));
    assert!(!stage(root, "fourth", "override", &["approve", "release", &pin]));
    assert!(!stage(root, "fourth", "duplicate", &["block", "release", &pin]));
    let last = read(root, "fourth");
    assert_eq!(last["generation"], 4);
    assert!(last["blocked"].as_array().unwrap().contains(&json!(pin)));
    fs::write(root.join("fourth/catalog.json"), "[] ").unwrap();
    let other = publisher(root, Ed25519KeyPair::from_seed_unchecked(&[8; 32]).unwrap());
    assert!(!stage(root, "fourth", "modified", &["block", "release", &other]));
    fs::remove_dir_all(root).unwrap();
}

fn with_initial_policy(name: &str, check: impl FnOnce(&Path)) {
    let root = std::env::temp_dir().join(format!("registry-{name}-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::write(root.join("catalog.json"), "[]").unwrap();
    assert!(stage(&root, "init", "first", &[]));
    check(&root);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn bootstrap_is_reserved_once_even_with_another_output() {
    with_initial_policy("bootstrap", |root| {
        fs::create_dir(root.join("other")).unwrap();
        assert!(!stage(root, "init", "other/another", &[]));
        assert!(!root.join("other/another").exists());
        assert!(!root.join("other/another.pending").exists());
    });
}

#[test]
fn clock_rejection_does_not_consume_the_successor() {
    with_initial_policy("clock", |root| {
        let file = root.join("first/approvals.json");
        let original = fs::read(&file).unwrap();
        let mut policy = read(root, "first");
        let future = policy["issued"].as_u64().unwrap() + 86400;
        policy["issued"] = json!(future);
        replace_first_policy(root, policy);
        assert!(!block_sample(root, "second"));
        assert!(!root.join("first/successor").exists());
        fs::write(file, original).unwrap();
        assert!(block_sample(root, "second"));
    });
}

#[test]
fn pending_output_conflicts_are_rejected_before_reservation() {
    with_initial_policy("pending", |root| {
        fs::create_dir(root.join("gen.2.pending")).unwrap();
        fs::create_dir(root.join("gen.pending")).unwrap();
        assert!(!block_sample(root, "gen.2"));
        assert!(!root.join("first/successor").exists());
        assert!(block_sample(root, "gen.3"));
        assert!(root.join("gen.2.pending").exists());
        assert!(root.join("gen.pending").exists());
    });
}

fn verify(root: &Path, pair: &str, authority: &str) -> bool {
    Command::new(env!("CARGO_BIN_EXE_registry"))
        .current_dir(root)
        .args(["verify", pair, authority])
        .stdin(Stdio::null())
        .status()
        .unwrap()
        .success()
}

#[test]
fn offline_review_requires_a_matching_public_key_and_authentic_pair() {
    with_initial_policy("verify", |root| {
        let authority: String = key().public_key().as_ref().iter().map(|b| format!("{b:02x}")).collect();
        assert!(verify(root, "first", &authority));
        assert!(!verify(root, "first", &"0".repeat(64)));
        assert!(!root.join("first/successor").exists());
        fs::write(root.join("first/catalog.json"), "[] ").unwrap();
        assert!(!verify(root, "first", &authority));
        fs::write(root.join("first/catalog.json"), "[]").unwrap();
        let mut payload = read(root, "first");
        payload["expires"] = json!(2);
        payload["issued"] = json!(1);
        replace_first_policy(root, payload);
        assert!(!verify(root, "first", &authority));
        assert!(stage(root, "first", "migrated", &[]));
        assert!(verify(root, "migrated", &authority));
        assert_eq!(read(root, "migrated").get("expires"), Some(&Value::Null));
        assert!(!stage(root, "migrated", "unchanged", &[]));
        let current = root.join("migrated/approvals.json");
        let mut envelope: Value = serde_json::from_slice(&fs::read(&current).unwrap()).unwrap();
        envelope["signature"][0] = json!(envelope["signature"][0].as_u64().unwrap() ^ 1);
        fs::write(current, envelope.to_string()).unwrap();
        assert!(!verify(root, "migrated", &authority));
    });
}

#[test]
fn authority_key_misuse_can_be_blocked_but_never_approved() {
    with_initial_policy("separation", |root| {
        let pin = publisher(root, key());
        assert!(!stage(root, "first", "bad", &["approve", "release", &pin]));
        assert!(stage(root, "first", "blocked", &["block", "release", &pin]));
        assert!(read(root, "blocked")["blocked"].as_array().unwrap().contains(&json!(pin)));
    });
}
