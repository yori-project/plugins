//! Screening only. Developer ID and notarisation are verified by the app on macOS.
use anyhow::{Context, Result, ensure};
const MH_MAGIC_64: u32 = 0xfeedfacf;
const CPU_TYPE_ARM64: u32 = 0x0100000c;
const MH_EXECUTE: u32 = 2;
const LC_MAIN: u32 = 0x80000028;
const LC_CODE_SIGNATURE: u32 = 0x1d;
pub fn validate(bytes: &[u8]) -> Result<()> {
    ensure!(
        word(bytes, 0)? == MH_MAGIC_64 && word(bytes, 4)? == CPU_TYPE_ARM64 && word(bytes, 12)? == MH_EXECUTE,
        "expected thin arm64 Mach-O executable"
    );
    let end = 32 + word(bytes, 20)? as usize;
    let mut commands = bytes.get(32..end).context("truncated load commands")?;
    let mut signed = false;
    let mut main = false;
    for _ in 0..word(bytes, 16)? {
        let size = word(commands, 4)? as usize;
        ensure!(size >= 8 && size.is_multiple_of(8) && size <= commands.len(), "invalid command size");
        match word(commands, 0)? {
            LC_MAIN => main = size == 24,
            LC_CODE_SIGNATURE => signed = signature(&commands[..size], bytes.len())?,
            _ => {}
        }
        commands = &commands[size..];
    }
    ensure!(commands.is_empty() && signed && main, "missing entry point or code signature");
    Ok(())
}
fn signature(cmd: &[u8], len: usize) -> Result<bool> {
    let start = word(cmd, 8)? as usize;
    let size = word(cmd, 12)? as usize;
    Ok(size > 0 && start + size <= len)
}
fn word(bytes: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(bytes.get(at..at + 4).context("truncated header")?.try_into()?))
}
#[test]
fn rejects_plain_text_and_truncated_binaries() {
    assert!(validate(b"#!/bin/sh").is_err());
    assert!(validate(&MH_MAGIC_64.to_le_bytes()).is_err());
}
