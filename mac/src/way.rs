//! The way to the phone: the cable if there is one, else the network the Mac and the phone share.
//!
//! macOS lists phones on the Wi-Fi only if it recognises their hardware address, and an iPhone that keeps its address
//! private is not recognised. So this looks for what iPhones announce to Macs and lets the pairing decide: a phone that
//! was never paired with this Mac refuses it.

use std::collections::BTreeSet;
use std::net::IpAddr;
use std::time::{Duration, Instant};

use astro_dnssd::{ServiceBrowserBuilder, ServiceEventType};
use idevice::core_device_proxy::CoreDeviceProxy;
use idevice::heartbeat::HeartbeatClient;
use idevice::lockdown::LockdownClient;
use idevice::provider::{IdeviceProvider, TcpProvider, UsbmuxdProvider};
use idevice::usbmuxd::{Connection, UsbmuxdAddr, UsbmuxdConnection};
use idevice::{IdeviceError, IdeviceService};
use tokio::task::JoinHandle;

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

/// An open way to the phone.
pub struct Route {
    /// Holds all of the phone's developer services.
    pub tunnel: CoreDeviceProxy,
    pub door: Door,
    /// Beats on a network only; a cable shows by itself that the phone is there.
    pub pulse: Option<Pulse>,
}

/// Over a network iOS closes everything it opened for a Mac that does not answer its heartbeat. In return the beat tells
/// that the phone has gone or fallen asleep, which a silent network does not.
pub struct Pulse {
    beating: JoinHandle<()>,
}

/// What may be added to the time until the next beat before the phone counts as gone.
const LATE_BEAT: u64 = 5;

impl Pulse {
    fn start(mut heart: HeartbeatClient) -> Self {
        let beating = tokio::spawn(async move {
            let mut next = LATE_BEAT;
            while let Ok(interval) = heart.get_marco(next).await {
                if heart.send_polo().await.is_err() {
                    break;
                }
                next = interval + LATE_BEAT;
            }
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

/// Where the tunnel came in, and the phone's settings can be asked.
pub type Door = Box<dyn IdeviceProvider>;

/// Remembers where the phone was, because asking there first is the quickest way back to it.
#[derive(Debug)]
pub struct Way {
    udid: String,
    last: Option<IpAddr>,
}

impl Way {
    pub fn new(udid: &str) -> Self {
        Self { udid: udid.to_owned(), last: None }
    }

    pub async fn open(&mut self) -> Result<Route, WayError> {
        let mut usb = UsbmuxdConnection::default().await.map_err(on_mac("cable service"))?;
        if let Some(cable) = cable(&mut usb, &self.udid).await? {
            let tunnel = CoreDeviceProxy::connect(&cable).await.map_err(on_phone("tunnel"))?;
            return Ok(Route { tunnel, door: Box::new(cable), pulse: None });
        }
        let pairing_file = usb.get_pair_record(&self.udid).await.map_err(on_mac("pairing"))?;
        let open = async |addr: IpAddr| {
            let door = TcpProvider { addr, scope_id: None, pairing_file: pairing_file.clone(), label: LABEL.to_owned() };
            let opened = tokio::time::timeout(TIME_TO_ANSWER, enter(&door)).await.map_err(|_| "silent".to_owned())?;
            let (tunnel, pulse) = opened.map_err(|error| format!("{error:?}"))?;
            Ok::<Route, String>(Route { tunnel, door: Box::new(door), pulse: Some(pulse) })
        };
        if let Some(address) = self.last
            && let Ok(route) = open(address).await
        {
            return Ok(route);
        }
        let mut others = Vec::new();
        for address in neighbours().await? {
            match open(address).await {
                Ok(route) => {
                    self.last = Some(address);
                    return Ok(route);
                }
                Err(why) => others.push(why),
            }
        }
        Err(WayError::NotFound { others })
    }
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

/// The phone's settings, readable even while it is locked.
pub async fn settings(door: &Door) -> Result<LockdownClient, WayError> {
    let failed = on_phone("settings service");
    let mut settings = LockdownClient::connect(door.as_ref()).await.map_err(&failed)?;
    let pairing = door.get_pairing_file().await.map_err(&failed)?;
    settings.start_session(&pairing).await.map_err(&failed)?;
    Ok(settings)
}

/// Lets this Mac, and only a Mac the phone is paired with, use the phone without a cable. The same as "Show this iPhone
/// when on Wi-Fi" in the Finder and "Connect via network" in Xcode.
pub async fn allow_network(door: &Door) -> Result<(), WayError> {
    let mut settings = settings(door).await?;
    for permission in ["EnableWifiConnections", "EnableWifiDebugging"] {
        settings.set_value(permission, true.into(), Some("com.apple.mobile.wireless_lockdown")).await.map_err(on_phone("settings service"))?;
    }
    Ok(())
}
