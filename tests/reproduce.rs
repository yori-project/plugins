//! Build a small dependency-free plugin in the real sandbox. Needs
//! Bubblewrap and the pinned toolchain's wasm32-wasip1 library.
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const HOST_SECRET: &str = "/etc/passwd";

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

struct Plugin(PathBuf);
impl Plugin {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("reproduce-{name}-{}", std::process::id()));
        fs::create_dir_all(dir.join("source/src")).unwrap();
        let plugin = Self(dir);
        git(&plugin.source(), &["init", "--quiet", "--object-format=sha1"]);
        plugin.write("Cargo.toml", "[package]\nname='planner'\nversion='1.2.3'\nedition='2024'\n");
        plugin.write("Cargo.lock", "version = 4\n\n[[package]]\nname = \"planner\"\nversion = \"1.2.3\"\n");
        plugin.write("src/main.rs", "fn main() { println!(\"{}\", env!(\"CARGO_PKG_VERSION\")); }\n");
        plugin
    }
    fn source(&self) -> PathBuf {
        self.0.join("source")
    }
    fn write(&self, path: &str, text: &str) {
        let path = self.source().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn build(&self, out: &str) -> (bool, String) {
        git(&self.source(), &["add", "."]);
        git(&self.source(), &["commit", "-qm", "Test revision"]);
        let commit = git(&self.source(), &["rev-parse", "HEAD"]);
        let output = Command::new(env!("CARGO_BIN_EXE_registry"))
            .env("SAMPLE_SECRET", "private")
            .args(["build", self.source().to_str().unwrap(), &commit, self.0.join(out).to_str().unwrap()])
            .output()
            .unwrap();
        assert!(!self.0.join(format!("{out}.pending")).exists(), "workspace left behind");
        let text = [output.stdout, output.stderr].concat();
        (output.status.success(), String::from_utf8(text).unwrap())
    }
}
impl Drop for Plugin {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
#[ignore = "run just builder-check on x86-64 Linux with Bubblewrap and wasm32-wasip1"]
fn a_build_script_sees_no_host_and_the_module_reproduces() {
    let plugin = Plugin::new("sealed");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let listening = listener.local_addr().unwrap();
    plugin.write(
        "build.rs",
        &format!(
            r#"use std::{{fs, net::TcpStream, path::Path}};
fn main() {{
    assert!(!Path::new("{HOST_SECRET}").exists());
    assert!(!Path::new("/home").exists());
    assert!(std::env::var_os("SAMPLE_SECRET").is_none());
    assert!(fs::write("/src/src/main.rs", "").is_err());
    assert!(TcpStream::connect("{listening}").is_err());
    assert!(fs::read_dir("/sys/class/net").is_err());
    let input = fs::read_link("/proc/self/fd/0").unwrap();
    assert!(input.ends_with("null"), "{{input:?}}");
    println!("sample says it reproduces its pinned module");
}}
"#
        ),
    );
    assert!(Path::new(HOST_SECRET).exists());
    let (built, log) = plugin.build("out");
    assert!(built, "{log}");
    assert!(!log.contains("sample says"), "{log}");
    assert!(fs::read(plugin.0.join("out/panel-v4.wasm")).unwrap().starts_with(b"\0asm\x01\0\0\0"));
}

#[test]
#[ignore = "run just builder-check on x86-64 Linux with Bubblewrap and wasm32-wasip1"]
fn a_module_that_varies_between_builds_is_refused() {
    let plugin = Plugin::new("varies");
    plugin.write(
        "build.rs",
        r#"fn main() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    println!("cargo::rustc-env=BUILT={}", now.as_nanos());
}
"#,
    );
    plugin.write("src/main.rs", "fn main() { println!(\"{}\", env!(\"BUILT\")); }\n");
    let (built, log) = plugin.build("out");
    assert!(!built && log.contains("two builds of the same source differ"), "{log}");
    assert!(!plugin.0.join("out").exists());
}

