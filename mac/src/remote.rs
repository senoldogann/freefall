//! The way to the phone that works from anywhere: RemotePairing, the door Xcode uses for phones on the network, through a
//! private network such as Tailscale's. Lockdown, the usual door, refuses whoever comes through a VPN (iOS 26.4).
//!
//! iOS opens this door only while the phone is on some Wi-Fi, but a tunnel that is open survives the way from Wi-Fi to
//! mobile data (an hour and more, github.com/mh-mobile/RoamRun/pull/40). So it is opened at home already, before it is
//! needed, and much patience is shown to it.

use std::future::Future;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use futures_util::stream::{FuturesUnordered, StreamExt};
use idevice::provider::IdeviceProvider;
use idevice::remote_pairing::{RemotePairingClient, RemotePairingLockdownService, RpPairingFile, RpPairingSocket, connect_tls_psk_tunnel_native};
use idevice::rsd::RsdHandshake;
use idevice::tcp::adapter::Adapter;
use idevice::{IdeviceError, IdeviceService};
use socket2::{Domain, SockRef, Socket, TcpKeepalive, Type};
use tokio::net::{TcpSocket, TcpStream, UdpSocket};
use tokio::time::{Interval, MissedTickBehavior};

use crate::way::{Kind, Route};

/// The conversation in which iOS lets this Mac in. It has to live as long as the tunnel.
pub type Control = RemotePairingClient<RpPairingSocket<TcpStream>>;

/// What the phone knows this Mac by.
const NAME: &str = "freefall-mac";
/// Where iOS opens this door after a start of the phone.
const PORT: u16 = 49152;
/// Tailscale on this Mac answers at once or not at all.
const TIME_TO_ASK: Duration = Duration::from_secs(3);
const TIME_TO_REACH: Duration = Duration::from_millis(1500);
/// A call that came too early is lost, and the system repeats it only once a second.
const BETWEEN_CALLS: Duration = Duration::from_millis(500);
const TIME_TO_ENTER: Duration = Duration::from_secs(6);
/// How long the phone may be without a network, in a tunnel or a lift, before the way counts as lost.
const PATIENCE: Duration = Duration::from_secs(600);
const BETWEEN_KNOCKS: Duration = Duration::from_secs(10);
/// The same while the phone rests. A knock wakes its radio, and Tailscale stays awake for most of a minute after it.
const BETWEEN_KNOCKS_AT_REST: Duration = Duration::from_secs(900);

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

/// Whether a device of the private network belongs to whoever this Mac belongs to, and to him as a person and not under a tag.
pub async fn belongs_to_owner(address: Ipv4Addr) -> bool {
    let address = address.to_string();
    let (status, whois) = (["status", "--json", "--peers=false"], ["whois", "--json", address.as_str()]);
    let (own, other) = tokio::join!(ask_tailscale(&status), ask_tailscale(&whois));
    own.zip(other).is_some_and(|(own, other)| is_same_owner(&own, &other))
}

fn is_same_owner(own: &serde_json::Value, other: &serde_json::Value) -> bool {
    let is_tagged = other["Node"]["Tags"].as_array().is_some_and(|tags| !tags.is_empty());
    let (own, other) = (own["Self"]["UserID"].as_u64(), other["UserProfile"]["ID"].as_u64());
    !is_tagged && own.is_some() && own == other
}

async fn ask_tailscale(what: &[&str]) -> Option<serde_json::Value> {
    const APP: &str = "/Applications/Tailscale.app/Contents/MacOS/Tailscale";
    let program = if std::path::Path::new(APP).exists() { APP } else { "tailscale" };
    let answer = tokio::process::Command::new(program).args(what).stdin(std::process::Stdio::null()).kill_on_drop(true).output();
    let answer = tokio::time::timeout(TIME_TO_ASK, answer).await.ok()?.ok()?;
    serde_json::from_slice(&answer.stdout).ok()
}

/// The address this Mac would write to another one from, if it can. Nothing is sent.
pub async fn own_address(towards: Ipv4Addr) -> Option<IpAddr> {
    let route = async {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
        socket.connect((towards, PORT)).await?;
        socket.local_addr()
    };
    route.await.ok().map(|own: SocketAddr| own.ip())
}

/// Whether this Mac is in such a network, too, and would go through it.
async fn is_reachable(address: Ipv4Addr) -> bool {
    is_private(address) && matches!(own_address(address).await, Some(IpAddr::V4(own)) if is_private(own))
}

/// The interface a call goes out by. Only whoever is a tunnel himself has to name it: iOS leads the calls of a packet tunnel past its own
/// tunnel.
pub type Through = Option<NonZeroU32>;

async fn dial(address: SocketAddr, through: Through) -> Result<TcpStream, IdeviceError> {
    let socket = Socket::new(Domain::for_address(address), Type::STREAM, None)?;
    if through.is_some() {
        socket.bind_device_by_index_v4(through)?;
    }
    socket.set_nonblocking(true)?;
    let socket = TcpSocket::from_std_stream(socket.into());
    let stream = tokio::time::timeout(TIME_TO_REACH, socket.connect(address)).await.map_err(|_| IdeviceError::Timeout)??;
    stream.set_nodelay(true)?;
    knock(&SockRef::from(&stream), BETWEEN_KNOCKS)?;
    Ok(stream)
}

/// A phone that has forgotten the tunnel says so at the next knock; one without a network says nothing for a while.
fn knock(line: &Socket, every: Duration) -> std::io::Result<()> {
    let knocks = (PATIENCE.as_secs() / BETWEEN_KNOCKS.as_secs()) as u32;
    line.set_tcp_keepalive(&TcpKeepalive::new().with_time(every).with_interval(BETWEEN_KNOCKS).with_retries(knocks))
}

