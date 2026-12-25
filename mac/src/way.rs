//! The way to the phone: the cable if there is one, else the way that works from anywhere (`crate::remote`), else the
//! network the Mac and the phone share.
//!
//! macOS lists phones on the Wi-Fi only if it recognises their hardware address, and an iPhone that keeps its address
//! private is not recognised. So this looks for what iPhones announce to Macs and lets the pairing decide: a phone that
//! was never paired with this Mac refuses it.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

use astro_dnssd::{ServiceBrowserBuilder, ServiceEventType};
use idevice::core_device_proxy::CoreDeviceProxy;
use idevice::heartbeat::HeartbeatClient;
use idevice::lockdown::LockdownClient;
use idevice::provider::{IdeviceProvider, TcpProvider, UsbmuxdProvider};
use idevice::rsd::RsdHandshake;
use idevice::tcp::handle::AdapterHandle;
use idevice::usbmuxd::{Connection, UsbmuxdAddr, UsbmuxdConnection};
use idevice::{IdeviceError, IdeviceService};
use tokio::task::JoinHandle;
use tracing::info;

use crate::remote::{self, Control};

const LABEL: &str = "freefall";
const ANNOUNCED: &str = "_apple-mobdev2._tcp";
const TIME_TO_LOOK: Duration = Duration::from_millis(1500);
/// Once one phone was found, the others in the network follow at once or not at all.
const TIME_FOR_MORE: Duration = Duration::from_millis(100);
const TIME_TO_RESOLVE: Duration = Duration::from_secs(1);
/// A phone that has gone does not refuse, it keeps silent.
const TIME_TO_ANSWER: Duration = Duration::from_secs(3);