#[test]
#[ignore = "run just builder-check on x86-64 Linux with Bubblewrap and wasm32-wasip1"]
fn source_that_steers_cargo_or_links_elsewhere_is_refused_before_it_runs() {
    let plugin = Plugin::new("steered");
    plugin.write(".cargo/config.toml", "[build]\nrustc-wrapper = '/src/wrapper'\n");
    let (built, log) = plugin.build("out");
    assert!(!built && log.contains("would change how Cargo builds"), "{log}");
    fs::remove_dir_all(plugin.source().join(".cargo")).unwrap();
    std::os::unix::fs::symlink(HOST_SECRET, plugin.source().join("release-notes")).unwrap();
    let (built, log) = plugin.build("out");
    assert!(!built && log.contains("is a link"), "{log}");
}

/// The signing side of one release, with keys that exist only in this file.
struct Desk<'a>(&'a Plugin);
impl Desk<'_> {
    fn run(&self, args: &[&str], seed: &[u8]) -> (bool, Vec<u8>, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_registry"))
            .current_dir(&self.0.0)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(seed).unwrap();
        let output = child.wait_with_output().unwrap();
        (output.status.success(), output.stdout, String::from_utf8_lossy(&output.stderr).into_owned())
    }

    fn sign(&self, name: &str, source: &str, digest: &str) -> String {
        let payload = json!({
            "api":4,"id":"planner","name":"Planner","repository":"https://github.com/example/planner",
            "version":"v1.2.3","target":"wasm32-wasip1","asset":"panel-v4.wasm","scopes":[],
            "source":source,"digest":digest
        })
        .to_string();
        let key = Ed25519KeyPair::from_seed_unchecked(&[1; 32]).unwrap();
        let signature = key.sign(format!("yori-panel-release-v1\n{payload}").as_bytes());
        let envelope = json!({"key":key.public_key().as_ref(),"payload":payload,"signature":signature.as_ref()});
        fs::write(self.0.0.join(name), envelope.to_string()).unwrap();
        hash(&[key.public_key().as_ref(), payload.as_bytes()].concat())
    }
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
fn public(seed: u8) -> String {
    let key = Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap();
    key.public_key().as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
#[ignore = "run just builder-check on x86-64 Linux with Bubblewrap and wasm32-wasip1"]
fn only_a_matching_build_leaves_output_and_only_its_record_allows_approval() {
    let plugin = Plugin::new("evidence");
    let desk = Desk(&plugin);
    assert!(plugin.build("author").0);
    let source = git(&plugin.source(), &["rev-parse", "HEAD"]);
    let module = fs::read(plugin.0.join("author/panel-v4.wasm")).unwrap();

    desk.sign("claimed.json", &source, &hash(b"another module"));
    let reproduce = |release| desk.run(&["reproduce-release", release, "source", "review"], b"");
    let (passed, _, why) = reproduce("claimed.json");
    assert!(!passed && why.contains("but the reference pins"), "{why}");
    assert!(!plugin.0.join("review").exists() && !plugin.0.join("review.pending").exists());

    let pin = desk.sign("release.json", &source, &hash(&module));
    let (passed, said, why) = reproduce("release.json");
    assert!(passed, "{why}");
    let said = String::from_utf8(said).unwrap();
    let record = said.lines().last().unwrap().strip_prefix("record ").unwrap();
    let (reviewer, authority) = (public(2), public(3));
    let attest = |record: &str| desk.run(&["attest", "release.json", "review", record, &reviewer], &[2; 32]);
    assert!(attest(&hash(b"a record from elsewhere")).2.contains("not the record your build printed"));
    let (passed, attestation, why) = attest(record);
    assert!(passed, "{why}");
    fs::write(plugin.0.join("attestation.json"), attestation).unwrap();

    fs::write(plugin.0.join("catalog.json"), "[]").unwrap();
    assert!(desk.run(&["stage", "init", "catalog.json", "first", &authority], &[3; 32]).0);
    let approve = |evidence: &[&str]| {
        let stage = ["stage", "first", "reuse", "second", &authority, "approve", "release.json", &pin];
        desk.run(&[&stage, evidence].concat(), &[3; 32])
    };
    assert!(approve(&[]).2.contains("needs its reviewer's reproduction attestation"));
    assert!(approve(&["attestation.json", ""]).2.contains("no reviewer key"));
    assert!(approve(&["review/reproduction.json", &reviewer]).2.contains("Error"));
    assert!(approve(&["attestation.json", &reviewer]).0);
    assert!(desk.run(&["stage", "second", "reuse", "third", &authority, "block", "release.json", &pin], &[3; 32]).0);
}