/// The connections a tunnel consists of, to tell the system how often to knock at the other end. It closes them only when this
/// is gone, too.
pub struct Lines([Socket; 2]);

impl Lines {
    /// Nothing goes over them any more by itself.
    pub fn fall_silent(&self) -> std::io::Result<()> {
        self.0.iter().try_for_each(|line| knock(line, BETWEEN_KNOCKS_AT_REST))
    }

    pub fn wake(&self) -> std::io::Result<()> {
        self.0.iter().try_for_each(|line| knock(line, BETWEEN_KNOCKS))
    }
}

/// What comes of calling at the phone's door.
#[derive(Debug)]
pub enum Answer<S> {
    Open(S),
    /// The phone is there, but keeps this door shut.
    Refused,
    Silent,
    /// This Mac cannot get there, or not now.
    NoWay(IdeviceError),
    /// Nobody called, because it was in vain a short while ago.
    Spared,
}

pub async fn call(address: Ipv4Addr) -> Answer<TcpStream> {
    if !is_reachable(address).await {
        return Answer::NoWay(IdeviceError::NoEstablishedConnection);
    }
    knock_at(address, PORT, None).await
}

/// The same for the phone calling itself through its own packet tunnel (`crate::alone`), on the port discovered via Bonjour or
/// falling back to `49152`.
pub async fn dial_itself(address: Ipv4Addr, port: u16, through: Through) -> Answer<TcpStream> {
    knock_at(address, if port == 0 { PORT } else { port }, through).await
}

async fn knock_at(address: Ipv4Addr, port: u16, through: Through) -> Answer<TcpStream> {
    match dial(SocketAddr::new(address.into(), port), through).await {
        Ok(stream) => Answer::Open(stream),
        Err(IdeviceError::Timeout) => Answer::Silent,
        Err(IdeviceError::Socket(error)) if error.kind() == ErrorKind::ConnectionRefused => Answer::Refused,
        Err(error) => Answer::NoWay(error),
    }
}

/// Calls again and again, while those who called before may still be answered. Whoever is not needed any more hangs up.
pub struct Calls<A, F> {
    call: A,
    open: FuturesUnordered<F>,
    beat: Interval,
}

impl<S, F: Future<Output = Answer<S>>, A: FnMut() -> F> Calls<A, F> {
    pub fn new(call: A) -> Self {
        let mut beat = tokio::time::interval(BETWEEN_CALLS);
        beat.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Self { call, open: FuturesUnordered::new(), beat }
    }

    pub async fn next(&mut self) -> Answer<S> {
        loop {
            tokio::select! {
                biased;
                Some(answer) = self.open.next() => return answer,
                _ = self.beat.tick() => self.open.push((self.call)()),
            }
        }
    }

    /// Goes on until the door is open.
    pub async fn until_open(&mut self) -> S {
        loop {
            if let Answer::Open(stream) = self.next().await {
                return stream;
            }
        }
    }
}

/// Goes in where a call was answered.
pub async fn enter(door: TcpStream, address: Ipv4Addr, record: &[u8], through: Through) -> Result<Route, IdeviceError> {
    tokio::time::timeout(TIME_TO_ENTER, shake_hands(door, address.into(), record, through)).await.map_err(|_| IdeviceError::Timeout)?
}

async fn shake_hands(door: TcpStream, address: IpAddr, record: &[u8], through: Through) -> Result<Route, IdeviceError> {
    let mut record = RpPairingFile::from_bytes(record)?;
    let first = SockRef::from(&door).try_clone()?;
    let mut control: Control = RemotePairingClient::new(RpPairingSocket::new(door), NAME);
    control.attempt_pair_verify().await?;
    control.validate_pairing(&mut record).await?;
    let port = control.create_tcp_listener().await?;
    let pipe = dial(SocketAddr::new(address, port), through).await?;
    let lines = Lines([first, SockRef::from(&pipe).try_clone()?]);
    let pipe = connect_tls_psk_tunnel_native(pipe, control.encryption_key()).await?;
    let place = |text: &str| text.parse::<IpAddr>().map_err(|error| IdeviceError::UnexpectedResponse(format!("address in the tunnel: {error}")));
    let (ours, theirs) = (place(&pipe.info.client_address)?, place(&pipe.info.server_address)?);
    let (mtu, directory) = (usize::from(pipe.info.mtu), pipe.info.server_rsd_port);
    let mut adapter = Adapter::new(Box::new(pipe.into_inner()), ours, theirs);
    adapter.set_mss(mtu.min(8192) - 60);
    let mut tunnel = adapter.to_async_handle();
    let services = RsdHandshake::new(tunnel.connect(directory).await?).await?;
    // there is no heartbeat here: iOS hangs up on it at once. The knocks of `dial` tell when the tunnel has gone.
    Ok(Route { tunnel, services, kind: Kind::Anywhere, pulse: None, held: Some(Arc::new((control, lines))) })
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

    #[test]
    fn only_a_device_of_the_same_person_is_the_owners() {
        let own = serde_json::json!({ "Self": { "UserID": 7 } });
        let other = |id: u64, tags: &[&str]| serde_json::json!({ "Node": { "Tags": tags }, "UserProfile": { "ID": id } });
        assert!(is_same_owner(&own, &other(7, &[])));
        assert!(!is_same_owner(&own, &other(8, &[])) && !is_same_owner(&own, &other(7, &["tag:server"])));
        assert!(!is_same_owner(&serde_json::json!({}), &serde_json::json!({})));
    }
}
