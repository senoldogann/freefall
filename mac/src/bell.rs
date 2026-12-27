//! The app on the phone rings here when its owner opens it, so that nobody has to keep a connection open all night to notice.
//! It is one packet through the private network, which knows who has sent it.
//!
//! It also calls, because iOS lets this Mac in only while the phone is on some Wi-Fi, and nothing keeps the app from coming out.
//! Whoever calls has to prove who he is like everybody else (`crate::companion`).

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::Mutex;
use tracing::info;

use crate::remote;

/// The app knows this number, too.
const PORT: u16 = 47812;
/// A network that has gone is back after a while, or the bell is hung somewhere else.
const BEFORE_LISTENING_AGAIN: Duration = Duration::from_secs(1);
/// The app rings and calls in the same moment. The ring is one packet and the call three, so the call is there one round trip later. That
/// takes up to 300 ms in a slow network; whoever waits longer only keeps a phone waiting that did not call.
const RING_TO_CALL: Duration = Duration::from_millis(350);

/// Hears nothing if this Mac or the phone is not in a private network.
pub struct Bell(Option<Door>);

struct Door {
    place: Place,
    /// Which other devices of the owner have knocked. The tunnel of Freefall is one of its own, next to that of
    /// Tailscale's app on the same phone.
    others: Mutex<HashSet<Ipv4Addr>>,
    rings: UdpSocket,
    calls: TcpListener,
    /// Who rang or called and has not been looked at yet.
    ringing: Mutex<Option<IpAddr>>,
    calling: Mutex<Option<(TcpStream, IpAddr)>>,
}

/// Where the phone finds this Mac in the private network, and where it comes from itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub own: Ipv4Addr,
    pub phone: Ipv4Addr,
}

impl Place {
    /// `None` unless both are in it.
    pub async fn towards(phone: Ipv4Addr) -> Option<Self> {
        match remote::own_address(phone).await {
            Some(IpAddr::V4(own)) if remote::is_private(own) => Some(Self { own, phone }),
            _ => None,
        }
    }
}

impl Bell {
    pub fn silent() -> Self {
        Self(None)
    }

    /// What rang before this is not heard any more.
    pub async fn hang(place: Place) -> Self {
        Self(Self::open(place, PORT).await.inspect_err(|error| info!(%error, "nobody can ring here")).ok())
    }

    async fn open(place: Place, port: u16) -> std::io::Result<Door> {
        let (rings, calls) = (UdpSocket::bind((place.own, port)).await?, TcpListener::bind((place.own, port)).await?);
        Ok(Door { place, others: Mutex::default(), rings, calls, ringing: Mutex::default(), calling: Mutex::default() })
    }

    pub fn place(&self) -> Option<Place> {
        self.0.as_ref().map(|door| door.place)
    }

    /// Returns when the phone rings. Whoever else sends something is not heard.
    pub async fn rings(&self) {
        let Some(door @ Door { rings, .. }) = &self.0 else { return std::future::pending().await };
        loop {
            // it stays there until it is known whose it is, because whoever waits here may stop waiting meanwhile
            let ringing = *door.ringing.lock().await;
            if let Some(from) = ringing {
                let is_owners = door.knows(from).await;
                *door.ringing.lock().await = None;
                if is_owners {
                    return;
                }
            }
            match rings.recv_from(&mut [0; 16]).await {
                Ok((_, from)) => *door.ringing.lock().await = Some(from.ip()),
                Err(error) => pause(&error).await,
            }
        }
    }

    /// Returns when the phone calls. Whoever else calls is hung up on.
    pub async fn call(&self) -> TcpStream {
        let Some(door @ Door { calls, .. }) = &self.0 else { return std::future::pending().await };
        loop {
            // as with the ring
            let calling = door.calling.lock().await.as_ref().map(|(_, from)| *from);
            if let Some(from) = calling {
                let is_owners = door.knows(from).await;
                if let Some((line, _)) = door.calling.lock().await.take()
                    && is_owners
                {
                    return line;
                }
            }
            match calls.accept().await {
                Ok((line, from)) => *door.calling.lock().await = Some((line, from.ip())),
                Err(error) => pause(&error).await,
            }
        }
    }

