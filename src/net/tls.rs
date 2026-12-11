//! TLS opcional para el emparejador y el relay.
//!
//! - Servidor: `MUD_TLS_CERT` y `MUD_TLS_KEY` (PEM) activan TLS.
//! - Cliente/túneles: `MUD_TLS=1` activa TLS; `MUD_TLS_CA` añade una CA
//!   propia (autofirmada) y `MUD_TLS_SERVER_NAME` fuerza el nombre SNI.

use std::fs::File;
use std::io::{self, BufReader};
use std::sync::Arc;

use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, RootCertStore, ServerConfig};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_rustls::{TlsAcceptor, TlsConnector};

pub trait AsyncStream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> AsyncStream for T {}
pub type Stream = Box<dyn AsyncStream>;

/// ¿Hay que cifrar como cliente o túnel?
pub fn enabled() -> bool {
    std::env::var("MUD_TLS")
        .map(|value| matches!(value.trim(), "1" | "true" | "si" | "sí"))
        .unwrap_or(false)
}

/// Acceptor TLS si el servidor tiene certificado y clave.
pub fn server_acceptor() -> io::Result<Option<TlsAcceptor>> {
    let (Ok(cert), Ok(key)) = (std::env::var("MUD_TLS_CERT"), std::env::var("MUD_TLS_KEY")) else {
        return Ok(None);
    };
    if cert.trim().is_empty() || key.trim().is_empty() {
        return Ok(None);
    }
    let certs = read_certs(&cert)?;
    let key = read_key(&key)?;
    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(io::Error::other)?;
    Ok(Some(TlsAcceptor::from(Arc::new(config))))
}

/// Conecta a `addr`, con TLS si `MUD_TLS=1`.
pub async fn connect(addr: &str) -> io::Result<Stream> {
    let stream = TcpStream::connect(addr).await?;
    stream.set_nodelay(true)?;
    if !enabled() {
        return Ok(Box::new(stream));
    }
    let connector = TlsConnector::from(client_config()?);
    let name = server_name(addr)?;
    let tls = connector
        .connect(name, stream)
        .await
        .map_err(io::Error::other)?;
    Ok(Box::new(tls))
}

fn client_config() -> io::Result<Arc<ClientConfig>> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    if let Ok(path) = std::env::var("MUD_TLS_CA") {
        if !path.trim().is_empty() {
            for cert in read_certs(&path)? {
                roots.add(cert).map_err(io::Error::other)?;
            }
        }
    }
    let config = ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

fn server_name(addr: &str) -> io::Result<ServerName<'static>> {
    if let Ok(name) = std::env::var("MUD_TLS_SERVER_NAME") {
        if !name.trim().is_empty() {
            return ServerName::try_from(name).map_err(io::Error::other);
        }
    }
    let host = host_of(addr);
    ServerName::try_from(host.to_string())
        .map_err(|_| io::Error::other(format!("nombre TLS inválido para {addr}")))
}

fn host_of(addr: &str) -> &str {
    if let Some(rest) = addr.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(addr);
    }
    addr.rsplit_once(':').map(|(host, _)| host).unwrap_or(addr)
}

fn read_certs(path: &str) -> io::Result<Vec<CertificateDer<'static>>> {
    let mut reader = BufReader::new(File::open(path)?);
    rustls_pemfile::certs(&mut reader)
        .collect::<Result<Vec<_>, _>>()
        .map_err(io::Error::other)
}

fn read_key(path: &str) -> io::Result<rustls::pki_types::PrivateKeyDer<'static>> {
    let mut reader = BufReader::new(File::open(path)?);
    rustls_pemfile::private_key(&mut reader)
        .map_err(io::Error::other)?
        .ok_or_else(|| io::Error::other(format!("{path} no contiene una clave privada")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extrae_el_host_de_una_direccion() {
        assert_eq!(host_of("example.com:24000"), "example.com");
        assert_eq!(host_of("[::1]:24000"), "::1");
        assert_eq!(host_of("127.0.0.1:24000"), "127.0.0.1");
    }
}
