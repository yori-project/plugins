//! Build a small dependency-free plugin in the real sandbox. Needs
//! Bubblewrap and the pinned toolchain's wasm32-wasip1 library.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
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
    assert!(fs::write("/cargo/config.toml", "").is_err());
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
