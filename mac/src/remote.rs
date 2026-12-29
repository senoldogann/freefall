//! The way to the phone that works from anywhere: RemotePairing, the door Xcode uses for phones on the network, through a
//! private network such as Tailscale's. Lockdown, the usual door, refuses whoever comes through a VPN (iOS 26.4).
//!
//! iOS opens this door only while the phone is on some Wi-Fi, but a tunnel that is open survives the way from Wi-Fi to
//! mobile data (an hour and more, github.com/mh-mobile/RoamRun/pull/40). So it is opened at home already, before it is
//! needed, and much patience is shown to it.

mod failure;
#[cfg(test)]
mod fault_tests;

use std::future::Future;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use futures_util::FutureExt;

use futures_util::stream::{FuturesUnordered, StreamExt};
use idevice::provider::IdeviceProvider;
use idevice::remote_pairing::{RemotePairingClient, RemotePairingLockdownService, RpPairingFile, RpPairingSocket, connect_tls_psk_tunnel_native};
use idevice::rsd::RsdHandshake;
use idevice::tcp::adapter::Adapter;
use idevice::tcp::handle::AdapterHandle;
use idevice::{IdeviceError, IdeviceService, ReadWrite};
use socket2::{Domain, SockRef, Socket, TcpKeepalive, Type};
use tokio::net::{TcpSocket, TcpStream, UdpSocket};
use tokio::time::{Instant, Interval, MissedTickBehavior};

use crate::way::{Kind, Route};

pub use failure::{PortSource, RouteFailure, Stage};
pub(crate) use failure::{Step, device_error, io_error};

/// The conversation in which iOS lets this Mac in. It has to live as long as the tunnel.
pub type Control = RemotePairingClient<RpPairingSocket<TcpStream>>;

/// What the phone knows this Mac by.
const NAME: &str = "freefall-mac";
/// Where iOS opens this door after a start of the phone.
pub(crate) const PORT: u16 = 49152;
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
    own.ok().zip(other.ok()).is_some_and(|(own, other)| is_same_owner(&own, &other))
}

fn is_same_owner(own: &serde_json::Value, other: &serde_json::Value) -> bool {
    same_owner(own["Self"]["UserID"].as_u64(), other["UserProfile"]["ID"].as_u64(), &other["Node"]["Tags"])
}

fn same_owner(own: Option<u64>, other: Option<u64>, tags: &serde_json::Value) -> bool {
    let is_untagged = tags.is_null() || tags.as_array().is_some_and(Vec::is_empty);
    is_untagged && own.is_some_and(|id| id != 0 && other == Some(id))
}

/// An address Tailscale assigned to an untagged device of this Mac's owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OwnedAddress(Ipv4Addr);

impl OwnedAddress {
    pub(crate) fn ip(self) -> Ipv4Addr {
        self.0
    }
}

#[derive(Default)]
pub(crate) struct OwnerPhones {
    pub known: Option<OwnedAddress>,
    pub others: Vec<OwnedAddress>,
}

pub(crate) async fn owner_phones(known: Ipv4Addr) -> Result<OwnerPhones, TailscaleError> {
    ask_tailscale(&["status", "--json"]).await.map(|status| phones_in_status(&status, known))
}

fn phones_in_status(status: &serde_json::Value, known: Ipv4Addr) -> OwnerPhones {
    let owner = status["Self"]["UserID"].as_u64();
    let mut phones = OwnerPhones::default();
    for peer in status["Peer"].as_object().into_iter().flat_map(|peers| peers.values()) {
        if !same_owner(owner, peer["UserID"].as_u64(), &peer["Tags"]) {
            continue;
        }
        let is_online_ios = peer["Online"].as_bool() == Some(true)
            && peer["OS"].as_str().is_some_and(|os| os.eq_ignore_ascii_case("ios"));
        let addresses = peer["TailscaleIPs"].as_array().into_iter().flatten()
            .filter_map(|ip| ip.as_str()?.parse::<Ipv4Addr>().ok()).filter(|ip| is_private(*ip));
        for ip in addresses {
            if ip == known {
                phones.known = Some(OwnedAddress(ip));
            } else if is_online_ios {
                phones.others.push(OwnedAddress(ip));
            }
        }
    }
    phones.others.sort_unstable_by_key(|address| address.ip());
    phones.others.dedup();
    phones
}

/// Tries one phone at a time and drops every route without the configured UDID.
pub(crate) async fn find_phone<T>(
    addresses: impl IntoIterator<Item = OwnedAddress>,
    udid: &str,
    probe: impl AsyncFn(OwnedAddress) -> Option<(Option<String>, T)>,
) -> Option<(OwnedAddress, T)> {
    for address in addresses {
        if let Some((id, route)) = probe(address).await
            && is_phone(id.as_deref(), udid)
        {
            return Some((address, route));
        }
    }
    None
}

