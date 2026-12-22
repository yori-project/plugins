use super::*;
#[test]
fn unknown_or_malformed_references_fail() {
    let root = std::env::temp_dir().join(format!("bad-registry-{}", std::process::id()));
    let folder = root.join("community/example");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("plugin.toml"), "url = 'file:///etc/passwd'").unwrap();
    assert!(catalog::build(&root, "HEAD", &github::Github).is_err());
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn permanent_denial_survives_approval_attempts() {
    let pin = "a".repeat(64);
    let mut policy = policy::Policy::default();
    let digest = "b".repeat(64);
    let release = |fingerprint: &str| evidence::Reviewed { fingerprint: fingerprint.into(), digest: digest.clone() };
    policy.approve(release(&pin)).unwrap();
    assert!(policy.approve(release(&pin)).is_err());
    policy.withdraw(&pin).unwrap();
    assert!(policy.approvals.is_empty() && policy.blocked.is_empty());
    policy.block(pin.clone(), digest.clone());
    assert!(policy.approve(release(&pin)).is_err());
    assert!(policy.approve(release(&"f".repeat(64))).is_err());
    assert!(policy.blocked.contains(&pin));
}
mod example;

#[test]
fn missing_tree_and_dangling_references_cannot_erase_discovery() {
    let root = std::env::temp_dir().join(format!("registry-directory-{}", std::process::id()));
    assert!(catalog::build(&root, "HEAD", &github::Github).is_err());
    std::fs::create_dir(&root).unwrap();
    assert_eq!(catalog::build(&root, "HEAD", &github::Github).unwrap(), b"[]");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("missing", root.join("official")).unwrap();
        assert!(catalog::build(&root, "HEAD", &github::Github).is_err());
    }
    std::fs::remove_dir_all(root).unwrap();
}
