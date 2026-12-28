//! The phone pairs with itself, so that no computer has to bring what lets one in (`alone.rs`).
//!
//! Since iOS 27 the page Settings, Privacy & Security, Developer Mode lists every host nearby that offers itself over Bonjour, and pairs with the one the
//! owner taps. The tunnel of the app offers itself there, because it does not fall asleep while he is in Settings. That a phone takes itself for such
//! a host was learned from Mobile Dive (github.com/PallavAg/mobile-dive), BariStore and siboot; the conversation is that of `idevice`.

use std::io;
use std::net::{IpAddr, Ipv6Addr, SocketAddr, SocketAddrV6, UdpSocket};
use std::time::Duration;

use astro_dnssd::{DNSServiceBuilder, RegisteredDnsService};
use idevice::remote_pairing::{PairableHost, PairableHostInfo, RpPairingFile, RpPairingSocket};
use tokio::net::{TcpListener, TcpStream};

/// What Settings calls it.
const NAME: &str = "Freefall";
/// iOS takes a host for a computer and wants to hear of a Mac.
const MODEL: &str = "Mac17,7";
const SERVICE: &str = "_remotepairing-pairable-host._tcp";
/// From his tap to the end he only types his passcode.
const TIME_TO_PAIR: Duration = Duration::from_secs(120);

#[derive(Debug, thiserror::Error)]
pub enum InvitationError {
    #[error("nobody can knock: {0}")]
    Listen(#[from] io::Error),
    #[error("the phone cannot be told: {0}")]
    Announce(String),
}

/// Stands on the page of the settings for as long as this is held.
pub struct Invitation {
    listener: TcpListener,
    record: RpPairingFile,
    host: PairableHostInfo,
    _notice: RegisteredDnsService,
}

impl Invitation {
    pub async fn open() -> Result<Self, InvitationError> {
        let listener = TcpListener::bind((Ipv6Addr::UNSPECIFIED, 0)).await?;
        let record = RpPairingFile::generate(NAME);
        let mut host = PairableHostInfo::generate(NAME, MODEL);
        // iOS asks for the passcode itself, and nobody but this phone is listened to, so a code to copy from one page to the other protects nothing
        host.allows_pinless_pairing = true;
        let notice = DNSServiceBuilder::new(SERVICE, listener.local_addr()?.port())
            .with_name(record.identifier())
            .with_txt_record(host.mdns_txt_records(record.identifier()).into_iter().collect())
            .register()
            .map_err(|error| InvitationError::Announce(error.to_string()))?;
        Ok(Self { listener, record, host, _notice: notice })
    }

    /// Returns what lets one in, once the owner has agreed. Whoever breaks off may begin again.
    pub async fn accepted(mut self) -> Result<Vec<u8>, InvitationError> {
        loop {
            let (caller, address) = self.listener.accept().await?;
            // the notice is seen in the whole network
            if !is_own(address) {
                tracing::info!("somebody else knocked");
                continue;
            }
            match tokio::time::timeout(TIME_TO_PAIR, self.pair(caller)).await {
                Ok(Ok(())) => return Ok(self.record.to_bytes()),
                Ok(Err(error)) => tracing::info!(%error, "the phone did not pair with itself"),
                Err(_) => tracing::info!("the phone began to pair with itself and did not go on"),
            }
        }
    }

    async fn pair(&mut self, caller: TcpStream) -> Result<(), idevice::IdeviceError> {
        let mut host = PairableHost::new(RpPairingSocket::new_device(caller), self.host.clone());
        host.accept(&mut self.record, |_| async {}).await.map(drop)
    }
}

/// Whether a caller has an address of this very device: nobody can bind to one that belongs to somebody else.
fn is_own(caller: SocketAddr) -> bool {
    let address = match caller {
        SocketAddr::V6(caller) => match caller.ip().to_canonical() {
            IpAddr::V4(address) => SocketAddr::from((address, 0)),
            IpAddr::V6(address) => SocketAddrV6::new(address, 0, 0, caller.scope_id()).into(),
        },
        SocketAddr::V4(caller) => SocketAddr::from((*caller.ip(), 0)),
    };
    UdpSocket::bind(address).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_device_is_listened_to() {
        for own in ["127.0.0.1:5000", "[::1]:5000", "[::ffff:127.0.0.1]:5000"] {
            assert!(is_own(own.parse().expect("an address")), "{own}");
        }
        // addresses for documentation, which nobody has
        for other in ["192.0.2.7:5000", "[2001:db8::7]:5000", "[::ffff:192.0.2.7]:5000"] {
            assert!(!is_own(other.parse().expect("an address")), "{other}");
        }
    }
}
