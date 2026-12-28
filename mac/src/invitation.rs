//! The phone pairs with itself, so that no computer has to bring what lets one in (`alone.rs`).
//!
//! Since iOS 27 the page Settings, Privacy & Security, Developer Mode lists every host that offers itself over Bonjour, and pairs with the one the
//! owner taps. The tunnel of the app offers itself there, because it does not fall asleep while he is in Settings. That a phone takes itself for such
//! a host was learned from Mobile Dive (github.com/PallavAg/mobile-dive), BariStore and siboot; the conversation is that of `idevice`.

use std::net::{IpAddr, Ipv6Addr, SocketAddr, SocketAddrV6, UdpSocket};
use std::time::Duration;

use astro_dnssd::{DNSServiceBuilder, RegisteredDnsService};
use futures_util::stream::{FuturesUnordered, StreamExt};
use idevice::IdeviceError;
use idevice::remote_pairing::{PairableHost, PairableHostInfo, RpPairingFile, RpPairingSocket};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::MissedTickBehavior;

use crate::remote::{device_error, io_error};

/// iOS takes a host for a computer and wants to hear of a Mac.
const MODEL: &str = "Mac17,7";
const SERVICE: &str = "_remotepairing-pairable-host._tcp";
/// He has to find the page, and iOS may start the phone anew before it lets him.
const TIME_TO_AGREE: Duration = Duration::from_secs(600);
/// From his tap to the end he only types his passcode.
const TIME_TO_PAIR: Duration = Duration::from_secs(120);
/// So often it is looked whether the notice still stands: iOS may take it down while the phone sleeps, and nothing brings it back.
const BETWEEN_LOOKS: Duration = Duration::from_secs(5);
const AFTER_A_FAILURE: Duration = Duration::from_millis(200);

/// Fixed words and numbers only, because they are written into the log.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvitationError {
    #[error("nobody can knock: {0}")]
    Listen(String),
    #[error("the notice cannot be put up")]
    Announce,
    #[error("the notice was taken down")]
    TakenDown,
    #[error("nobody agreed in time, last: {0}")]
    TooLate(String),
}

/// Stands on the page of the settings for as long as this is held.
pub struct Invitation {
    listener: TcpListener,
    record: RpPairingFile,
    host: PairableHostInfo,
    notice: RegisteredDnsService,
}

impl Invitation {
    /// `name` is what Settings calls it. Whoever is near sees it there, too, so it has to differ from phone to phone.
    pub async fn open(name: &str) -> Result<Self, InvitationError> {
        let listener = TcpListener::bind((Ipv6Addr::UNSPECIFIED, 0)).await.map_err(|error| InvitationError::Listen(io_error(&error)))?;
        let port = listener.local_addr().map_err(|error| InvitationError::Listen(io_error(&error)))?.port();
        let record = RpPairingFile::generate(name);
        let mut host = PairableHostInfo::generate(name, MODEL);
        // iOS asks for the passcode itself, and nobody but this phone is listened to
        host.allows_pinless_pairing = true;
        // it is seen in the whole network: put up for this device alone (`kDNSServiceInterfaceIndexLocalOnly`) Settings does not show it (iOS 27.2, 2026-12-28)
        let notice = DNSServiceBuilder::new(SERVICE, port)
            .with_name(record.identifier())
            .with_txt_record(host.mdns_txt_records(record.identifier()).into_iter().collect());
        // it waits for iOS, and the way into the phone must not stand still meanwhile
        let notice = tokio::task::spawn_blocking(|| notice.register()).await.ok().and_then(Result::ok).ok_or(InvitationError::Announce)?;
        Ok(Self { listener, record, host, notice })
    }

    /// Returns what lets one in, once the owner has agreed. Whoever breaks off may begin again. Whether iOS has kept its part has to be tried.
    pub async fn accepted(self) -> Result<Vec<u8>, InvitationError> {
        let mut last = "nobody knocked".to_owned();
        let accepted = async {
            // one that says nothing must not keep the others waiting
            let mut callers = FuturesUnordered::new();
            let mut looks = tokio::time::interval(BETWEEN_LOOKS);
            looks.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                tokio::select! {
                    caller = self.listener.accept() => match caller {
                        Ok((caller, address)) if is_own(address) => callers.push(self.pair(caller)),
                        Ok(_) => {}
                        Err(_) => tokio::time::sleep(AFTER_A_FAILURE).await,
                    },
                    Some(paired) = callers.next() => match paired {
                        Ok(record) => return Ok(record.to_bytes()),
                        Err(why) => last = why,
                    },
                    _ = looks.tick() => if !self.notice.is_alive() { return Err(InvitationError::TakenDown) },
                }
            }
        };
        let in_time = tokio::time::timeout(TIME_TO_AGREE, accepted).await;
        in_time.unwrap_or(Err(InvitationError::TooLate(last)))
    }

    async fn pair(&self, caller: TcpStream) -> Result<RpPairingFile, String> {
        let mut record = self.record.clone();
        let mut host = PairableHost::new(RpPairingSocket::new_device(caller), self.host.clone());
        let paired = tokio::time::timeout(TIME_TO_PAIR, host.accept(&mut record, |_| async {})).await;
        paired.unwrap_or(Err(IdeviceError::Timeout)).map(|_| record).map_err(|error| device_error(&error))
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
