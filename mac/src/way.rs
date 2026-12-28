//! The way to the phone: the cable if there is one, else the way that works from anywhere (`crate::remote`), else the
//! network the Mac and the phone share.
//!
//! macOS lists phones on the Wi-Fi only if it recognises their hardware address, and an iPhone that keeps its address
//! private is not recognised. So this looks for what iPhones announce to Macs and lets the pairing decide, on both sides
//! (`crate::neighbour`).

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use astro_dnssd::{ServiceBrowserBuilder, ServiceEventType};
use idevice::core_device_proxy::CoreDeviceProxy;
use idevice::heartbeat::HeartbeatClient;
use idevice::lockdown::LockdownClient;
use idevice::provider::{IdeviceProvider, UsbmuxdProvider};
use idevice::rsd::RsdHandshake;
use idevice::tcp::handle::AdapterHandle;
use idevice::usbmuxd::{Connection, UsbmuxdAddr, UsbmuxdConnection};
use idevice::{IdeviceError, IdeviceService};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tracing::info;

use crate::neighbour::Neighbour;
use crate::remote::{self, Answer, Calls, Control, Lines, OwnedAddress, OwnerPhones};
use crate::store::{self, StoreError};

const LABEL: &str = "freefall";
const ANNOUNCED: &str = "_apple-mobdev2._tcp";
/// The service that says least and costs least, and how long it may take to say it.
const LEAST: &str = "com.apple.mobile.lockdown.remote.trusted";
const SIGN_OF_LIFE: Duration = Duration::from_millis(1500);
const TIME_TO_LOOK: Duration = Duration::from_millis(1500);
/// Once one phone was found, the others in the network follow at once or not at all.
const TIME_FOR_MORE: Duration = Duration::from_millis(100);
const TIME_TO_RESOLVE: Duration = Duration::from_secs(1);
/// A phone that has gone does not refuse, it keeps silent.
const TIME_TO_ANSWER: Duration = Duration::from_secs(3);
/// How long the way from anywhere is waited for when the phone is just back at home.
const TIME_TO_FOLLOW: Duration = Duration::from_millis(500);
/// How long the phone is called every half second once there is a reason to. A minute of that costs its radio little,
/// hours of it would not.
const EAGER: Duration = Duration::from_secs(60);
/// A phone that dozes may say no, or let the Mac in and drop it, every few minutes all night. A reason to call it that
/// often counts only if the last one that counted is so long ago. The time this Mac sleeps does not count.
const BETWEEN_MINUTES: Duration = Duration::from_secs(600);
/// A phone that is away for longer is called from anywhere only so often: each call wakes its radio, and Tailscale goes on for
/// most of a minute after it. Its owner rings when he wants something, and at home it is found without a call.
const BETWEEN_VAIN_CALLS: Duration = Duration::from_secs(300);
/// Nobody's address (RFC 5737). What this Mac would write there from changes with its network.
const OUTSIDE: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);

