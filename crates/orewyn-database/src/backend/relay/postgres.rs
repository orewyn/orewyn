use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, ready};
use std::time::Duration;

use sqlx::ConnectOptions as _;
use sqlx::postgres::{PgConnectOptions, PgSslMode};
use sqlx_core::net::tls::{CertificateInput, TlsConfig, TlsConnector, connector, handshake};
use sqlx_core::net::{Socket, SocketIntoBox};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, ReadBuf};
use tokio::sync::OnceCell;

use orewyn_model::clock::Clock;

use super::connect::{Address, Server, Stream};
use super::{Relay, io_error};
use crate::error::Error;

/// The message `SSLRequest`: its length and its code.
const SSL_REQUEST: [u8; 8] = [0, 0, 0, 8, 0x04, 0xd2, 0x16, 0x2f];

/// The options that lead through a relay to the server of `options`.
pub(in super::super) fn postgres(
    options: PgConnectOptions,
    timeout: Duration,
    clock: &Arc<dyn Clock>,
) -> Result<(PgConnectOptions, Option<Relay>), Error> {
    // The driver looks for this name in the directory that it is given.
    let file = format!(".s.PGSQL.{}", options.get_port());
    let server = server(&options, &file);
    let relay = Relay::open(server, &file, timeout, Arc::clone(clock))?;
    let options = options
        .socket(relay.directory())
        .ssl_mode(PgSslMode::Disable);
    Ok((options, Some(relay)))
}

/// Where the driver would connect to, and how.
fn server(options: &PgConnectOptions, file: &str) -> Server {
    // The address and the certificates have no getter, but the options write
    // them into a URL. A plain host and user keep that URL valid.
    let url = options.clone().host("localhost").username("orewyn");
    let url = url.to_url_lossy();
    let written = |name: &str| {
        let mut pairs = url.query_pairs();
        pairs.find_map(|(key, value)| (key == name).then_some(value))
    };
    let host = options.get_host();
    let tls = Tls {
        mode: options.get_ssl_mode(),
        host: host.trim_matches(['[', ']']).to_owned(),
        root: written("sslrootcert").as_deref().map(certificate),
        certificate: written("sslcert").as_deref().map(certificate),
        key: written("sslkey").as_deref().map(certificate),
        connector: OnceCell::new(),
    };
    let directory = options.get_socket().cloned();
    let directory = directory.or_else(|| host.starts_with('/').then(|| host.into()));
    let address = match (directory, written("hostaddr")) {
        (Some(directory), _) => Address::Unix(directory.join(file)),
        (None, Some(address)) => Address::tcp(&address, options.get_port()),
        (None, None) => Address::tcp(host, options.get_port()),
    };
    Server::Postgres(address, tls)
}

/// The driver writes the path of a file after `file: `, and a certificate that
/// is in the options as it is.
fn certificate(written: &str) -> CertificateInput {
    let input = written.strip_prefix("file: ").unwrap_or(written);
    CertificateInput::from(input.to_owned())
}

/// The TLS of one database, as the driver does it: `prefer` goes on without
/// it when the server has none, and only the `verify` modes check the server.
pub(super) struct Tls {
    mode: PgSslMode,
    host: String,
    root: Option<CertificateInput>,
    certificate: Option<CertificateInput>,
    key: Option<CertificateInput>,
    connector: OnceCell<TlsConnector>,
}

impl Tls {
    pub(super) async fn upgrade<S>(&self, mut stream: S) -> Result<Box<dyn Stream>, Error>
    where
        S: Socket + Stream,
    {
        if matches!(self.mode, PgSslMode::Disable | PgSslMode::Allow) {
            return Ok(Box::new(stream));
        }
        stream.write_all(&SSL_REQUEST).await.map_err(io_error)?;
        // One byte, so that nothing sent before the handshake is taken for
        // something that came through it.
        match stream.read_u8().await.map_err(io_error)? {
            b'S' => {}
            b'N' if matches!(self.mode, PgSslMode::Prefer) => return Ok(Box::new(stream)),
            b'N' => {
                let why = "server does not support TLS";
                return Err(Error::Sql(sqlx::Error::Tls(why.into())));
            }
            _ => {
                let why = "unexpected response from SSLRequest";
                return Err(Error::Sql(sqlx::Error::Protocol(why.to_owned())));
            }
        }
        let connector = self.connector.get_or_try_init(|| self.connector()).await?;
        let socket = handshake(stream, &self.host, connector, SocketIntoBox).await?;
        Ok(Box::new(Secure(socket)))
    }

    async fn connector(&self) -> Result<TlsConnector, sqlx::Error> {
        let verified = matches!(self.mode, PgSslMode::VerifyCa | PgSslMode::VerifyFull);
        connector(TlsConfig {
            accept_invalid_certs: !verified,
            accept_invalid_hostnames: !matches!(self.mode, PgSslMode::VerifyFull),
            root_cert_path: self.root.as_ref(),
            client_cert_path: self.certificate.as_ref(),
            client_key_path: self.key.as_ref(),
        })
        .await
    }
}

/// A TLS connection of the driver's library, as tokio reads and writes one.
struct Secure(Box<dyn Socket>);

impl AsyncRead for Secure {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        loop {
            match self.0.try_read(&mut buf.initialize_unfilled()) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    ready!(self.0.poll_read_ready(cx))?;
                }
                Ok(n) => {
                    buf.advance(n);
                    return Poll::Ready(Ok(()));
                }
                Err(e) => return Poll::Ready(Err(e)),
            }
        }
    }
}

impl AsyncWrite for Secure {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        loop {
            match self.0.try_write(buf) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    ready!(self.0.poll_write_ready(cx))?;
                }
                done => return Poll::Ready(done),
            }
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.0.poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.0.poll_shutdown(cx)
    }
}