#[derive(Debug, thiserror::Error)]
pub enum WayError {
    #[error("the iPhone is neither on a cable nor on this network (others there: {others:?})")]
    NotFound { others: Vec<String> },
    #[error("this Mac's {service} does not answer: {source}")]
    Mac { service: &'static str, source: IdeviceError },
    #[error("cannot look for phones on the network: {0}")]
    Browse(String),
    #[error("the phone's {service} does not answer: {source}")]
    Phone { service: &'static str, source: IdeviceError },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Cable,
    /// The network both are in at home.
    Network,
    Anywhere,
}

/// An open way to the phone.
pub struct Route {
    /// Leads to all of the phone's developer services.
    pub tunnel: AdapterHandle,
    pub services: RsdHandshake,
    pub kind: Kind,
    /// Beats in the network at home only; the others show by themselves that the phone has gone.
    pub pulse: Option<Pulse>,
    /// Only held.
    pub control: Option<Control>,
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
    pub record: Vec<u8>,
}

/// Remembers where the phone was, because asking there first is the quickest way back to it.
pub struct Way {
    udid: String,
    last: Option<IpAddr>,
    anywhere: Option<Anywhere>,
    /// When the phone's screen reader was started anew for us.
    reader_began: Option<Instant>,
}

/// iOS starts a service that was ended again at once, but not twice within ten seconds.
const BETWEEN_READERS: Duration = Duration::from_secs(11);

impl Way {
    pub fn new(udid: &str, anywhere: Option<Anywhere>) -> Self {
        Self { udid: udid.to_owned(), last: None, anywhere, reader_began: None }
    }

    /// Whether the phone's screen reader may be ended now without having to wait for the next one. It counts as done.
    pub fn may_renew_reader(&mut self) -> bool {
        let is_rested = self.reader_began.is_none_or(|began| began.elapsed() > BETWEEN_READERS);
        if is_rested {
            self.reader_began = Some(Instant::now());
        }
        is_rested
    }

    pub async fn open(&mut self) -> Result<Route, WayError> {
        let mut usb = UsbmuxdConnection::default().await.map_err(on_mac("cable service"))?;
        if let Some(cable) = cable(&mut usb, &self.udid).await? {
            let proxy = CoreDeviceProxy::connect(&cable).await.map_err(on_phone("tunnel"))?;
            return through(proxy, Kind::Cable, None).await.map_err(on_phone("tunnel"));
        }
        // before the network at home, because it goes on where that one ends
        if let Some(Anywhere { address, record }) = &self.anywhere {
            match remote::open(*address, record).await {
                Ok(Some(route)) => return Ok(route),
                Ok(None) => {}
                Err(error) => info!(%error, "no way from anywhere"),
            }
        }
        let door = self.neighbour(&mut usb).await?;
        let entered = tokio::time::timeout(TIME_TO_ANSWER, enter(&door)).await.map_err(|_| IdeviceError::Timeout);
        let (proxy, pulse) = entered.and_then(|entered| entered).map_err(on_phone("tunnel"))?;
        through(proxy, Kind::Network, Some(pulse)).await.map_err(on_phone("tunnel"))
    }

    /// The phone on a cable or in this network, as lockdown knows it.
    pub async fn door(&mut self) -> Result<(Door, Kind), WayError> {
        let mut usb = UsbmuxdConnection::default().await.map_err(on_mac("cable service"))?;
        if let Some(cable) = cable(&mut usb, &self.udid).await? {
            return Ok((Box::new(cable), Kind::Cable));
        }
        Ok((Box::new(self.neighbour(&mut usb).await?), Kind::Network))
    }

    /// Finds the phone in this network. Another one refuses the pairing.
    async fn neighbour(&mut self, usb: &mut UsbmuxdConnection) -> Result<TcpProvider, WayError> {
        let pairing_file = usb.get_pair_record(&self.udid).await.map_err(on_mac("pairing"))?;
        let knock = async |addr: IpAddr| {
            let door = TcpProvider { addr, scope_id: None, pairing_file: pairing_file.clone(), label: LABEL.to_owned() };
            let session = async { LockdownClient::connect(&door).await?.start_session(&door.pairing_file).await };
            tokio::time::timeout(TIME_TO_ANSWER, session).await.map_err(|_| "silent".to_owned())?.map_err(|error| format!("{error:?}"))?;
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

async fn through(proxy: CoreDeviceProxy, kind: Kind, pulse: Option<Pulse>) -> Result<Route, IdeviceError> {
    let directory = proxy.tunnel_info().server_rsd_port;
    let mut tunnel = proxy.create_software_tunnel()?.to_async_handle();
    let services = RsdHandshake::new(tunnel.connect(directory).await?).await?;
    Ok(Route { tunnel, services, kind, pulse, control: None })
}

fn on_mac(service: &'static str) -> impl Fn(IdeviceError) -> WayError {
    move |source| WayError::Mac { service, source }
}

fn on_phone(service: &'static str) -> impl Fn(IdeviceError) -> WayError {
    move |source| WayError::Phone { service, source }
}

async fn cable(usb: &mut UsbmuxdConnection, udid: &str) -> Result<Option<UsbmuxdProvider>, WayError> {
    let devices = usb.get_devices().await.map_err(on_mac("cable service"))?;
    let ours = devices.into_iter().find(|device| device.udid == udid && device.connection_type == Connection::Usb);
    Ok(ours.map(|device| device.to_provider(UsbmuxdAddr::default(), LABEL)))
}

/// The heartbeat has to be there before the tunnel, or iOS closes the tunnel at once.
async fn enter(door: &TcpProvider) -> Result<(CoreDeviceProxy, Pulse), IdeviceError> {
    let mut lockdown = LockdownClient::connect(door).await?;
    let is_legacy = lockdown.start_session(&door.pairing_file).await?;
    let mut service = async |name: std::borrow::Cow<'static, str>| {
        let (port, is_encrypted) = lockdown.start_service(name).await?;
        let mut stream = door.connect(port).await?;
        if is_encrypted {
            stream.start_session(&door.pairing_file, is_legacy).await?;
        }
        Ok::<_, IdeviceError>(stream)
    };
    let pulse = Pulse::start(HeartbeatClient::new(service(HeartbeatClient::service_name()).await?));
    let tunnel = CoreDeviceProxy::new(service(CoreDeviceProxy::service_name()).await?).await?;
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
