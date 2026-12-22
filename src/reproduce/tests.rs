use super::*;

fn lock(source: &str) -> String {
    format!("version = 4\n[[package]]\nname = \"dep\"\nversion = \"1.0.0\"\n{source}")
}

#[test]
fn only_checksummed_crates_io_or_local_dependencies() {
    let checksum = format!("checksum = \"{}\"\n", "a".repeat(64));
    let crates_io = format!("source = \"{CRATES_IO}\"\n");
    for allowed in [String::new(), format!("{crates_io}{checksum}")] {
        check_dependencies(lock(&allowed).as_bytes()).unwrap();
    }
    for refused in [
        crates_io,
        format!("source = \"git+https://github.com/example/dep#{}\"\n", "b".repeat(40)),
        format!("source = \"registry+https://example.invalid/index\"\n{checksum}"),
    ] {
        assert!(check_dependencies(lock(&refused).as_bytes()).is_err(), "{refused}");
    }
    let unused = "[[patch.unused]]\nname = \"other\"\nversion = \"1.0.0\"\nsource = \"git+http://127.0.0.1/other\"\n";
    assert!(check_dependencies(format!("{}{unused}", lock("")).as_bytes()).is_err());
}

#[test]
fn output_replaced_with_a_link_is_never_followed() {
    use std::os::unix::fs::symlink;
    let root = std::env::temp_dir().join(format!("built-module-{}", std::process::id()));
    let (target, host) = (root.join("target"), root.join("host"));
    let release = target.join(PORTABLE_TARGET).join("release");
    fs::create_dir_all(&release).unwrap();
    fs::create_dir(&host).unwrap();
    let module = b"\0asm\x01\0\0\0";
    fs::write(host.join("planted.wasm"), module).unwrap();
    fs::write(release.join("planner.wasm"), module).unwrap();
    assert_eq!(built_module(&target).unwrap(), module);
    fs::remove_file(release.join("planner.wasm")).unwrap();
    symlink(host.join("planted.wasm"), release.join("planner.wasm")).unwrap();
    assert!(built_module(&target).is_err());
    fs::remove_dir_all(&release).unwrap();
    symlink(&host, &release).unwrap();
    assert!(built_module(&target).is_err());
    fs::remove_dir_all(root).unwrap();
}
