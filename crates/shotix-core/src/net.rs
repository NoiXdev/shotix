//! Shared networking setup.

pub(crate) fn install_crypto_provider() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // Deprecated only for lacking post-quantum key exchange, which a plain
        // download from a Google storage bucket does not need.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        // Err means another provider is already installed, which is fine.
        let _ = provider.install_default();
    });
}
