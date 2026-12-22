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
