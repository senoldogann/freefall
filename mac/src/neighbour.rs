//! The phone in the network at home. Whoever is in that network can announce himself as an iPhone, so both sides prove who they are:
//! this Mac with the key of the pairing, as iOS wants it, and the phone with the certificate it was given when it was paired.
//! The library asks for the first only and takes every certificate; the phone shows exactly the one of the pairing (measured
//! 2026-12-27, iOS 27.2).

use std::net::IpAddr;
use std::sync::Arc;

use idevice::lockdown::LockdownClient;
use idevice::pairing_file::PairingFile;
use idevice::{Idevice, IdeviceError};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, aws_lc_rs, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{CertificateError, ClientConfig, DigitallySignedStruct, SignatureScheme};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

const LABEL: &str = "freefall";
/// An answer of lockdown before anybody has proved anything is a few hundred bytes.
const LONGEST_ANSWER: u32 = 64 * 1024;

/// An address at which the phone may be.
pub struct Neighbour {
    address: IpAddr,
    host: String,
    system: String,
    tls: TlsConnector,
}

/// A talk with the phone, which has proved that it is the one.
pub struct Session<'a> {
    door: &'a Neighbour,
    lockdown: LockdownClient,
}

impl Neighbour {
    pub fn new(address: IpAddr, pairing: &PairingFile) -> Result<Self, IdeviceError> {
        let tls = TlsConnector::from(Arc::new(only(pairing.device_certificate.clone(), pairing.host_certificate.clone(), &pairing.host_private_key)?));
        Ok(Self { address, host: pairing.host_id.clone(), system: pairing.system_buid.clone(), tls })
    }

    pub async fn session(&self) -> Result<Session<'_>, IdeviceError> {
        let mut line = TcpStream::connect((self.address, LockdownClient::LOCKDOWND_PORT)).await?;
        let wish = [("Label", LABEL), ("Request", "StartSession"), ("HostID", &self.host), ("SystemBUID", &self.system)];
        let wish: plist::Dictionary = wish.into_iter().map(|(key, value)| (key.to_owned(), plist::Value::from(value))).collect();
        tell(&mut line, &plist::Value::Dictionary(wish)).await?;
        let answer = hear(&mut line).await?;
        if answer.get("EnableSessionSSL").and_then(plist::Value::as_boolean) != Some(true) {
            let why = answer.get("Error").and_then(plist::Value::as_string).unwrap_or("no secret session");
            return Err(IdeviceError::UnexpectedResponse(why.to_owned()));
        }
        Ok(Session { door: self, lockdown: LockdownClient::new(prove(&self.tls, line).await?) })
    }
}

impl Session<'_> {
    /// A service of the phone, over a line of its own on which it proves again who it is.
    pub async fn service(&mut self, name: &str) -> Result<Idevice, IdeviceError> {
        let (port, is_secret) = self.lockdown.start_service(name.to_owned()).await?;
        if !is_secret {
            return Err(IdeviceError::UnexpectedResponse(format!("{name} would not prove whose it is")));
        }
        prove(&self.door.tls, TcpStream::connect((self.door.address, port)).await?).await
    }
}

async fn prove(tls: &TlsConnector, line: TcpStream) -> Result<Idevice, IdeviceError> {
    let line: TlsStream<TcpStream> = tls.connect(ServerName::try_from("Device").expect("a name"), line).await?;
    Ok(Idevice::new(Box::new(line), LABEL))
}

async fn tell(line: &mut TcpStream, what: &plist::Value) -> Result<(), IdeviceError> {
    let mut text = Vec::new();
    what.to_writer_xml(&mut text)?;
    let length = u32::try_from(text.len()).map_err(|_| IdeviceError::IntegerOverflow)?;
    line.write_all(&[&length.to_be_bytes()[..], &text].concat()).await?;
    Ok(())
}

