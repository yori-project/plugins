use crate::manifest::Manifest;
use anyhow::{Result, ensure};
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const RELEASE: &str = "yori-panel-release-v1\n";
pub const POLICY: &str = "yori-panel-approvals-v1\n";
pub const LIMIT: usize = 256 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub key: [u8; 32],
    pub payload: String,
    pub signature: Vec<u8>,
}

pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
pub fn pin(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
impl Envelope {
    pub fn sign(key: &Ed25519KeyPair, payload: String) -> Result<Vec<u8>> {
        Self::sign_domain(key, payload, POLICY)
    }
    pub fn sign_sample(key: &Ed25519KeyPair, payload: String) -> Result<Self> {
        let bytes = Self::sign_domain(key, payload, RELEASE)?;
        Ok(serde_json::from_slice(&bytes)?)
    }
    fn sign_domain(key: &Ed25519KeyPair, payload: String, domain: &str) -> Result<Vec<u8>> {
        let signature = key.sign(format!("{domain}{payload}").as_bytes()).as_ref().to_vec();
        let bytes = serde_json::to_vec(&Self { key: key.public_key().as_ref().try_into()?, payload, signature })?;
        Self::verify(&bytes, domain)?;
        Ok(bytes)
    }
    pub fn verify(bytes: &[u8], domain: &str) -> Result<Self> {
        ensure!(bytes.starts_with(b"{") && bytes.len() <= LIMIT, "bad envelope");
        let signed: Self = serde_json::from_slice(bytes)?;
        ensure!(signed.payload.starts_with('{'), "expected object");
        let message = format!("{domain}{}", signed.payload);
        UnparsedPublicKey::new(&ED25519, signed.key)
            .verify(message.as_bytes(), &signed.signature)
            .map_err(|_| anyhow::anyhow!("bad signature"))?;
        Ok(signed)
    }
    /// A signed portable release, or a native one for `native`.
    pub fn release(bytes: &[u8], native: &str) -> Result<(Self, Manifest)> {
        let signed = Self::verify(bytes, RELEASE)?;
        let m: Manifest = serde_json::from_str(&signed.payload)?;
        ensure!(m.portable() || m.target == native, "incompatible release");
        ensure!(m.valid(&m.repository) && pin(&m.digest), "invalid release");
        Ok((signed, m))
    }
    pub fn fingerprint(&self) -> String {
        hash(&[self.key.as_slice(), self.payload.as_bytes()].concat())
    }
}
