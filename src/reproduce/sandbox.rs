//! Submitted code runs only here: no home, environment or credentials, a
//! network only for Cargo's own download step, and nothing it writes ever
//! reaches the host's disk. The host reads two bounded pipes.
use crate::manifest::PORTABLE_TARGET;
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::VecDeque,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::Mutex,
};

const MIB: u64 = 1024 * 1024;
/// How much of a failed step's log a reviewer is shown.
const SHOWN: usize = 8 * 1024;

pub(super) struct Limits {
    pub seconds: u64,
    /// All of a step's memory, including every file it writes.
    pub memory: u64,
    /// Processes and threads together.
    pub tasks: u64,
    pub target: u64,
    pub cargo: u64,
    pub log: u64,
}

impl Limits {
    pub const BUILD: Self =
        Self { seconds: 900, memory: 4096 * MIB, tasks: 1024, target: 2048 * MIB, cargo: 1024 * MIB, log: 4 * MIB };
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Network {
    Allowed,
    Denied,
}

pub(super) struct Sandbox<'a> {
    toolchain: PathBuf,
    source: &'a Path,
    limits: Limits,
}

/// Runs what follows its first two arguments, once its own control group
/// proves to hold them as limits. Asking systemd for one is not enough: it
/// ignores a controller this user may not use.
const BOUNDED: &str = r#"group="/sys/fs/cgroup$(sed -n 's/^0:://p' /proc/self/cgroup)"
[ "$(cat "$group/memory.swap.max")" = 0 ] && [ "$(cat "$group/memory.max")" = "$1" ] && [ "$(cat "$group/pids.max")" = "$2" ] || exit 97
shift 2
exec "$@""#;
const UNBOUNDED: i32 = 97;
const TIMED_OUT: i32 = 124;

impl<'a> Sandbox<'a> {
    /// Use the toolchain this repository pins. Its real binaries never read
    /// the source's own toolchain file, as rustup's would.
    pub fn new(source: &'a Path, limits: Limits) -> Result<Self> {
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
        Ok(Self { toolchain, source, limits })
    }

    /// Run a shell script, feed it `input` and pass on at most `most` bytes
    /// of what it prints. More than that, or too long a log, stops it.
    pub fn run(
        &self,
        network: Network,
        script: &str,
        input: Stdio,
        (output, most): (&mut dyn Write, u64),
    ) -> Result<()> {
        let mut child = self
            .command(network)
            .args(["/usr/bin/sh", "-euc", script])
            .stdin(input)
            // Never the reviewer's terminal: build code could read what is
            // typed there or print a false result.
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("cannot start the build sandbox")?;
        let (result, log) = (child.stdout.take().context("no output")?, child.stderr.take().context("no log")?);
        let running = Running(Mutex::new(child));
        let (copied, log) = std::thread::scope(|threads| {
            let log = threads.spawn(|| running.unless_stopped(Log::read(log, self.limits.log)));
            let copied = running.unless_stopped(copy(result, output, most));
            (copied, log.join().expect("log reader"))
        });
        let status = running.wait()?;
        copied.context("the build printed too large a result")?;
        let log = log.context("the build log is too long")?;
        self.explain(status, &log)
    }

    fn explain(&self, status: ExitStatus, log: &Log) -> Result<()> {
        match status.code() {
            Some(0) => Ok(()),
            Some(UNBOUNDED) => bail!("this machine cannot limit a build's memory and processes, so it was not run"),
            Some(TIMED_OUT) => bail!("the build took longer than {} seconds", self.limits.seconds),
            _ => bail!("the build failed or passed a limit, ending with\n{log}"),
        }
    }

    fn command(&self, network: Network) -> Command {
        let Limits { seconds, memory, tasks, target, cargo, .. } = &self.limits;
        let mut command = Command::new("/usr/bin/systemd-run");
        command.args(["--user", "--scope", "--quiet", "--collect", "-p", "MemorySwapMax=0"]);
        command.args(["-p", &format!("MemoryMax={memory}"), "-p", &format!("TasksMax={tasks}"), "--"]);
        command.args(["/usr/bin/sh", "-c", BOUNDED, "sh", &memory.to_string(), &tasks.to_string()]);
        // In the terminal's own group, or an interrupt would leave the build running.
        command.args(["/usr/bin/timeout", "--foreground", "--kill-after=5", &seconds.to_string()]);
        command.args(["/usr/bin/bwrap", "--unshare-all", "--die-with-parent", "--new-session"]);
        command.args(["--clearenv", "--cap-drop", "ALL", "--ro-bind", "/usr", "/usr"]);
        for name in ["bin", "lib", "lib64"] {
            command.args(["--symlink", &format!("usr/{name}"), &format!("/{name}")]);
        }
        command.args(["--proc", "/proc", "--dev", "/dev"]);
        // Debian's `cc`, which links build scripts, is a link through here.
        command.args(["--ro-bind-try", "/etc/alternatives", "/etc/alternatives"]);
        command.arg("--ro-bind").args([self.toolchain.as_path(), Path::new("/toolchain")]);
        command.arg("--ro-bind").args([self.source, Path::new("/src")]);
        for (path, size) in [("/tmp", target), ("/target", target), ("/cargo", cargo)] {
            command.args(["--size", &size.to_string(), "--tmpfs", path]);
        }
        if network == Network::Allowed {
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

/// A started sandbox. Killing its first process ends everything inside.
struct Running(Mutex<Child>);

impl Running {
    /// Stop the sandbox when reading from it was refused.
    fn unless_stopped<T>(&self, read: Result<T>) -> Result<T> {
        if read.is_err() {
            self.0.lock().expect("sandbox").kill()?;
        }
        read
    }

    fn wait(self) -> Result<ExitStatus> {
        Ok(self.0.into_inner().expect("sandbox").wait()?)
    }
}

fn copy(from: impl Read, to: &mut dyn Write, most: u64) -> Result<()> {
    let copied = std::io::copy(&mut from.take(most + 1), to)?;
    ensure!(copied <= most, "more than {most} bytes");
    Ok(())
}

/// The end of a build's log. The rest is counted and dropped.
struct Log(VecDeque<u8>);

impl Log {
    fn read(mut from: impl Read, most: u64) -> Result<Self> {
        let mut end = VecDeque::new();
        let mut total = 0;
        let mut chunk = [0; 4096];
        loop {
            let read = from.read(&mut chunk)?;
            if read == 0 {
                return Ok(Self(end));
            }
            total += read as u64;
            ensure!(total <= most, "more than {most} bytes");
            end.extend(&chunk[..read]);
            end.drain(..end.len().saturating_sub(SHOWN));
        }
    }
}

/// Untrusted text, with every line marked and control characters escaped.
impl std::fmt::Display for Log {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let bytes: Vec<u8> = self.0.iter().copied().collect();
        for line in String::from_utf8_lossy(&bytes).lines() {
            writeln!(f, "  | {}", line.escape_debug())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
