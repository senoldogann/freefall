//! The way to the phone that works from anywhere: RemotePairing, the door Xcode uses for phones on the network, through a
//! private network such as Tailscale's. Lockdown, the usual door, refuses whoever comes through a VPN (iOS 26.4).
//!
//! iOS opens this door only while the phone is on some Wi-Fi, but a tunnel that is open survives the way from Wi-Fi to
//! mobile data (an hour and more, github.com/mh-mobile/RoamRun/pull/40). So it is opened at home already, before it is
//! needed, and much patience is shown to it.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use idevice::provider::IdeviceProvider;
use idevice::remote_pairing::{RemotePairingClient, RemotePairingLockdownService, RpPairingFile, RpPairingSocket, connect_tls_psk_tunnel_native};
use idevice::rsd::RsdHandshake;
use idevice::tcp::adapter::Adapter;
use idevice::{IdeviceError, IdeviceService};
use socket2::{SockRef, TcpKeepalive};
use tokio::net::{TcpStream, UdpSocket};

use crate::way::{Kind, Route};

/// The conversation in which iOS lets this Mac in. It has to live as long as the tunnel.
pub type Control = RemotePairingClient<RpPairingSocket<TcpStream>>;

/// What the phone knows this Mac by.
const NAME: &str = "freefall-mac";
/// Where iOS opens this door after a start of the phone.
const PORT: u16 = 49152;
const TIME_TO_REACH: Duration = Duration::from_millis(1500);
const TIME_TO_ENTER: Duration = Duration::from_secs(6);
/// How long the phone may be without a network, in a tunnel or a lift, before the way counts as lost.
const PATIENCE: Duration = Duration::from_secs(600);
const BETWEEN_KNOCKS: Duration = Duration::from_secs(10);

/// Introduces this Mac over a way the phone trusts already, once. The phone shows nothing and asks nothing.
pub async fn introduce(door: &dyn IdeviceProvider) -> Result<Vec<u8>, IdeviceError> {
    let mut client = RemotePairingLockdownService::connect(door).await?.into_client(NAME)?;
    let mut record = RpPairingFile::generate(NAME);
    client.connect(&mut record, || async { "000000".to_owned() }).await?;
    Ok(record.to_bytes())
}

/// Whether an address belongs to a private network of Tailscale's kind. It knows who is behind each address, which this
/// library does not check itself, so nothing else is believed.
pub fn is_private(address: Ipv4Addr) -> bool {
    let [a, b, ..] = address.octets();
    a == 100 && (64..128).contains(&b)
}

/// Whether this Mac is in such a network, too, and would go through it.
async fn is_reachable(address: Ipv4Addr) -> bool {
    let route = async {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
        socket.connect((address, PORT)).await?;
        socket.local_addr()
    };
    is_private(address) && matches!(route.await, Ok(SocketAddr::V4(own)) if is_private(*own.ip()))
}

async fn dial(address: SocketAddr) -> Result<TcpStream, IdeviceError> {
    let stream = tokio::time::timeout(TIME_TO_REACH, TcpStream::connect(address)).await.map_err(|_| IdeviceError::Timeout)??;
    stream.set_nodelay(true)?;
    // a phone that has forgotten the tunnel says so at the next knock; one without a network says nothing for a while
    let knocks = (PATIENCE.as_secs() / BETWEEN_KNOCKS.as_secs()) as u32;
    SockRef::from(&stream).set_tcp_keepalive(&TcpKeepalive::new().with_time(BETWEEN_KNOCKS).with_interval(BETWEEN_KNOCKS).with_retries(knocks))?;
    Ok(stream)
}

/// Nothing if this Mac cannot get there, so that another way is tried without a delay.
pub async fn open(address: Ipv4Addr, record: &[u8]) -> Result<Option<Route>, IdeviceError> {
    if !is_reachable(address).await {
        return Ok(None);
    }
    tokio::time::timeout(TIME_TO_ENTER, enter(address.into(), record)).await.map_err(|_| IdeviceError::Timeout)?.map(Some)
}

async fn enter(address: IpAddr, record: &[u8]) -> Result<Route, IdeviceError> {
    let mut record = RpPairingFile::from_bytes(record)?;
    let mut control: Control = RemotePairingClient::new(RpPairingSocket::new(dial(SocketAddr::new(address, PORT)).await?), NAME);
    control.attempt_pair_verify().await?;
    control.validate_pairing(&mut record).await?;
    let port = control.create_tcp_listener().await?;
    let pipe = connect_tls_psk_tunnel_native(dial(SocketAddr::new(address, port)).await?, control.encryption_key()).await?;
    let place = |text: &str| text.parse::<IpAddr>().map_err(|error| IdeviceError::UnexpectedResponse(format!("address in the tunnel: {error}")));
    let (ours, theirs) = (place(&pipe.info.client_address)?, place(&pipe.info.server_address)?);
    let (mtu, directory) = (usize::from(pipe.info.mtu), pipe.info.server_rsd_port);
    let mut adapter = Adapter::new(Box::new(pipe.into_inner()), ours, theirs);
    adapter.set_mss(mtu.min(8192) - 60);
    let mut tunnel = adapter.to_async_handle();
    let services = RsdHandshake::new(tunnel.connect(directory).await?).await?;
    // there is no heartbeat here: iOS hangs up on it at once. The knocks of `dial` tell when the tunnel has gone.
    Ok(Route { tunnel, services, kind: Kind::Anywhere, pulse: None, control: Some(control) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_of_the_private_network_are_believed() {
        let private = |text: &str| is_private(text.parse().expect("an address"));
        assert!(private("100.82.89.122") && private("100.64.0.1") && private("100.127.255.254"));
        assert!(!private("100.63.0.1") && !private("100.128.0.1") && !private("192.168.1.119") && !private("10.7.0.1"));
    }
}