pub(crate) fn is_phone(id: Option<&str>, udid: &str) -> bool {
    !udid.is_empty() && id.is_some_and(|id| id.eq_ignore_ascii_case(udid))
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum TailscaleError {
    #[error("the command did not answer in time: {0}")]
    Timeout(#[from] tokio::time::error::Elapsed),
    #[error("cannot run the command: {0}")]
    Command(#[from] std::io::Error),
    #[error("the command exited with {status}: {stderr}")]
    Exit { status: std::process::ExitStatus, stderr: String },
    #[error("the command returned {bytes} bytes that are not JSON: {error}; {stderr}")]
    Json { error: serde_json::Error, bytes: usize, stderr: String },
}

async fn ask_tailscale(what: &[&str]) -> Result<serde_json::Value, TailscaleError> {
    // started by launchd, the program takes itself for the app with windows unless it is told (its own words; seen on 2026-12-27)
    const APP: &str = "/Applications/Tailscale.app/Contents/MacOS/Tailscale";
    let program = if std::path::Path::new(APP).exists() { APP } else { "tailscale" };
    let answer = tokio::process::Command::new(program).env("TAILSCALE_BE_CLI", "true").args(what).stdin(std::process::Stdio::null()).kill_on_drop(true).output();
    let answer = tokio::time::timeout(TIME_TO_ASK, answer).await??;
    if !answer.status.success() {
        return Err(TailscaleError::Exit { status: answer.status, stderr: String::from_utf8_lossy(&answer.stderr).trim().to_owned() });
    }
    serde_json::from_slice(&answer.stdout).map_err(|error| TailscaleError::Json { error, bytes: answer.stdout.len(), stderr: String::from_utf8_lossy(&answer.stderr).trim().to_owned() })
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
        self.knock(BETWEEN_KNOCKS_AT_REST)
    }

    pub fn wake(&self) -> std::io::Result<()> {
        self.knock(BETWEEN_KNOCKS)
    }

    /// The tunnel goes on when the phone has closed the conversation before it, so each line is told, whatever became of the other.
    fn knock(&self, every: Duration) -> std::io::Result<()> {
        self.0.iter().map(|line| knock(line, every)).fold(Ok(()), std::io::Result::and)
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

impl<S> Answer<S> {
    fn map_open<T>(self, open: impl FnOnce(S) -> T) -> Answer<T> {
        match self {
            Answer::Open(stream) => Answer::Open(open(stream)),
            Answer::Refused => Answer::Refused,
            Answer::Silent => Answer::Silent,
            Answer::NoWay(error) => Answer::NoWay(error),
            Answer::Spared => Answer::Spared,
        }
    }
}

pub(crate) async fn call(address: OwnedAddress, announced: Option<u16>) -> Answer<(TcpStream, (u16, PortSource))> {
    let address = address.ip();
    if !is_reachable(address).await {
        return Answer::NoWay(IdeviceError::NoEstablishedConnection);
    }
    call_at(address, announced, PORT).await
}

/// The announced port first, and where the phone is there but keeps that one shut, the usual one: iOS may have chosen anew since. Where nobody
/// says anything, nobody would at the other port either. This runs twice a second for as long as the phone is away, so it notes nothing.
async fn call_at(address: Ipv4Addr, announced: Option<u16>, usual: u16) -> Answer<(TcpStream, (u16, PortSource))> {
    let Some(port) = announced.filter(|port| *port != usual) else {
        return knock_at(address, usual).await.map_open(|stream| (stream, (usual, PortSource::Usual)));
    };
    match knock_at(address, port).await {
        Answer::Refused => knock_at(address, usual).await.map_open(|stream| (stream, (usual, PortSource::Usual))),
        other => other.map_open(|stream| (stream, (port, PortSource::Announced))),
    }
}

pub(crate) async fn identify(door: TcpStream, address: OwnedAddress, port: (u16, PortSource), record: &[u8]) -> Result<(Option<String>, Route), RouteFailure> {
    match enter_at(door, address.ip(), record, None, port, Instant::now()).await {
        Ok(route) => {
            let id = route.services.properties.get("UniqueDeviceID").and_then(plist::Value::as_string).map(str::to_owned);
            Ok((id, route))
        }
        Err(error) => {
            tracing::info!(address = %address.ip(), %error, "not let in from anywhere");
            Err(error)
        }
    }
}

/// Calls the phone through its own packet tunnel.
pub(crate) async fn dial_itself(address: Ipv4Addr, port: u16, through: Through, step: &Step) -> Result<TcpStream, RouteFailure> {
    dial(SocketAddr::new(address.into(), port), through).await.map_err(|error| step.device(&error))
}

async fn knock_at(address: Ipv4Addr, port: u16) -> Answer<TcpStream> {
    match dial(SocketAddr::new(address.into(), port), None).await {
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

/// The 6 s budget starts after the first TCP connection and is shared by all remaining steps.
pub(crate) async fn enter_at(
    door: TcpStream, address: Ipv4Addr, record: &[u8], through: Through, control_port: (u16, PortSource), start: Instant,
) -> Result<Route, RouteFailure> {
    let (port, source) = control_port;
    let mut step = Step::at(Stage::PairingCheck, start, port, source);
    match tokio::time::timeout(TIME_TO_ENTER, shake_hands(door, address, record, through, &mut step, start)).await {
        Ok(result) => result,
        Err(_) => Err(step.failed("timeout")),
    }
}

async fn shake_hands(
    door: TcpStream, address: Ipv4Addr, record: &[u8], through: Through, step: &mut Step, start: Instant,
) -> Result<Route, RouteFailure> {
    let mut record = RpPairingFile::from_bytes(record).map_err(|error| step.device(&error))?;
    let first = SockRef::from(&door).try_clone().map_err(|error| step.failed(io_error(&error)))?;
    let mut control = RemotePairingClient::new(RpPairingSocket::new(door), NAME);
    control.attempt_pair_verify().await.map_err(|error| step.device(&error))?;
    control.validate_pairing(&mut record).await.map_err(|error| step.device(&error))?;
    step.stage = Stage::Listener;
    let port = request_listener(&mut control, step).await?;
    *step = Step::at(Stage::SecondTcp, start, port, PortSource::ListenerReply);
    let pipe = dial_itself(address, port, through, step).await?;
    let lines = Lines([first, SockRef::from(&pipe).try_clone().map_err(|error| step.failed(io_error(&error)))?]);
    step.stage = Stage::Tls;
    let (mut tunnel, directory) = secure(pipe, control.encryption_key(), step).await?;
    *step = Step::at(Stage::ServiceDirectory, start, directory, PortSource::TunnelReply);
    let services = read_directory(tunnel.connect(directory), step).await.map_err(|mut failure| {
        if let Some(error) = transport_error(&tunnel) { failure.error = error }
        failure
    })?;
    // iOS hangs up on a heartbeat here. TCP keepalive tells when the tunnel has gone.
    Ok(Route { tunnel, services, directory, kind: Kind::Anywhere, pulse: None, held: Some(Arc::new((control, lines))) })
}

async fn request_listener(control: &mut Control, step: &Step) -> Result<u16, RouteFailure> {
    control.create_tcp_listener().await.map_err(|error| step.device(&error))
}

async fn secure(pipe: TcpStream, key: &[u8], step: &Step) -> Result<(AdapterHandle, u16), RouteFailure> {
    let pipe = connect_tls_psk_tunnel_native(pipe, key).await.map_err(|error| step.device(&error))?;
    let place = |text: &str| text.parse::<IpAddr>().map_err(|error| step.device(&IdeviceError::UnexpectedResponse(format!("address in the tunnel: {error}"))));
    let (ours, theirs) = (place(&pipe.info.client_address)?, place(&pipe.info.server_address)?);
    let (mtu, directory) = (usize::from(pipe.info.mtu), pipe.info.server_rsd_port);
    let mut adapter = Adapter::new(Box::new(pipe.into_inner()), ours, theirs);
    adapter.set_mss(mtu.min(8192) - 60);
    Ok((adapter.to_async_handle(), directory))
}

async fn read_directory<S: ReadWrite>(stream: impl Future<Output = std::io::Result<S>>, step: &Step) -> Result<RsdHandshake, RouteFailure> {
    let stream = stream.await.map_err(|error| step.failed(io_error(&error)))?;
    RsdHandshake::new(stream).await.map_err(|error| step.device(&error))
}

/// The adapter exposes the original socket error only in its close reason.
pub(crate) fn transport_error(tunnel: &AdapterHandle) -> Option<String> {
    let reason = tunnel.closed().now_or_never()?;
    if let Some((_, rest)) = reason.split_once(", code Some(") {
        let (number, _) = rest.split_once("): ")?;
        return Some(io_error(&std::io::Error::from_raw_os_error(number.parse().ok()?)));
    }
    match reason.split_once(", code None: ")?.0 {
        kind @ ("UnexpectedEof" | "InvalidData" | "ConnectionReset" | "BrokenPipe") => Some(kind.to_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use serde_json::json;

    #[test]
    fn only_addresses_of_the_private_network_are_believed() {
        let private = |text: &str| is_private(text.parse().expect("an address"));
        assert!(private("100.64.10.20") && private("100.64.0.1") && private("100.127.255.254"));
        assert!(!private("100.63.0.1") && !private("100.128.0.1") && !private("192.168.1.2") && !private("10.7.0.1"));
    }

    #[test]
    fn only_a_device_of_the_same_person_is_the_owners() {
        let own = serde_json::json!({ "Self": { "UserID": 7 } });
        let other = |id: u64, tags: &[&str]| serde_json::json!({ "Node": { "Tags": tags }, "UserProfile": { "ID": id } });
        assert!(is_same_owner(&own, &other(7, &[])));
        assert!(!is_same_owner(&own, &other(8, &[])) && !is_same_owner(&own, &other(7, &["tag:server"])));
        assert!(!is_same_owner(&serde_json::json!({}), &serde_json::json!({})));
    }

    #[tokio::test]
    async fn a_silent_address_is_followed_by_candidates_until_the_phone_answers() {
        let known = Ipv4Addr::new(100, 64, 0, 1);
        let wrong_phone = Ipv4Addr::new(100, 64, 0, 2);
        let right_phone = Ipv4Addr::new(100, 64, 0, 3);
        let status = json!({
            "Self": {"UserID": 7},
            "Peer": {
                "known": {"UserID": 7, "Online": false, "OS": "iOS", "TailscaleIPs": [known]},
                "tablet": {"UserID": 7, "Online": true, "OS": "ios", "TailscaleIPs": [wrong_phone]},
                "new": {"UserID": 7, "Online": true, "OS": "iOS", "TailscaleIPs": [right_phone, "fd7a:115c:a1e0::3"]},
                "stranger": {"UserID": 11, "Online": true, "OS": "iOS", "TailscaleIPs": ["100.64.0.4"]},
                "tagged": {"UserID": 7, "Online": true, "OS": "iOS", "Tags": ["tag:lab"], "TailscaleIPs": ["100.64.0.5"]},
                "offline": {"UserID": 7, "Online": false, "OS": "iOS", "TailscaleIPs": ["100.64.0.6"]},
                "mac": {"UserID": 7, "Online": true, "OS": "macOS", "TailscaleIPs": ["100.64.0.7"]},
                "not_tailscale": {"UserID": 7, "Online": true, "OS": "iOS", "TailscaleIPs": ["192.168.0.1"]}
            }
        });
        let phones = phones_in_status(&status, known);
        let tried = RefCell::new(Vec::new());
        let probe = async |address: OwnedAddress| {
            tried.borrow_mut().push(address.ip());
            match address.ip() {
                ip if ip == wrong_phone => Some((Some("OTHER-UDID".into()), ())),
                ip if ip == right_phone => Some((Some("RIGHT-UDID".into()), ())),
                _ => None,
            }
        };
        assert_eq!(phones.others, [OwnedAddress(wrong_phone), OwnedAddress(right_phone)]);
        let found = find_phone(phones.known.into_iter().chain(phones.others), "right-udid", probe).await;
        assert_eq!(found, Some((OwnedAddress(right_phone), ())));
        assert_eq!(tried.into_inner(), [known, wrong_phone, right_phone]);

        for forbidden in ["100.64.0.4", "100.64.0.5", "192.168.0.1"] {
            let phones = phones_in_status(&status, forbidden.parse().expect("an address"));
            assert_eq!(phones.known, None);
        }
    }

    #[tokio::test]
    async fn nobody_is_tried_if_there_are_no_online_owned_phones_and_no_known_peer() {
        assert!(!is_phone(None, "phone"));
    }

    #[test]
    fn a_line_that_was_reset_does_not_keep_the_other_one_knocking() {
        let line = || {
            let door = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bound");
            let here = std::net::TcpStream::connect(door.local_addr().expect("bound")).expect("connected");
            (Socket::from(here), Socket::from(door.accept().expect("accepted").0))
        };
        let ((reset, gone), (open, _phone)) = (line(), line());
        gone.set_linger(Some(Duration::ZERO)).expect("set");
        drop(gone);
        assert!(std::io::Read::read(&mut &reset, &mut [0]).is_err(), "it was not reset");
        let lines = Lines([reset, open]);
        let every = || lines.0[1].tcp_keepalive_time().expect("told");
        assert!(lines.fall_silent().is_err());
        assert_eq!(every(), BETWEEN_KNOCKS_AT_REST);
        assert!(lines.wake().is_err());
        assert_eq!(every(), BETWEEN_KNOCKS);
    }
}
