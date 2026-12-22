//! Submitted code runs only here: no home, environment, credentials or
//! writable source, and a network only for Cargo's own download step.
use crate::manifest::PORTABLE_TARGET;
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SECONDS: &str = "900";
const REPORTED: u64 = 8 * 1024;

#[derive(PartialEq)]
pub(super) enum Network {
    Allowed,
    Denied,
}

pub(super) struct Sandbox<'a> {
    toolchain: PathBuf,
    source: &'a Path,
    cargo_home: &'a Path,
    log: PathBuf,
}

impl<'a> Sandbox<'a> {
    /// Use the toolchain this repository pins. Its real binaries never read
    /// the source's own toolchain file, as rustup's would.
    pub fn new(source: &'a Path, cargo_home: &'a Path, log: PathBuf) -> Result<Self> {
        // Cargo hashes the build machine's own target into the module.
        ensure!(
            cfg!(all(target_os = "linux", target_arch = "x86_64")),
            "build on x86-64 Linux, whose digest is pinned"
        );
        let output = Command::new("rustc").args(["--print", "sysroot"]).output().context("cannot run rustc")?;
        ensure!(output.status.success(), "cannot find the pinned toolchain");
        let toolchain = PathBuf::from(String::from_utf8(output.stdout)?.trim());
        ensure!(
            toolchain.join("lib/rustlib").join(PORTABLE_TARGET).is_dir(),
            "run rustup target add {PORTABLE_TARGET} in this repository first"
        );
        Ok(Self { toolchain, source, cargo_home, log })
    }

    pub fn cargo(&self, network: Network, target: &Path, args: &[&str]) -> Result<()> {
        println!("cargo {} in the sandbox", args[0]);
        // Never the reviewer's terminal: build code could read what is typed
        // there or print a false result.
        let log = File::create(&self.log)?;
        let status = self
            .command(network, target)
            .arg("/toolchain/bin/cargo")
            .args(args)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .status()
            .context("cannot start the build sandbox")?;
        ensure!(status.success(), "cargo {} failed, ending with\n{}", args[0], self.last_output()?);
        Ok(())
    }

    /// Untrusted text, with every line marked and control characters escaped.
    fn last_output(&self) -> Result<String> {
        let mut log = File::open(&self.log)?;
        let start = log.metadata()?.len().saturating_sub(REPORTED);
        log.seek(SeekFrom::Start(start))?;
        let mut tail = Vec::new();
        log.take(REPORTED).read_to_end(&mut tail)?;
        let lines =
            String::from_utf8_lossy(&tail).lines().map(|l| format!("  | {}", l.escape_debug())).collect::<Vec<_>>();
        Ok(lines.join("\n"))
    }

    fn command(&self, network: Network, target: &Path) -> Command {
        // Only the download step may change what later builds read.
        let (cargo_home, shared) = match network {
            Network::Allowed => ("--bind", true),
            Network::Denied => ("--ro-bind", false),
        };
        let mut command = Command::new("/usr/bin/timeout");
        command.args(["--kill-after=5", SECONDS, "/usr/bin/bwrap", "--unshare-all", "--die-with-parent"]);
        command.args(["--new-session", "--clearenv", "--cap-drop", "ALL", "--ro-bind", "/usr", "/usr"]);
        for name in ["bin", "lib", "lib64"] {
            command.args(["--symlink", &format!("usr/{name}"), &format!("/{name}")]);
        }
        command.args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"]);
        // Debian's `cc`, which links build scripts, is a link through here.
        command.args(["--ro-bind-try", "/etc/alternatives", "/etc/alternatives"]);
        command.arg("--ro-bind").args([self.toolchain.as_path(), Path::new("/toolchain")]);
        command.arg("--ro-bind").args([self.source, Path::new("/src")]);
        command.arg(cargo_home).args([self.cargo_home, Path::new("/cargo")]);
        command.arg("--bind").args([target, Path::new("/target")]);
        if shared {
            command.args(["--share-net", "--ro-bind", "/etc/resolv.conf", "/etc/resolv.conf"]);
            command.args(["--ro-bind", "/etc/ssl/certs", "/etc/ssl/certs"]);
        }
        for (name, value) in [
            ("PATH", "/toolchain/bin:/usr/bin"),
            ("HOME", "/tmp"),
            ("CARGO_HOME", "/cargo"),
            ("CARGO_TARGET_DIR", "/target"),
        ] {
            command.args(["--setenv", name, value]);
        }
        command.args(["--chdir", "/src", "--"]);
        command
    }
}
