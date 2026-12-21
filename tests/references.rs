//! Untrusted Git trees must never be checked out or executed.
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn object(root: &Path, args: &[&str], input: &str) -> String {
    let mut command =
        Command::new("git").current_dir(root).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    command.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let output = command.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}
fn inspect(root: &Path, tree: &str) -> bool {
    Command::new(env!("CARGO_BIN_EXE_registry"))
        .current_dir(root)
        .args(["references", tree, "candidate"])
        .status()
        .unwrap()
        .success()
}
#[test]
fn only_regular_submission_blobs_are_materialized() {
    let root = std::env::temp_dir().join(format!("registry-blob-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let root = root.as_path();
    object(root, &["init", "-q", "--bare"], "");
    let blob = object(root, &["hash-object", "-w", "--stdin"], "sample");
    let tree = |input: &str| object(root, &["mktree"], input);
    let candidate = |mode: &str| {
        let entry = tree(&format!("{mode} blob {blob}\tplugin.toml\n"));
        let folder = tree(&format!("040000 tree {entry}\texample\n"));
        tree(&format!("040000 tree {folder}\tcommunity\n100755 blob {blob}\tbuild.rs\n"))
    };
    assert!(inspect(root, &candidate("100644")));
    assert_eq!(fs::read(root.join("candidate/community/example/plugin.toml")).unwrap(), b"sample");
    assert!(!root.join("candidate/build.rs").exists());
    fs::remove_dir_all(root.join("candidate")).unwrap();
    assert!(!inspect(root, &candidate("120000")));
    assert!(!inspect(root, &candidate("100755")));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_pull_request_without_listings_materializes_an_empty_catalog() {
    let root = std::env::temp_dir().join(format!("registry-empty-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    object(&root, &["init", "-q", "--bare"], "");
    for contents in [
        "".to_owned(),
        format!("100644 blob {}\tREADME.md\n", object(&root, &["hash-object", "-w", "--stdin"], "sample")),
    ] {
        let tree = object(&root, &["mktree"], &contents);
        assert!(inspect(&root, &tree));
        assert!(
            Command::new(env!("CARGO_BIN_EXE_registry"))
                .current_dir(&root)
                .args(["validate", "candidate", "catalog.json"])
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(fs::read(root.join("catalog.json")).unwrap(), b"[]");
        fs::remove_dir(root.join("candidate")).unwrap();
    }
    fs::remove_dir_all(root).unwrap();
}
