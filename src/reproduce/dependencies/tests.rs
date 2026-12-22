use super::*;

fn lock(source: &str) -> String {
    format!("version = 4\n[[package]]\nname = \"dep\"\nversion = \"1.0.0\"\n{source}")
}

#[test]
fn only_checksummed_crates_io_or_local_dependencies() {
    let checksum = format!("checksum = \"{}\"\n", "a".repeat(64));
    let crates_io = format!("source = \"{CRATES_IO}\"\n");
    for allowed in [String::new(), format!("{crates_io}{checksum}")] {
        locked(lock(&allowed).as_bytes()).unwrap();
    }
    for refused in [
        crates_io,
        format!("source = \"git+https://github.com/example/dep#{}\"\n", "b".repeat(40)),
        format!("source = \"registry+https://example.invalid/index\"\n{checksum}"),
    ] {
        assert!(locked(lock(&refused).as_bytes()).is_err(), "{refused}");
    }
    let unused = "[[patch.unused]]\nname = \"other\"\nversion = \"1.0.0\"\nsource = \"git+http://127.0.0.1/other\"\n";
    assert!(locked(format!("{}{unused}", lock("")).as_bytes()).is_err());
}

#[test]
fn a_manifest_names_no_other_place() {
    let package = "[package]\nname = \"tool\"\nversion = \"1.0.0\"\n";
    for allowed in [
        "[dependencies]\ngit = \"1\"\nregistry = { version = \"1\" }\nlocal = { path = \"local\" }",
        "[patch.crates-io]\ndep = { path = \"dep\" }",
    ] {
        declared(format!("{package}{allowed}").as_bytes()).unwrap();
    }
    for refused in [
        "[dependencies]\ndep = { git = \"http://127.0.0.1/dep\" }",
        "[dev-dependencies.dep]\nversion = \"1\"\nregistry-index = \"http://127.0.0.1/index\"",
        "[target.'cfg(unix)'.build-dependencies]\ndep = { version = \"1\", registry = \"other\" }",
        "[workspace.dependencies]\ndep = { git = \"http://127.0.0.1/dep\" }",
        "[patch.crates-io]\ndep = { git = \"http://127.0.0.1/dep\" }",
        "[patch.\"http://127.0.0.1/index\"]\ndep = { path = \"dep\" }",
        "[replace]\n\"dep:1.0.0\" = { git = \"http://127.0.0.1/dep\" }",
    ] {
        assert!(declared(format!("{package}{refused}").as_bytes()).is_err(), "{refused}");
    }
}
