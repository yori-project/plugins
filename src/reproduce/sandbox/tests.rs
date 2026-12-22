//! Hostile scripts in the real sandbox, under limits small enough to pass
//! within seconds and without straining the machine.
use super::*;
use std::time::{Duration, Instant};

const NEEDS: &str = "needs x86-64 Linux with Bubblewrap and a systemd user session";

struct Attempt {
    result: Result<()>,
    output: Vec<u8>,
}

fn limits() -> Limits {
    Limits { seconds: 20, memory: 128 * MIB, tasks: 32, target: 16 * MIB, cargo: 16 * MIB, log: 64 * 1024 }
}

/// Run `script` and check that no process of it outlives the attempt.
fn attempt(name: &str, limits: Limits, script: &str) -> Attempt {
    let mark = format!("sandbox-{name}-{}", std::process::id());
    let source = std::env::temp_dir().join(&mark);
    std::fs::create_dir(&source).unwrap();
    let mut output = Vec::new();
    let sandbox = Sandbox::new(&source, limits).expect(NEEDS);
    let result = sandbox.run(Network::Denied, script, Stdio::null(), (&mut output, 1024));
    assert_eq!(std::fs::read_dir(&source).unwrap().count(), 0, "the source changed");
    std::fs::remove_dir(&source).unwrap();
    let ended = Instant::now();
    while running(&mark) {
        assert!(ended.elapsed() < Duration::from_secs(5), "{name} left a process behind");
        std::thread::sleep(Duration::from_millis(20));
    }
    Attempt { result, output }
}

fn running(mark: &str) -> bool {
    let bytes = |entry: std::io::Result<std::fs::DirEntry>| std::fs::read(entry.ok()?.path().join("cmdline")).ok();
    let mut processes = std::fs::read_dir("/proc").unwrap().filter_map(bytes);
    processes.any(|line| line.windows(mark.len()).any(|part| part == mark.as_bytes()))
}

fn refused(attempt: Attempt) -> String {
    format!("{:#}", attempt.result.unwrap_err())
}

#[test]
#[ignore = "run just builder-check"]
fn a_small_step_passes_on_its_output_and_no_more() {
    let small = attempt("small", limits(), "echo note >&2; echo result");
    small.result.unwrap();
    assert_eq!(small.output, b"result\n");
    let large = attempt("large", limits(), "exec cat /dev/zero");
    assert!(large.output.len() <= 1025);
    assert!(refused(large).contains("too large a result"));
}

#[test]
#[ignore = "run just builder-check"]
fn an_endless_log_stops_the_build() {
    let why = refused(attempt("log", limits(), "exec cat /dev/zero >&2"));
    assert!(why.contains("log is too long"), "{why}");
}

#[test]
#[ignore = "run just builder-check"]
fn an_idle_build_is_stopped_with_what_it_started() {
    let why = refused(attempt("idle", Limits { seconds: 1, ..limits() }, "sleep 600 & sleep 600"));
    assert!(why.contains("longer than 1 seconds"), "{why}");
}

/// What a terminal does on Ctrl-C: signal the whole foreground group.
#[test]
#[ignore = "run just builder-check"]
fn an_interrupt_stops_the_build() {
    use std::os::unix::process::CommandExt;
    let mark = format!("sandbox-interrupt-{}", std::process::id());
    let source = std::env::temp_dir().join(&mark);
    std::fs::create_dir(&source).unwrap();
    // The build is never first in its group: the catalogue's own program is.
    let mut leader = Command::new("/usr/bin/sleep").arg("600").process_group(0).spawn().unwrap();
    let group = leader.id();
    let mut command = Sandbox::new(&source, limits()).expect(NEEDS).command(Network::Denied);
    command
        .args(["/usr/bin/sh", "-euc", "echo started; sleep 600"])
        .stdout(Stdio::piped())
        .process_group(group.cast_signed());
    let mut child = command.spawn().unwrap();
    child.stdout.take().unwrap().read_exact(&mut [0; 8]).unwrap();
    assert!(Command::new("/usr/bin/kill").args(["-INT", "--", &format!("-{group}")]).status().unwrap().success());
    let interrupted = Instant::now();
    leader.wait().unwrap();
    child.wait().unwrap();
    while running(&mark) && interrupted.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let left = running(&mark);
    std::fs::remove_dir(&source).unwrap();
    assert!(!left && interrupted.elapsed() < Duration::from_secs(5));
}

#[test]
#[ignore = "run just builder-check"]
fn no_writable_folder_outgrows_its_limit() {
    for folder in ["/target", "/cargo", "/tmp"] {
        let script = format!("head -c 64M /dev/zero > {folder}/large");
        let why = refused(attempt("files", limits(), &script));
        assert!(why.contains("No space left"), "{folder}: {why}");
    }
}

#[test]
#[ignore = "run just builder-check"]
fn memory_and_unlisted_writable_places_share_one_limit() {
    for script in
        ["x=$(head -c 300M /dev/zero | tr '\\0' x); echo ${#x}", "head -c 300M /dev/zero > /dev/shm/large; echo"]
    {
        let greedy = attempt("memory", limits(), script);
        assert!(greedy.output.is_empty());
        refused(greedy);
    }
}

#[test]
#[ignore = "run just builder-check"]
fn only_one_real_program_in_the_real_output_folder_is_collected() {
    let release =
        "mkdir -p /target/wasm32-wasip1/release; cd /target/wasm32-wasip1/release; echo module > planner.wasm";
    let collect = |change: &str| attempt("collect", limits(), &[release, change, super::super::COLLECT].join("\n"));
    let honest = collect("");
    honest.result.unwrap();
    assert_eq!(honest.output, b"module\n");
    for change in [
        "mv planner.wasm other; ln -s other planner.wasm",
        "cd ..; mv release other; ln -s other release",
        "echo second > second.wasm",
        "rm planner.wasm",
    ] {
        let linked = collect(change);
        assert!(linked.output.is_empty(), "{change}");
        refused(linked);
    }
}

#[test]
#[ignore = "run just builder-check"]
fn processes_are_limited() {
    let why = refused(attempt("fork", limits(), "for i in $(seq 64); do sleep 600 & done; echo"));
    assert!(why.to_lowercase().contains("fork"), "{why}");
}

#[test]
fn a_log_keeps_its_end_and_cannot_steer_a_terminal() {
    let text = format!("{}\n\u{1b}[2Jreproduced\n", "x".repeat(SHOWN));
    let log = Log::read(text.as_bytes(), 1024 * 1024).unwrap();
    assert_eq!(log.0.len(), SHOWN);
    let shown = log.to_string();
    assert!(shown.ends_with("  | \\u{1b}[2Jreproduced\n") && !shown.contains('\u{1b}'));
    assert!(Log::read(text.as_bytes(), SHOWN as u64).is_err());
}
