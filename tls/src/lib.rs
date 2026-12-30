//! HTTPS for the plugin, all of it in Rust: the game's own TLS trusts what the console's firmware does, and needs the console's own certificates.
use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::{
    io::{Read, Write},
    sync::Arc,
};

/// A connection that has checked who is at the other end. The error says what was wrong in words for the status file.
pub fn secure<S: Read + Write>(host: &str, socket: S) -> Result<StreamOwned<ClientConnection, S>, String> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = ClientConfig::builder_with_provider(Arc::new(rustls_rustcrypto::provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_string()).map_err(|e| e.to_string())?;
    let mut stream = StreamOwned::new(ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())?, socket);
    while stream.conn.is_handshaking() {
        stream.conn.complete_io(&mut stream.sock).map_err(|e| {
            let said = e.to_string();
            if said.contains("Expired") || said.contains("NotValidYet") {
                format!("the certificate's dates do not fit: is the console's date right? ({said})")
            } else {
                said
            }
        })?;
    }
    Ok(stream)
}