async fn hear(line: &mut TcpStream) -> Result<plist::Dictionary, IdeviceError> {
    let length = line.read_u32().await?;
    if length > LONGEST_ANSWER {
        return Err(IdeviceError::UnexpectedResponse(format!("{length} bytes instead of an answer")));
    }
    let mut text = vec![0; length as usize];
    line.read_exact(&mut text).await?;
    Ok(plist::from_bytes(&text)?)
}

/// Proves with this Mac's `own` certificate and its key who it is, and believes nobody but the holder of the certificate of the phone.
fn only(phone: CertificateDer<'static>, own: CertificateDer<'static>, key: &[u8]) -> Result<ClientConfig, IdeviceError> {
    let provider = Arc::new(aws_lc_rs::default_provider());
    let verifier = Arc::new(Only { certificate: phone, provider: provider.clone() });
    Ok(ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_client_auth_cert(vec![own], PrivateKeyDer::from_pem_slice(key)?)?)
}

#[derive(Debug)]
struct Only {
    certificate: CertificateDer<'static>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Only {
    /// The certificate of the pairing has no name and no end that would mean anything, so it is compared to the letter.
    fn verify_server_cert(&self, shown: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        if *shown == self.certificate { Ok(ServerCertVerified::assertion()) } else { Err(CertificateError::ApplicationVerificationFailure.into()) }
    }

    /// Everybody can show a certificate; only the phone has its key.
    fn verify_tls12_signature(&self, message: &[u8], shown: &CertificateDer<'_>, signed: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, shown, signed, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(&self, message: &[u8], shown: &CertificateDer<'_>, signed: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, shown, signed, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use rustls::ServerConfig;
    use rustls::server::{ClientHello, ResolvesServerCert};
    use rustls::sign::CertifiedKey;
    use tokio::net::TcpListener;
    use tokio_rustls::TlsAcceptor;

    use super::*;

    /// A certificate and its key, as the pairing makes them.
    fn identity() -> (CertificateDer<'static>, Vec<u8>) {
        let made = Command::new("/usr/bin/openssl").args(["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=test", "-addext", "basicConstraints=CA:TRUE", "-keyout", "/dev/stdout", "-out", "/dev/stdout"]).output().expect("macOS brings it");
        (CertificateDer::from_pem_slice(&made.stdout).expect("a certificate"), made.stdout)
    }

    /// Shows whatever certificate it was given, whether the key fits or not.
    #[derive(Debug)]
    struct Shows(Arc<CertifiedKey>);

    impl ResolvesServerCert for Shows {
        fn resolve(&self, _: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
            Some(self.0.clone())
        }
    }

    /// Whether this Mac goes on with somebody who shows this certificate and signs with this key.
    async fn is_believed(paired: &CertificateDer<'static>, shown: &CertificateDer<'static>, key: &[u8]) -> bool {
        let provider = Arc::new(aws_lc_rs::default_provider());
        let key = provider.key_provider.load_private_key(PrivateKeyDer::from_pem_slice(key).expect("a key")).expect("a key");
        let shows = Shows(Arc::new(CertifiedKey::new(vec![shown.clone()], key)));
        // iOS speaks 1.2 there
        let server = ServerConfig::builder_with_provider(provider).with_protocol_versions(&[&rustls::version::TLS12]).expect("a version").with_no_client_auth().with_cert_resolver(Arc::new(shows));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let line = TcpStream::connect(listener.local_addr().expect("an address")).await.expect("a line");
        let (own, own_key) = identity();
        let tls = TlsConnector::from(Arc::new(only(paired.clone(), own, &own_key).expect("a way to ask")));
        let phone = async { TlsAcceptor::from(Arc::new(server)).accept(listener.accept().await.expect("a call").0).await };
        let (_, proved) = tokio::join!(phone, prove(&tls, line));
        proved.is_ok()
    }

    #[tokio::test]
    async fn only_the_phone_of_the_pairing_is_believed() {
        let ((phone, key), (other, other_key)) = (identity(), identity());
        assert!(is_believed(&phone, &phone, &key).await);
        assert!(!is_believed(&phone, &other, &other_key).await, "another phone");
        assert!(!is_believed(&phone, &phone, &other_key).await, "somebody who has seen its certificate");
    }
}