#[derive(Debug, thiserror::Error)]
pub enum WayError {
    #[error("the iPhone is neither on a cable nor on this network (others there: {others:?})")]
    NotFound { others: Vec<String> },
    #[error("connect the iPhone with a cable once, to introduce this Mac to it")]
    NoCable,
    #[error("this Mac's {service} does not answer: {source}")]
    Mac { service: &'static str, source: IdeviceError },
    #[error("cannot look for phones on the network: {0}")]
    Browse(String),
    #[error("the phone's {service} does not answer: {source}")]
    Phone { service: &'static str, source: IdeviceError },
    #[error("cannot remember the phone's new address: {0}")]
    Address(#[from] StoreError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Cable,
    /// The network both are in at home.
    Network,
    Anywhere,
}

/// An open way to the phone. All copies of it lead there over the same connections, which stay open as long as one of them is left.
#[derive(Clone)]
pub struct Route {
    /// Leads to all of the phone's developer services.
    pub tunnel: AdapterHandle,
    pub services: RsdHandshake,
    /// Where the phone tells which services it has.
    pub directory: u16,
    pub kind: Kind,
    /// Beats in the network at home only; the others show by themselves that the phone has gone.
    pub pulse: Option<Arc<Pulse>>,
    /// Of the way from anywhere.
    pub held: Option<Arc<(Control, Lines)>>,
}

impl Route {
    /// Whether it stays open when nothing goes over it. At home iOS closes it to a Mac that does not answer its heartbeat, and
    /// over a cable the phone is being charged.
    pub fn lasts(&self) -> bool {
        self.held.is_some()
    }

    pub fn is_gone(&self) -> bool {
        self.tunnel.is_closed()
    }

    /// Returns when it is, and why.
    pub async fn gone(&self) -> String {
        self.tunnel.closed().await
    }

    /// Whether anybody at its other end still answers. A phone without a network does not close it.
    pub async fn answers(&self) -> bool {
        let Some(service) = self.services.services.get(LEAST) else { return false };
        let mut tunnel = self.tunnel.clone();
        tokio::time::timeout(SIGN_OF_LIFE, tunnel.connect(service.port)).await.is_ok_and(|stream| stream.is_ok())
    }

    /// Asks again which services there are. The library names itself every time by the same number, or iOS 27.2 would close all of them.
    pub async fn read_services(&mut self) -> Result<(), IdeviceError> {
        self.services = RsdHandshake::new(self.tunnel.connect(self.directory).await?).await?;
        Ok(())
    }

    /// From now on nothing goes over it by itself.
    pub fn fall_silent(&self) -> std::io::Result<()> {
        self.held.as_ref().map_or(Ok(()), |held| held.1.fall_silent())
    }

    pub fn wake(&self) -> std::io::Result<()> {
        self.held.as_ref().map_or(Ok(()), |held| held.1.wake())
    }
}

/// Over a network iOS closes everything it opened for a Mac that does not answer its heartbeat. In return the beat tells
/// that the phone has gone or fallen asleep, which a silent network does not.
pub struct Pulse {
    beating: JoinHandle<()>,
}

/// What may be added to the time until the next beat before the phone counts as gone.
const LATE_BEAT: Duration = Duration::from_secs(5);

impl Pulse {
    fn start(mut heart: HeartbeatClient) -> Self {
        let beating = tokio::spawn(async move {
            let mut next = LATE_BEAT.as_secs();
            let end = loop {
                match heart.get_marco(next).await {
                    Ok(interval) => next = interval + LATE_BEAT.as_secs(),
                    Err(error) => break error,
                }
                if let Err(error) = heart.send_polo().await {
                    break error;
                }
            };
            info!(%end, "the phone's heart stopped");
        });
        Self { beating }
    }

    pub fn is_beating(&self) -> bool {
        !self.beating.is_finished()
    }
}

impl Drop for Pulse {
    fn drop(&mut self) {
        self.beating.abort();
    }
}

/// What a paired Mac may ask of the phone directly.
pub type Door = Box<dyn IdeviceProvider>;

/// What the way from anywhere needs: the phone's address in a private network and the key it knows this Mac by.
#[derive(Clone)]
pub struct Anywhere {
    pub address: Ipv4Addr,
    /// Where iOS last let the app in. An older app told none.
    pub port: Option<u16>,
    pub record: Vec<u8>,
}

/// The port to keep when the app tells where the phone is, if anything of it is new. `None`: nothing to keep.
pub fn told(known: Option<&Anywhere>, address: Ipv4Addr, port: Option<u16>) -> Option<Option<u16>> {
    // those below belong to the system's own services; and who says none has not been let in yet, which makes the last one no worse
    let port = port.filter(|port| *port >= 1024).or(known.and_then(|known| known.port));
    let is_new = known.is_none_or(|known| (known.address, known.port) != (address, port));
    (is_new && remote::is_private(address)).then_some(port)
}

/// This Mac's addresses, towards the phone and towards everything else.
type Place = [Option<IpAddr>; 2];

/// Whether the phone may be back at any moment. Three things speak for it: that its loss was just noticed, that this Mac
/// is somewhere else, and that a phone that was silent says no.
///
/// It begins when the Mac notices, not when the phone goes. Through Tailscale a phone nobody talks to counts as lost only
/// after the patience of `crate::remote`, about ten minutes, unless it closes the way itself or, when it is back, says at
/// the next knock that it has forgotten it. Whoever stays away for longer than a minute after that is found no sooner for
/// this.
#[derive(Debug, Clone, Copy)]
struct Hope {
    /// Whether the last search was in vain.
    is_missing: bool,
    place: Place,
    /// When a reason counted last.
    began: Option<Instant>,
    /// When the phone said no last.
    refused: Option<Instant>,
    /// When it was called from anywhere last.
    called: Option<Instant>,
}

impl Hope {
    const NONE: Self = Self { is_missing: false, place: [None, None], began: None, refused: None, called: None };

    fn is_fresh(self, now: Instant) -> bool {
        self.began.is_some_and(|began| now.duration_since(began) < EAGER)
    }

    /// The one brake on all reasons.
    fn with_reason(self, now: Instant) -> Self {
        Self { began: if is_long_ago(self.began, now) { Some(now) } else { self.began }, ..self }
    }

    /// A phone on mobile data says no for hours. Only the first no is news.
    fn refused(self, now: Instant) -> Self {
        Self { refused: Some(now), ..if is_long_ago(self.refused, now) { self.with_reason(now) } else { self } }
    }

    fn may_call(self, now: Instant) -> bool {
        !self.is_missing || self.is_fresh(now) || self.called.is_none_or(|last| now.duration_since(last) >= BETWEEN_VAIN_CALLS)
    }

    /// Its owner has the phone in the hand and waits, which is a reason every time.
    fn rung(self, now: Instant) -> Self {
        Self { began: Some(now), ..self }
    }

    /// Before a search: whoever was not missing was lost just now, and a Mac that is somewhere else may meet the phone there.
    fn searching(self, place: Place, now: Instant) -> Self {
        let has_reason = !self.is_missing || place != self.place;
        Self { place, ..if has_reason { self.with_reason(now) } else { self } }
    }
}

fn is_long_ago(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|last| now.duration_since(last) >= BETWEEN_MINUTES)
}

/// Remembers where the phone was, because asking there first is the quickest way back to it.
pub struct Way {
    udid: String,
    last: Option<IpAddr>,
    anywhere: Option<Anywhere>,
    owned: Option<OwnedAddress>,
    /// Whether the phone, at the address its app has told, said that it does not know this Mac. Shared with whoever talks to the app while
    /// this looks for the phone.
    is_unknown: Arc<AtomicBool>,
    /// Whether Tailscale said nothing the last time. The phone is looked for every two seconds, and once is enough for the log.
    is_blind: bool,
    /// How it was reached the last time.
    came_by: Option<Kind>,
    hope: Hope,
    /// When the phone's screen reader was started anew for us.
    reader_began: Option<Instant>,
    /// How often iOS built trees of the screen although nothing should have made it.
    disturbances: usize,
}

/// iOS starts a service that was ended again at once, but not twice within ten seconds.
const BETWEEN_READERS: Duration = Duration::from_secs(11);
const MOST_DISTURBANCES: usize = 3;

impl Way {
    pub fn new(udid: &str, anywhere: Option<Anywhere>) -> Self {
        Self { udid: udid.to_owned(), last: None, anywhere, owned: None, is_unknown: Arc::default(), is_blind: false, came_by: None, hope: Hope::NONE, reader_began: None, disturbances: 0 }
    }

    /// Whether the phone's screen reader may be ended now without having to wait for the next one. It counts as done.
    pub fn may_renew_reader(&mut self) -> bool {
        let is_rested = self.reader_began.is_none_or(|began| began.elapsed() > BETWEEN_READERS);
        if is_rested {
            self.reader_began = Some(Instant::now());
        }
        is_rested
    }

    /// Whether the reader is so new that iOS would let whoever ends it wait for the next one.
    pub fn has_young_reader(&self) -> bool {
        self.reader_began.is_some_and(|began| began.elapsed() <= BETWEEN_READERS)
    }

    /// Somebody else has just had it started anew.
    pub fn spare_reader(&mut self) {
        self.reader_began = Some(Instant::now());
    }

    /// The same where that is to keep iOS from building trees of the screen. A later iOS may not mind the two sessions any more,
    /// so this gives up soon.
    pub fn may_quieten(&mut self) -> bool {
        let may = self.disturbances < MOST_DISTURBANCES && self.may_renew_reader();
        self.disturbances += usize::from(may);
        may
    }

    /// The phone told a new address, or the first one, by which it is reached from anywhere.
    pub fn moves(&mut self, anywhere: Option<Anywhere>) {
        if self.address() != anywhere.as_ref().map(|there| there.address) {
            self.owned = None;
        }
        self.anywhere = anywhere;
    }

    /// Whether the phone has forgotten this Mac, so that nobody gets to it from outside.
    pub fn is_unknown(&self) -> bool {
        self.is_unknown.load(Ordering::Relaxed)
    }

    /// One that stands here while the other looks for the phone, and hears of it when that finds out that this Mac is unknown.
    pub fn in_place_of(other: &Self, anywhere: Option<Anywhere>) -> Self {
        Self { is_unknown: other.is_unknown.clone(), reader_began: other.reader_began, ..Self::new(&other.udid, anywhere) }
    }

    /// The phone rang.
    pub fn hurry(&mut self) {
        self.hope = self.hope.rung(Instant::now());
    }

    /// Where the phone is reached from anywhere.
    pub fn address(&self) -> Option<Ipv4Addr> {
        self.anywhere.as_ref().map(|anywhere| anywhere.address)
    }

    /// Whether the last search was in vain, but the next may not be.
    pub fn is_hopeful(&self) -> bool {
        self.hope.is_missing && self.hope.is_fresh(Instant::now())
    }

    /// Looks for the phone once, everywhere.
    pub async fn open(&mut self) -> Result<Route, WayError> {
        let towards = self.anywhere.as_ref().map_or(OUTSIDE, |anywhere| anywhere.address);
        let place = [remote::own_address(towards).await, remote::own_address(OUTSIDE).await];
        if place[0] != self.hope.place[0] {
            self.owned = None;
        }
        self.hope = self.hope.searching(place, Instant::now());
        let route = self.search().await;
        self.hope.is_missing = route.is_err();
        self.came_by = route.as_ref().map_or(self.came_by, |route| Some(route.kind));
        route
    }

    async fn search(&mut self) -> Result<Route, WayError> {
        let mut usb = UsbmuxdConnection::default().await.map_err(on_mac("cable service"))?;
        if let Some(cable) = cable(&mut usb, &self.udid).await? {
            let proxy = CoreDeviceProxy::connect(&cable).await.map_err(on_phone("tunnel"))?;
            return through(proxy, Kind::Cable, None).await.map_err(on_phone("tunnel"));
        }
        if self.is_unknown() {
            // the owner may have introduced this Mac anew
            self.anywhere = store::anywhere(&self.udid)?;
        }
        let found = match self.anywhere.clone() {
            Some(there) if self.hope.may_call(Instant::now()) => self.search_anywhere(there, &mut usb).await?,
            _ => Found::AtHome(self.neighbour(&mut usb).await?),
        };
        let door = match found {
            Found::Anywhere(route) => return Ok(route),
            Found::AtHome(door) => door,
        };
        let entered = tokio::time::timeout(TIME_TO_ANSWER, enter(&door)).await.map_err(|_| IdeviceError::Timeout);
        let (proxy, pulse) = entered.and_then(|entered| entered).map_err(on_phone("tunnel"))?;
        through(proxy, Kind::Network, Some(Arc::new(pulse))).await.map_err(on_phone("tunnel"))
    }

    /// Without Tailscale's word nobody is called anywhere: this library does not check who answers.
    async fn owner_phones(&mut self, known: Ipv4Addr) -> OwnerPhones {
        let found = remote::owner_phones(known).await;
        let was_blind = std::mem::replace(&mut self.is_blind, found.is_err());
        found.unwrap_or_else(|error| {
            if !was_blind {
                tracing::warn!(%error, "cannot look up the owner's phones in Tailscale");
            }
            OwnerPhones::default()
        })
    }

    async fn search_anywhere(&mut self, there: Anywhere, usb: &mut UsbmuxdConnection) -> Result<Found<Route, Neighbour>, WayError> {
        let status = match self.owned {
            Some(_) => None,
            None => Some(self.owner_phones(there.address).await),
        };
        let known = self.owned.or_else(|| status.as_ref().and_then(|status| status.known));
        let mut home = None;
        if let Some(known) = known {
            let goes_on = self.came_by == Some(Kind::Anywhere);
            let (hope, found) = answer(self.hope, goes_on, || remote::call(known, there.port), self.neighbour(usb)).await;
            self.hope = hope;
            self.owned = None;
            match found {
                Ok(Found::Anywhere((stream, port))) => match remote::identify(stream, known, port, &there.record).await {
                    Ok((id, route)) if remote::is_phone(id.as_deref(), &self.udid) => {
                        self.owned = Some(known);
                        self.is_unknown.store(false, Ordering::Relaxed);
                        return Ok(Found::Anywhere(route));
                    }
                    Ok(_) => {}
                    // one that is only out of reach later has not learned to know it in between
                    Err(failure) => drop(self.is_unknown.fetch_or(failure.is_unknown(), Ordering::Relaxed)),
                },
                Ok(Found::AtHome(door)) => home = Some(Ok(door)),
                Err(error) => home = Some(Err(error)),
            }
        } else {
            self.hope.called = Some(Instant::now());
        }
        let status = match status {
            Some(status) => status,
            None => self.owner_phones(there.address).await,
        };
        let probe = async |address| match remote::call(address, there.port).await {
            Answer::Open((stream, port)) => remote::identify(stream, address, port, &there.record).await.ok(),
            _ => None,
        };
        if let Some((address, route)) = remote::find_phone(status.others, &self.udid, probe).await {
            store::keep_place(address.ip(), there.port)?;
            self.anywhere = Some(Anywhere { address: address.ip(), ..there });
            self.owned = Some(address);
            self.is_unknown.store(false, Ordering::Relaxed);
            info!("the phone's new address is saved");
            return Ok(Found::Anywhere(route));
        }
        match home {
            Some(home) => home.map(Found::AtHome),
            None => self.neighbour(usb).await.map(Found::AtHome),
        }
    }

    /// Finds the phone in this network. Another one refuses the pairing, and whoever only pretends to be it is refused.
    async fn neighbour(&mut self, usb: &mut UsbmuxdConnection) -> Result<Neighbour, WayError> {
        let pairing_file = usb.get_pair_record(&self.udid).await.map_err(on_mac("pairing"))?;
        let knock = async |addr: IpAddr| {
            let door = Neighbour::new(addr, &pairing_file).map_err(|error| format!("{error:?}"))?;
            tokio::time::timeout(TIME_TO_ANSWER, door.session()).await.map_err(|_| "silent".to_owned())?.map_err(|error| format!("{error:?}"))?;
            Ok::<_, String>(door)
        };
        if let Some(address) = self.last
            && let Ok(door) = knock(address).await
        {
            return Ok(door);
        }
        let mut others = Vec::new();
        for address in neighbours().await? {
            match knock(address).await {
                Ok(door) => {
                    self.last = Some(address);
                    return Ok(door);
                }
                Err(why) => others.push(why),
            }
        }
        Err(WayError::NotFound { others })
    }
}

/// Where the phone answered.
#[derive(Debug, PartialEq, Eq)]
enum Found<S, D> {
    Anywhere(S),
    AtHome(D),
}

/// Asks from anywhere before the network at home, because that way goes on where the network ends. Whoever called in vain
/// has hung up when this returns. `goes_on` tells that the phone was reached from anywhere the last time.
async fn answer<S: Debug, D, E, F: Future<Output = Answer<S>>>(
    hope: Hope,
    goes_on: bool,
    call: impl Fn() -> F,
    home: impl Future<Output = Result<D, E>>,
) -> (Hope, Result<Found<S, D>, E>) {
    let mut calls = Calls::new(&call);
    let now = Instant::now();
    let may_call = hope.may_call(now);
    let hope = if may_call { Hope { called: Some(now), ..hope } } else { hope };
    let first = if hope.is_fresh(now) { calls.next().await } else if may_call { call().await } else { Answer::Spared };
    let hope = if matches!(first, Answer::Refused) { hope.refused(Instant::now()) } else { hope };
    if let Answer::Open(stream) = first {
        return (hope, Ok(Found::Anywhere(stream)));
    }
    if !hope.is_missing {
        info!(answer = ?first, "the known address did not open");
    }
    let found = if hope.is_fresh(Instant::now()) { first_of(&mut calls, home).await } else { home.await.map(Found::AtHome) };
    // whoever has just come home can be reached from anywhere a moment later, and that way does not end at the door
    let is_followed = hope.is_missing && goes_on && !matches!(first, Answer::NoWay(_));
    match found {
        Ok(Found::AtHome(door)) if is_followed => {
            let followed = tokio::time::timeout(TIME_TO_FOLLOW, calls.until_open()).await;
            (hope, Ok(followed.map_or(Found::AtHome(door), Found::Anywhere)))
        }
        found => (hope, found),
    }
}

/// Goes on calling from anywhere while the network at home is searched, so that a phone that comes back does not wait for
/// the end of the search.
async fn first_of<S, D, E, F: Future<Output = Answer<S>>>(
    calls: &mut Calls<impl FnMut() -> F, F>,
    home: impl Future<Output = Result<D, E>>,
) -> Result<Found<S, D>, E> {
    tokio::select! {
        biased;
        stream = calls.until_open() => Ok(Found::Anywhere(stream)),
        door = home => door.map(Found::AtHome),
    }
}

async fn through(proxy: CoreDeviceProxy, kind: Kind, pulse: Option<Arc<Pulse>>) -> Result<Route, IdeviceError> {
    let directory = proxy.tunnel_info().server_rsd_port;
    let mut tunnel = proxy.create_software_tunnel()?.to_async_handle();
    let services = RsdHandshake::new(tunnel.connect(directory).await?).await?;
    Ok(Route { tunnel, services, directory, kind, pulse, held: None })
}

fn on_mac(service: &'static str) -> impl Fn(IdeviceError) -> WayError {
    move |source| WayError::Mac { service, source }
}

fn on_phone(service: &'static str) -> impl Fn(IdeviceError) -> WayError {
    move |source| WayError::Phone { service, source }
}

/// The phone on a cable, where nobody else can answer. Only there this Mac is introduced to it.
pub async fn on_cable(udid: &str) -> Result<Door, WayError> {
    let mut usb = UsbmuxdConnection::default().await.map_err(on_mac("cable service"))?;
    let cable = cable(&mut usb, udid).await?.ok_or(WayError::NoCable)?;
    Ok(Box::new(cable))
}

async fn cable(usb: &mut UsbmuxdConnection, udid: &str) -> Result<Option<UsbmuxdProvider>, WayError> {
    let devices = usb.get_devices().await.map_err(on_mac("cable service"))?;
    let ours = devices.into_iter().find(|device| device.udid == udid && device.connection_type == Connection::Usb);
    Ok(ours.map(|device| device.to_provider(UsbmuxdAddr::default(), LABEL)))
}

/// The heartbeat has to be there before the tunnel, or iOS closes the tunnel at once.
async fn enter(door: &Neighbour) -> Result<(CoreDeviceProxy, Pulse), IdeviceError> {
    let mut session = door.session().await?;
    let pulse = Pulse::start(HeartbeatClient::new(session.service(&HeartbeatClient::service_name()).await?));
    let tunnel = CoreDeviceProxy::new(session.service(&CoreDeviceProxy::service_name()).await?).await?;
    Ok((tunnel, pulse))
}

/// Addresses of the iPhones that announce themselves to Macs on this network.
async fn neighbours() -> Result<Vec<IpAddr>, WayError> {
    tokio::task::spawn_blocking(|| {
        let failed = |error: &dyn std::fmt::Display| WayError::Browse(error.to_string());
        let browser = ServiceBrowserBuilder::new(ANNOUNCED).browse().map_err(|error| failed(&error))?;
        let mut until = Instant::now() + TIME_TO_LOOK;
        let mut found = BTreeSet::new();
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            let Ok(service) = browser.recv_timeout(left) else { break };
            if service.event_type == ServiceEventType::Added {
                let addresses = service.resolve_socket_addrs(TIME_TO_RESOLVE).map_err(|error| failed(&error))?;
                // the short address is the one every router passes on
                found.extend(addresses.into_iter().map(|address| address.ip()).filter(IpAddr::is_ipv4));
                until = until.min(Instant::now() + TIME_FOR_MORE);
            }
        }
        Ok(found.into_iter().collect())
    })
    .await
    .map_err(|error| WayError::Browse(error.to_string()))?
}

/// Lets this Mac, and only a Mac the phone is paired with, use the phone without a cable. The same as "Show this iPhone
/// when on Wi-Fi" in the Finder and "Connect via network" in Xcode.
pub async fn allow_network(door: &Door) -> Result<(), WayError> {
    let failed = on_phone("settings service");
    let mut settings = LockdownClient::connect(door.as_ref()).await.map_err(&failed)?;
    settings.start_session(&door.get_pairing_file().await.map_err(&failed)?).await.map_err(&failed)?;
    for permission in ["EnableWifiConnections", "EnableWifiDebugging"] {
        settings.set_value(permission, true.into(), Some("com.apple.mobile.wireless_lockdown")).await.map_err(on_phone("settings service"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const PLACE: Place = [None, None];
    const MINUTE: Duration = Duration::from_secs(60);

    #[tokio::test(start_paused = true)]
    async fn a_reason_to_hurry_counts_once_in_ten_minutes() {
        let start = Instant::now();
        let after = |minutes: u32| start + minutes * MINUTE;
        let missing = Hope { is_missing: true, ..Hope::NONE.searching(PLACE, start) };
        assert!(missing.is_fresh(start + MINUTE / 2) && !missing.is_fresh(after(1)));
        assert!(!missing.searching(PLACE, after(60)).is_fresh(after(60)));

        let lost = |hope: Hope, now| Hope { is_missing: false, ..hope }.searching(hope.place, now);
        let elsewhere = |hope: Hope, now| hope.searching(hope.place.map(|own| own.xor(Some(OUTSIDE.into()))), now);
        let reasons: [fn(Hope, Instant) -> Hope; 3] = [lost, elsewhere, Hope::refused];
        for first in reasons {
            assert!(!first(missing, after(9)).is_fresh(after(9)));
            let hope = first(missing, after(60));
            assert!(hope.is_fresh(after(60)));
            for second in reasons {
                assert!(!second(hope, after(69)).is_fresh(after(69)) && second(hope, after(70)).is_fresh(after(70)));
            }
        }

        // hours of no are one reason, and none against the next
        let refusing = (60..=180).step_by(3).fold(missing, |hope, minute| hope.refused(after(minute)));
        assert_eq!(refusing.began, Some(after(60)));
        assert!(elsewhere(refusing, after(181)).is_fresh(after(181)) && lost(refusing, after(181)).is_fresh(after(181)));
    }

    /// The Mac and the phone itself each had the reader started anew, and he waited 8 s for the second one (2026-12-28).
    #[tokio::test(start_paused = true)]
    async fn a_reader_that_somebody_else_has_just_started_is_not_ended() {
        let (mut mac, mut phone) = (Way::new("", None), Way::new("", None));
        assert!(!mac.has_young_reader() && mac.may_renew_reader());
        assert!(Way::in_place_of(&mac, None).has_young_reader());
        phone.spare_reader();
        assert!(!phone.may_renew_reader());
        tokio::time::advance(Duration::from_secs(12)).await;
        assert!(!mac.has_young_reader() && phone.may_renew_reader());
    }

    #[tokio::test(start_paused = true)]
    async fn a_phone_that_stays_away_is_called_every_five_minutes_until_it_rings() {
        let (start, calls) = (Instant::now(), Cell::new(0));
        let call = async || {
            calls.set(calls.get() + 1);
            Answer::<()>::Refused
        };
        let search = async |hope: Hope| {
            let home = async {
                tokio::time::sleep(TIME_TO_LOOK).await;
                Err::<(), _>("nobody")
            };
            let (hope, _) = answer(hope.searching(PLACE, Instant::now()), true, call, home).await;
            tokio::time::sleep(Duration::from_secs(2)).await;
            Hope { is_missing: true, ..hope }
        };
        let mut hope = Hope::NONE;
        while start.elapsed() < MINUTE {
            hope = search(hope).await;
        }
        // eager for a minute, then once in five of them although the network at home is searched all the time
        calls.set(0);
        while start.elapsed() < 61 * MINUTE {
            hope = search(hope).await;
        }
        assert!((11..=13).contains(&calls.get()), "{}", calls.get());
        // it rang: its owner waits, whatever was tried before
        let rung = hope.rung(Instant::now());
        assert!(rung.is_fresh(Instant::now()) && rung.may_call(Instant::now()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_phone_that_lets_in_and_drops_all_night_is_hurried_one_minute_in_twelve() {
        let (start, calls, mut hope) = (Instant::now(), Cell::new(0), Hope::NONE);
        let is_open = || start.elapsed().as_secs() % 180 < 10;
        let call = async || {
            calls.set(calls.get() + 1);
            if is_open() {
                return Answer::Open(());
            }
            tokio::time::sleep(TIME_TO_LOOK).await;
            Answer::Silent
        };
        while start.elapsed() < 120 * MINUTE {
            let home = async {
                tokio::time::sleep(TIME_TO_LOOK).await;
                Err::<(), _>("nobody")
            };
            let (after, found) = answer(hope.searching(PLACE, Instant::now()), true, call, home).await;
            hope = Hope { is_missing: found.is_err(), ..after };
            while found.is_ok() && is_open() {
                tokio::time::sleep(MINUTE / 60).await;
            }
            tokio::time::sleep(MINUTE / 30).await;
        }
        // once in five seconds, and ten minutes of twice a second
        assert!(calls.get() < 120 * 12 + 10 * 120, "{} calls in two hours", calls.get());
    }

    #[tokio::test(start_paused = true)]
    async fn a_phone_that_comes_back_during_the_search_at_home_is_let_in_at_once() {
        for late in (0..3000).step_by(130).map(Duration::from_millis) {
            let back = Instant::now() + late;
            let mut calls = Calls::new(async || match Instant::now() >= back {
                true => Answer::Open(()),
                false => {
                    tokio::time::sleep(TIME_TO_LOOK).await;
                    Answer::Silent
                }
            });
            // at home it is not found in vain before three seconds are over
            let home = async {
                tokio::time::sleep(TIME_TO_ANSWER).await;
                Err::<(), _>("nobody")
            };
            assert_eq!(first_of(&mut calls, home).await, Ok(Found::Anywhere(())));
            assert!(back.elapsed() <= Duration::from_millis(500), "back after {late:?}, let in {:?} later", back.elapsed());
        }
    }

    #[test]
    fn whoever_stands_in_hears_that_the_mac_is_unknown() {
        let way = Way::new("phone", None);
        let stand_in = Way::in_place_of(&way, None);
        way.is_unknown.store(true, Ordering::Relaxed);
        assert!(stand_in.is_unknown());
    }

    #[test]
    fn what_the_app_tells_of_the_phone_is_kept_when_it_is_new() {
        let (here, there) = (Ipv4Addr::new(100, 64, 0, 42), Ipv4Addr::new(100, 64, 0, 43));
        let known = Anywhere { address: here, port: Some(58104), record: Vec::new() };
        assert_eq!(told(None, here, None), Some(None));
        assert_eq!(told(Some(&known), here, Some(58104)), None, "nothing new");
        assert_eq!(told(Some(&known), here, Some(52282)), Some(Some(52282)));
        assert_eq!(told(Some(&known), here, None), None, "an older app, or one that has not been let in yet");
        assert_eq!(told(Some(&known), there, None), Some(Some(58104)), "the port belongs to the phone and not to its address");
        assert_eq!(told(Some(&known), here, Some(80)), None, "not a port of this kind");
        assert_eq!(told(None, Ipv4Addr::new(192, 168, 1, 5), Some(58104)), None, "nobody vouches for it");
    }
}
