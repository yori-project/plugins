//! All request URLs originate here. Never follow a URL from release JSON.
use anyhow::{Result, ensure};
use std::time::Duration;
use ureq::tls::{Certificate, RootCerts, TlsConfig};

pub trait Source {
    fn target(&self) -> &str;
    fn fetch(&self, repo: &str, tag: &str, asset: Option<&str>, limit: usize) -> Result<Vec<u8>>;
}
pub struct Github;
pub const TARGET: &str = "aarch64-apple-darwin";
impl Source for Github {
    fn target(&self) -> &str {
        TARGET
    }
    fn fetch(&self, repo: &str, tag: &str, asset: Option<&str>, limit: usize) -> Result<Vec<u8>> {
        let path = repo.strip_prefix("https://github.com/").unwrap();
        let url = match asset {
            None => format!("https://api.github.com/repos/{path}/releases/tags/{tag}"),
            Some(name) => format!("{repo}/releases/download/{tag}/{name}"),
        };
        let agent = https();
        let get = |url: &str| agent.get(url).header("User-Agent", "Yori-registry").call();
        let mut response = get(&url)?;
        if asset.is_some() && matches!(response.status().as_u16(), 302 | 307) {
            let location =
                response.headers().get("location").ok_or_else(|| anyhow::anyhow!("missing CDN"))?.to_str()?;
            ensure!(location.starts_with("https://release-assets.githubusercontent.com/"), "unexpected CDN");
            response = get(location)?;
        }
        ensure!(response.status() == 200, "release unavailable");
        Ok(response.body_mut().with_config().limit(limit as u64).read_to_vec()?)
    }
}
fn https() -> ureq::Agent {
    let roots = rustls_native_certs::load_native_certs();
    let certificates = roots.certs.iter().map(|der| Certificate::from_der(der).to_owned());
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::from(certificates))
        .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .proxy(None)
        .https_only(true)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .max_response_header_size(32768)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into()
}