    /// The call that comes with a ring that was just heard. `None`: it only rang. One that comes later is still heard by `call`.
    pub async fn call_with_ring(&self) -> Option<TcpStream> {
        tokio::time::timeout(RING_TO_CALL, self.call()).await.ok()
    }
}

impl Door {
    /// Whether that is the phone, or another device of its owner. Tailscale vouches for the address and knows whose it is; who calls has to
    /// prove himself all the same.
    async fn knows(&self, address: IpAddr) -> bool {
        let IpAddr::V4(address) = address else { return false };
        if address == self.place.phone {
            return true;
        }
        if !remote::is_private(address) {
            return false;
        }
        if self.others.lock().await.contains(&address) {
            return true;
        }
        let is_owners = remote::belongs_to_owner(address).await;
        if is_owners {
            self.others.lock().await.insert(address);
        }
        is_owners
    }
}

async fn pause(error: &std::io::Error) {
    info!(%error, "the bell does not hear");
    tokio::time::sleep(BEFORE_LISTENING_AGAIN).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Ipv4Addr = Ipv4Addr::LOCALHOST;

    async fn bell(phone: Ipv4Addr) -> (Bell, std::net::SocketAddr, std::net::SocketAddr) {
        let door = Bell::open(Place { own: HERE, phone }, 0).await.expect("bound");
        let (rings, calls) = (door.rings.local_addr().expect("bound"), door.calls.local_addr().expect("bound"));
        (Bell(Some(door)), rings, calls)
    }

    #[tokio::test]
    async fn only_the_phone_is_heard() {
        let is_heard = async |bell: &Bell| tokio::time::timeout(Duration::from_millis(200), bell.rings()).await.is_ok();
        let ring = async |there| UdpSocket::bind((HERE, 0)).await.expect("bound").send_to(b"ring", there).await.expect("sent");
        let ((phone, at_phone, _), (other, at_other, _)) = (bell(HERE).await, bell(Ipv4Addr::new(100, 64, 0, 1)).await);
        ring(at_phone).await;
        ring(at_other).await;
        assert!(is_heard(&phone).await && !is_heard(&other).await);
        // one ring is heard once, and without a network nobody rings
        assert!(!is_heard(&phone).await && !is_heard(&Bell::silent()).await);
    }

    #[tokio::test]
    async fn only_the_phone_gets_through() {
        let gets_through = async |bell: &Bell| tokio::time::timeout(Duration::from_millis(200), bell.call()).await.is_ok();
        let ((phone, _, at_phone), (other, _, at_other)) = (bell(HERE).await, bell(Ipv4Addr::new(100, 64, 0, 1)).await);
        let _calls = (TcpStream::connect(at_phone).await.expect("called"), TcpStream::connect(at_other).await.expect("called"));
        assert!(gets_through(&phone).await && !gets_through(&other).await);
        assert!(!gets_through(&phone).await && !gets_through(&Bell::silent()).await);
    }

    #[tokio::test]
    async fn a_call_is_waited_for_after_a_ring_but_not_for_long() {
        let (phone, at_rings, at_calls) = bell(HERE).await;
        let ring = async || UdpSocket::bind((HERE, 0)).await.expect("bound").send_to(b"ring", at_rings).await.expect("sent");
        let call = async |later: Duration| {
            ring().await;
            tokio::time::sleep(later).await;
            TcpStream::connect(at_calls).await.expect("called")
        };
        let hears = async || {
            phone.rings().await;
            phone.call_with_ring().await
        };
        // one round trip later, as over a slow network
        let (line, _app) = tokio::join!(hears(), call(Duration::from_millis(150)));
        assert!(line.is_some());
        // whoever only rings keeps nobody waiting, and a call that is late is not lost
        let start = std::time::Instant::now();
        let (line, _) = tokio::join!(hears(), ring());
        assert!(line.is_none() && start.elapsed() < RING_TO_CALL * 2);
        let _app = call(Duration::ZERO).await;
        assert!(tokio::time::timeout(Duration::from_secs(5), phone.call()).await.is_ok());
    }
}
