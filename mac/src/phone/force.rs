//! Aggressive low-level iPhone backend hacks: sleep, GPS injection, wifi/battery diagnostic readouts and real-time syslog.
//!
//! These ride the bare `Route` (tunnel + RSD handshake) and need no accessibility session, so they answer even when the
//! phone is locked and the heavy AX eye-opening of `Phone::connect` would stall.

use std::time::Duration;

use futures_util::StreamExt;
use idevice::core_device::{
    CoreDeviceServiceClient, DiagnostisServiceClient, ImageFormat, LocationServiceClient,
    OrientationServiceClient, PasteboardServiceClient, RotationDirection, ScreenCaptureServiceClient,
};
use idevice::debug_proxy::{DebugProxyClient, DebugserverCommand};
use idevice::diagnostics_relay::DiagnosticsRelayClient;
use idevice::dvt::device_info::DeviceInfoClient;
use idevice::dvt::process_control::ProcessControlClient;
use idevice::dvt::remote_server::RemoteServerClient;
use idevice::pcapd::PcapdClient;
use idevice::syslog_relay::SyslogRelayClient;
use idevice::{IdeviceError, RsdService};
use plist::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The WIR service the WebKit inspector speaks on (the RSD shim name on iOS 17+, bare name on older).
const WEBINSPECTOR_CANDIDATES: [&str; 2] = ["com.apple.webinspector.shim.remote", "com.apple.webinspector"];

/// A fresh random UUID-v4 connection identifier for WIR messages (the format webinspectord expects).
fn wir_connection_id() -> String {
    use rand::RngCore;
    let mut b = [0u8; 16];
    rand::rng().fill_bytes(&mut b);
    // set the UUID v4 version/variant bits
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: Vec<String> = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", h[0..4].join(""), h[4..6].join(""), h[6..8].join(""), h[8..10].join(""), h[10..16].join(""))
}

/// Maximum WIR RPC frame size accepted from the device (16 MiB).
const MAX_WIR_FRAME: usize = 16 * 1024 * 1024;

/// Sends one WIR RPC frame (length-prefixed XML plist) followed by the BLANK_FRAME quirk frame webinspectord expects.
async fn wir_send<S>(stream: &mut S, conn_id: &str, selector: &str, mut argument: plist::Dictionary) -> Result<(), IdeviceError>
where
    S: AsyncReadExt + AsyncWriteExt + Unpin,
{
    argument.insert("WIRConnectionIdentifierKey".into(), conn_id.into());
    let mut envelope = plist::Dictionary::new();
    envelope.insert("__selector".into(), selector.into());
    envelope.insert("__argument".into(), plist::Value::Dictionary(argument));
    let mut xml = Vec::new();
    plist::Value::Dictionary(envelope)
        .to_writer_xml(&mut xml)
        .map_err(|e| IdeviceError::UnexpectedResponse(format!("wir_send plist: {e}")))?;
    stream.write_all(&(xml.len() as u32).to_be_bytes()).await.map_err(IdeviceError::Socket)?;
    stream.write_all(&xml).await.map_err(IdeviceError::Socket)?;
    // BLANK_FRAME: a second plist frame whose whole value is a single space (webinspectord's framing quirk)
    let mut blank = Vec::new();
    plist::Value::String(" ".into())
        .to_writer_xml(&mut blank)
        .map_err(|e| IdeviceError::UnexpectedResponse(format!("wir blank plist: {e}")))?;
    stream.write_all(&(blank.len() as u32).to_be_bytes()).await.map_err(IdeviceError::Socket)?;
    stream.write_all(&blank).await.map_err(IdeviceError::Socket)?;
    Ok(())
}

/// Reads one WIR RPC frame and returns its `__argument`-less envelope dictionary.
async fn wir_recv<S>(stream: &mut S) -> Result<plist::Dictionary, IdeviceError>
where
    S: AsyncReadExt + AsyncWriteExt + Unpin,
{
    let mut len = [0u8; 4];
    stream.read_exact(&mut len).await.map_err(IdeviceError::Socket)?;
    let size = u32::from_be_bytes(len) as usize;
    if size > MAX_WIR_FRAME {
        return Err(IdeviceError::UnexpectedResponse(format!("wir_recv frame too large: {size} bytes")));
    }
    let mut buf = vec![0u8; size];
    stream.read_exact(&mut buf).await.map_err(IdeviceError::Socket)?;
    let mut cursor = std::io::Cursor::new(buf);
    let value: plist::Value = plist::from_reader(&mut cursor)
        .map_err(|e| IdeviceError::UnexpectedResponse(format!("wir_recv plist: {e}")))?;
    Ok(value.as_dictionary().cloned().unwrap_or_default())
}

use crate::way::Route;

/// Timeout for reading real-time syslog lines without stalling.
const SYSLOG_TIMEOUT: Duration = Duration::from_millis(500);

/// The modern CoreDevice location-simulation service (the legacy `com.apple.dt.simulatelocation` is gone from iOS 27 RSD).
const LOC_SERVICE: &str = "com.apple.coredevice.locationservice";
const LOC_FEATURE: &str = "com.apple.coredevice.feature.simulatelocation";

fn missing(service: &'static str) -> impl Fn(IdeviceError) -> crate::phone::PhoneError {
    move |source| crate::phone::PhoneError::Service { service, source }
}

impl Route {
    /// Connects a generic CoreDevice client to the location service over the RSD tunnel.
    async fn connect_loc(&self) -> Result<CoreDeviceServiceClient<Box<dyn idevice::ReadWrite>>, crate::phone::PhoneError> {
        let failed = missing("location simulation");
        let port = self.services.services.get(LOC_SERVICE).map(|svc| svc.port).ok_or_else(|| failed(IdeviceError::ServiceNotFound))?;
        let stream = self.tunnel.clone().connect(port).await.map_err(|e| failed(e.into()))?;
        CoreDeviceServiceClient::new(Box::new(stream) as Box<dyn idevice::ReadWrite>).await.map_err(&failed)
    }

    /// Puts the iPhone to sleep instantly at the system level (bypassing HID keypress combinations).
    pub async fn force_sleep(&self) -> Result<(), crate::phone::PhoneError> {
        let failed = missing("power service");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut power = DiagnosticsRelayClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        power.sleep().await.map_err(&failed)
    }

    /// Injects fake GPS coordinates into the iPhone's CoreLocation framework. The CoreDevice location feature's default
    /// handler takes the coordinate directly (the `simulatelocation` *action* is not implemented on iOS 27).
    pub async fn force_set_gps(&self, latitude: f64, longitude: f64) -> Result<(), crate::phone::PhoneError> {
        let failed = missing("location simulation");
        let mut loc = self.connect_loc().await?;
        let mut input = plist::Dictionary::new();
        input.insert("latitude".into(), latitude.into());
        input.insert("longitude".into(), longitude.into());
        loc.invoke_with_plist(LOC_FEATURE, input).await.map_err(&failed)?;
        Ok(())
    }

    /// Lists the built-in location-simulation scenarios the phone offers (proves the location backdoor is alive).
    pub async fn force_location_scenarios(&self) -> Result<Vec<String>, crate::phone::PhoneError> {
        let failed = missing("location simulation");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut loc = LocationServiceClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        let scenarios = loc.available_location_scenarios().await.map_err(&failed)?;
        Ok(scenarios.into_iter().map(|s| s.name).collect())
    }

    /// Clears the GPS injection back, returning the device to its real hardware GPS coordinates. An empty feature
    /// invocation ends the fixed-coordinate simulation (the `stoplocationsimulation` action is not implemented).
    pub async fn force_clear_gps(&self) -> Result<(), crate::phone::PhoneError> {
        let failed = missing("location simulation");
        let mut loc = self.connect_loc().await?;
        loc.invoke_with_plist(LOC_FEATURE, plist::Dictionary::new()).await.map_err(&failed)?;
        Ok(())
    }

    /// Reads the phone's battery diagnostic state (charge percentage, voltage, temperature).
    pub async fn force_gas_gauge(&self) -> Result<Option<Value>, crate::phone::PhoneError> {
        let failed = missing("diagnostics");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut power = DiagnosticsRelayClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        let diag = power.gasguage().await.map_err(&failed)?;
        Ok(diag.map(Value::Dictionary))
    }

    /// Reads the phone's active Wi-Fi diagnostic state (SSID, BSSID, RSSI signal strength).
    pub async fn force_wifi_diag(&self) -> Result<Option<Value>, crate::phone::PhoneError> {
        let failed = missing("diagnostics");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut power = DiagnosticsRelayClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        let diag = power.wifi().await.map_err(&failed)?;
        Ok(diag.map(Value::Dictionary))
    }

    /// Tails a single real-time line from the iPhone's system log.
    pub async fn force_syslog_line(&self) -> Result<String, crate::phone::PhoneError> {
        let failed = missing("syslog relay");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut syslog = SyslogRelayClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        // Read the line with a timeout so it does not lock up if the phone is idle
        match tokio::time::timeout(SYSLOG_TIMEOUT, syslog.next()).await {
            Ok(Ok(line)) => Ok(line),
            Ok(Err(e)) => Err(missing("syslog relay")(e)),
            Err(_) => Ok(String::new()), // Timed out, return an empty line
        }
    }

    /// Reads the current text on the phone's general pasteboard (what the owner last copied).
    pub async fn force_clipboard_read(&self) -> Result<Option<String>, crate::phone::PhoneError> {
        let failed = missing("pasteboard");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut board = PasteboardServiceClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        let snap = board.get("general").await.map_err(&failed)?;
        Ok(snap.text())
    }

    /// Writes text onto the phone's general pasteboard, so any app can paste it.
    pub async fn force_clipboard_write(&self, text: &str) -> Result<(), crate::phone::PhoneError> {
        let failed = missing("pasteboard");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut board = PasteboardServiceClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        board.set_text(text, "general").await.map_err(&failed)
    }

    /// Captures a PNG screenshot of the primary display through the CoreDevice screen-capture service.
    pub async fn force_screenshot(&self) -> Result<Vec<u8>, crate::phone::PhoneError> {
        let failed = missing("screen capture");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut cap = ScreenCaptureServiceClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        cap.take_screenshot(None, ImageFormat::Png).await.map_err(&failed)
    }

    /// Rotates the device 90 degrees (clockwise when `clockwise`), the way the owner would in Display settings.
    pub async fn force_rotate(&self, clockwise: bool) -> Result<(), crate::phone::PhoneError> {
        let failed = missing("device control");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut orient = OrientationServiceClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        let direction = if clockwise { RotationDirection::Right } else { RotationDirection::Left };
        orient.rotate(direction).await.map_err(&failed)?;
        Ok(())
    }

    /// The RSD port of the instruments DTX hub that multiplexes the developer services (process control, device info).
    fn dvt_hub_port(&self) -> Option<u16> {
        ["com.apple.instruments.dtservicehub", "com.apple.instruments.remoteserver.dvtserver.shim.remote"]
            .iter()
            .find_map(|name| self.services.services.get(*name).map(|svc| svc.port))
    }

    /// Sniffs one live network packet through pcapd, reporting the interface and the process that owns it.
    pub async fn force_network_packet(&self) -> Result<String, crate::phone::PhoneError> {
        let failed = missing("pcapd");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut pcap = PcapdClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        // The phone can be idle, so give the next packet a bound rather than blocking forever
        match tokio::time::timeout(Duration::from_secs(3), pcap.next_packet()).await {
            Ok(Ok(packet)) => Ok(format!(
                "iface={} pid={} comm={} peer={}:{} len={}B",
                packet.interface_name, packet.pid, packet.comm, packet.epid, packet.ecomm, packet.packet_length
            )),
            Ok(Err(e)) => Err(missing("pcapd")(e)),
            Err(_) => Ok("(no packet within 3 s — network idle)".into()),
        }
    }

    /// Lists the processes running on the phone right now (pid and name), the recon view of the system.
    pub async fn force_running_processes(&self) -> Result<Vec<String>, crate::phone::PhoneError> {
        let failed = missing("device info");
        let port = self.dvt_hub_port().ok_or_else(|| failed(IdeviceError::ServiceNotFound))?;
        let stream = self.tunnel.clone().connect(port).await.map_err(|e| failed(e.into()))?;
        let mut server = RemoteServerClient::new(stream);
        let mut info = DeviceInfoClient::new(&mut server).await.map_err(&failed)?;
        let procs = info.running_processes().await.map_err(&failed)?;
        Ok(procs.into_iter().map(|p| format!("{} {}", p.pid, p.name)).collect())
    }

    /// Lists a directory on the phone's filesystem, byte for byte as iOS sees it.
    pub async fn force_directory_listing(&self, path: &str) -> Result<Vec<String>, crate::phone::PhoneError> {
        let failed = missing("device info");
        let port = self.dvt_hub_port().ok_or_else(|| failed(IdeviceError::ServiceNotFound))?;
        let stream = self.tunnel.clone().connect(port).await.map_err(|e| failed(e.into()))?;
        let mut server = RemoteServerClient::new(stream);
        let mut info = DeviceInfoClient::new(&mut server).await.map_err(&failed)?;
        info.directory_listing(path).await.map_err(&failed)
    }

    /// Reads the phone's hardware information dictionary (model, product, and friends).
    pub async fn force_hardware_information(&self) -> Result<Value, crate::phone::PhoneError> {
        let failed = missing("device info");
        let port = self.dvt_hub_port().ok_or_else(|| failed(IdeviceError::ServiceNotFound))?;
        let stream = self.tunnel.clone().connect(port).await.map_err(|e| failed(e.into()))?;
        let mut server = RemoteServerClient::new(stream);
        let mut info = DeviceInfoClient::new(&mut server).await.map_err(&failed)?;
        let dict = info.hardware_information().await.map_err(&failed)?;
        Ok(Value::Dictionary(dict))
    }

    /// Kills the process with this pid, the way `kill -9` would but from the Mac.
    pub async fn force_kill_app(&self, pid: u64) -> Result<(), crate::phone::PhoneError> {
        let failed = missing("process control");
        let port = self.dvt_hub_port().ok_or_else(|| failed(IdeviceError::ServiceNotFound))?;
        let stream = self.tunnel.clone().connect(port).await.map_err(|e| failed(e.into()))?;
        let mut server = RemoteServerClient::new(stream);
        let mut control = ProcessControlClient::new(&mut server).await.map_err(&failed)?;
        control.kill_app(pid).await.map_err(&failed)
    }

    /// Launches the app with this bundle id (killing any existing instance) and returns its new pid.
    pub async fn force_launch_app(&self, bundle_id: &str) -> Result<u64, crate::phone::PhoneError> {
        let failed = missing("process control");
        let port = self.dvt_hub_port().ok_or_else(|| failed(IdeviceError::ServiceNotFound))?;
        let stream = self.tunnel.clone().connect(port).await.map_err(|e| failed(e.into()))?;
        let mut server = RemoteServerClient::new(stream);
        let mut control = ProcessControlClient::new(&mut server).await.map_err(&failed)?;
        control.launch_app(bundle_id, None, None, false, true).await.map_err(&failed)
    }

    /// Triggers a sysdiagnose capture on the phone. A dry run only proves the service answers; a real run drains
    /// the file stream (writing to `out` when provided) and returns the archive's name and byte length.
    pub async fn force_sysdiagnose(&self, dry_run: bool, out: Option<&std::path::Path>) -> Result<(String, usize), crate::phone::PhoneError> {
        let failed = missing("diagnostics service");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut diag = DiagnostisServiceClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        let mut resp = diag.capture_sysdiagnose(dry_run).await.map_err(&failed)?;
        let (name, expected) = (resp.preferred_filename.clone(), resp.expected_length);
        if !dry_run {
            let mut file = match out {
                Some(path) => Some(tokio::fs::File::create(path).await.map_err(|e| failed(IdeviceError::Socket(e)))?),
                None => None,
            };
            let mut received = 0usize;
            while let Some(chunk) = resp.stream.next().await {
                let bytes = chunk.map_err(&failed)?;
                received += bytes.len();
                if let Some(f) = file.as_mut() {
                    f.write_all(&bytes).await.map_err(|e| failed(IdeviceError::Socket(e)))?;
                }
            }
            return Ok((name, received));
        }
        Ok((name, expected))
    }

    /// Reads the phone's network information dictionary (interfaces, connections).
    pub async fn force_network_information(&self) -> Result<Value, crate::phone::PhoneError> {
        let failed = missing("device info");
        let port = self.dvt_hub_port().ok_or_else(|| failed(IdeviceError::ServiceNotFound))?;
        let stream = self.tunnel.clone().connect(port).await.map_err(|e| failed(e.into()))?;
        let mut server = RemoteServerClient::new(stream);
        let mut info = DeviceInfoClient::new(&mut server).await.map_err(&failed)?;
        let dict = info.network_information().await.map_err(&failed)?;
        Ok(Value::Dictionary(dict))
    }

    /// Resolves a pid to its executable name on the phone.
    pub async fn force_execname_for_pid(&self, pid: u32) -> Result<String, crate::phone::PhoneError> {
        let failed = missing("device info");
        let port = self.dvt_hub_port().ok_or_else(|| failed(IdeviceError::ServiceNotFound))?;
        let stream = self.tunnel.clone().connect(port).await.map_err(|e| failed(e.into()))?;
        let mut server = RemoteServerClient::new(stream);
        let mut info = DeviceInfoClient::new(&mut server).await.map_err(&failed)?;
        info.execname_for_pid(pid).await.map_err(&failed)
    }

    /// Sends one raw GDB-R command to the phone's debugserver and returns its response — the deepest system hook there is.
    pub async fn force_debug_command(&self, name: &str, argv: &[String]) -> Result<Option<String>, crate::phone::PhoneError> {
        let failed = missing("debug proxy");
        let (mut tunnel, mut services) = (self.tunnel.clone(), self.services.clone());
        let mut proxy = DebugProxyClient::connect_rsd(&mut tunnel, &mut services).await.map_err(&failed)?;
        let cmd = DebugserverCommand::new(name.to_string(), argv.to_vec());
        proxy.send_command(cmd).await.map_err(&failed)
    }

    /// Lists the WebKit inspector targets: every app with web content and the pages (DOM/JS contexts) it exposes.
    pub async fn force_webinspect_targets(&self) -> Result<Vec<String>, crate::phone::PhoneError> {
        let failed = missing("webinspector");
        let port = WEBINSPECTOR_CANDIDATES.iter().find_map(|name| self.services.services.get(*name).map(|svc| svc.port)).ok_or_else(|| failed(IdeviceError::ServiceNotFound))?;
        let mut stream = self.tunnel.clone().connect(port).await.map_err(|e| failed(e.into()))?;
        let conn_id = wir_connection_id();
        wir_send(&mut stream, &conn_id, "_rpc_reportIdentifier:", plist::Dictionary::new()).await.map_err(&failed)?;
        wir_send(&mut stream, &conn_id, "_rpc_getConnectedApplications:", plist::Dictionary::new()).await.map_err(&failed)?;

        let mut targets = Vec::new();
        let mut app_count = 0usize;
        let mut listings_seen = 0usize;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
        while tokio::time::Instant::now() < deadline {
            let msg = match tokio::time::timeout(Duration::from_millis(900), wir_recv(&mut stream)).await {
                Ok(Ok(m)) => m,
                // the device may close the channel once it is done reporting; treat that as end of listing
                Ok(Err(_)) | Err(_) => break,
            };
            let selector = msg.get("__selector").and_then(|s| s.as_string()).unwrap_or("").to_string();
            let Some(arg) = msg.get("__argument").and_then(|a| a.as_dictionary()) else { continue };
            match selector.as_str() {
                "_rpc_reportConnectedApplicationList:" => {
                    if let Some(apps) = arg.get("WIRApplicationDictionaryKey").and_then(|a| a.as_dictionary()) {
                        for (app_id, app_val) in apps {
                            let Some(app) = app_val.as_dictionary() else { continue };
                            let bundle = app.get("WIRApplicationBundleIdentifierKey").and_then(|b| b.as_string()).unwrap_or("");
                            let name = app.get("WIRApplicationNameKey").and_then(|b| b.as_string()).unwrap_or("");
                            app_count += 1;
                            targets.push(format!("app {name} ({bundle}) [{app_id}]"));
                            // ask webinspectord for this app's page listing
                            let mut ask = plist::Dictionary::new();
                            ask.insert("WIRApplicationIdentifierKey".into(), app_id.as_str().into());
                            let _ = wir_send(&mut stream, &conn_id, "_rpc_forwardGetListing:", ask).await;
                        }
                    }
                }
                "_rpc_applicationSentListing:" => {
                    let app_id = arg.get("WIRApplicationIdentifierKey").and_then(|a| a.as_string()).unwrap_or("");
                    if let Some(listing) = arg.get("WIRListingKey").and_then(|l| l.as_array()) {
                        for page in listing {
                            let Some(p) = page.as_dictionary() else { continue };
                            let title = p.get("WIRTitleKey").and_then(|t| t.as_string()).unwrap_or("");
                            let url = p.get("WIRURLKey").and_then(|t| t.as_string()).unwrap_or("");
                            let ty = p.get("WIRTypeKey").and_then(|t| t.as_string()).unwrap_or("");
                            targets.push(format!("  page \"{title}\" [{ty}] {url} (app {app_id})"));
                        }
                    }
                    listings_seen += 1;
                    if app_count > 0 && listings_seen >= app_count {
                        break;
                    }
                }
                _ => {}
            }
        }
        Ok(targets)
    }

    /// Evaluates a JavaScript expression in a WebKit page through the inspector and returns the CDP result JSON.
    pub async fn force_webinspect_eval(&self, app_id: &str, page_id: i64, expression: &str) -> Result<String, crate::phone::PhoneError> {
        let failed = missing("webinspector");
        let port = WEBINSPECTOR_CANDIDATES.iter().find_map(|name| self.services.services.get(*name).map(|svc| svc.port)).ok_or_else(|| failed(IdeviceError::ServiceNotFound))?;
        let mut stream = self.tunnel.clone().connect(port).await.map_err(|e| failed(e.into()))?;
        let conn_id = wir_connection_id();
        wir_send(&mut stream, &conn_id, "_rpc_reportIdentifier:", plist::Dictionary::new()).await.map_err(&failed)?;
        // open a CDP socket to the page
        let mut setup = plist::Dictionary::new();
        setup.insert("WIRApplicationIdentifierKey".into(), app_id.into());
        setup.insert("WIRPageIdentifierKey".into(), page_id.into());
        wir_send(&mut stream, &conn_id, "_rpc_forwardSocketSetup:", setup).await.map_err(&failed)?;
        // wait for the socket-setup reply that carries the socket id
        let mut socket_id = String::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
        while tokio::time::Instant::now() < deadline {
            let msg = match tokio::time::timeout(Duration::from_millis(800), wir_recv(&mut stream)).await {
                Ok(Ok(m)) => m,
                _ => break,
            };
            if let Some(arg) = msg.get("__argument").and_then(|a| a.as_dictionary())
                && let Some(id) = arg.get("WIRSocketIdentifierKey").and_then(|s| s.as_string())
            {
                socket_id = id.to_string();
                break;
            }
        }
        if socket_id.is_empty() {
            return Err(failed(IdeviceError::UnexpectedResponse("no inspector socket".into())));
        }
        // send a CDP Runtime.evaluate over the socket
        let cdp = format!(r#"{{"id":1,"method":"Runtime.evaluate","params":{{"expression":{},"returnByValue":true}}}}"#, serde_json::Value::String(expression.to_string()));
        let mut data = plist::Dictionary::new();
        data.insert("WIRSocketIdentifierKey".into(), socket_id.into());
        data.insert("WIRMessageDataKey".into(), cdp.into());
        wir_send(&mut stream, &conn_id, "_rpc_forwardSocketData:", data).await.map_err(&failed)?;
        // read the CDP reply
        let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
        while tokio::time::Instant::now() < deadline {
            let msg = match tokio::time::timeout(Duration::from_millis(800), wir_recv(&mut stream)).await {
                Ok(Ok(m)) => m,
                _ => break,
            };
            if let Some(arg) = msg.get("__argument").and_then(|a| a.as_dictionary())
                && let Some(reply) = arg.get("WIRMessageDataKey").and_then(|s| s.as_string())
            {
                return Ok(reply.to_string());
            }
        }
        Err(failed(IdeviceError::UnexpectedResponse("no CDP reply".into())))
    }

    /// Carries out one deep backdoor and comes back with what the model reads or the owner is told.
    pub async fn hack(&self, op: &crate::core::command::HackOp) -> Result<String, crate::phone::PhoneError> {
        use crate::core::command::HackOp as H;
        Ok(match op {
            H::Sleep => {
                self.force_sleep().await?;
                "Telefon uyutuldu.".into()
            }
            H::Gps(lat, long) => {
                self.force_set_gps(*lat, *long).await?;
                format!("GPS {lat}, {long} enjekte edildi.")
            }
            H::ClearGps => {
                self.force_clear_gps().await?;
                "GPS enjeksiyonu temizlendi.".into()
            }
            H::Scenarios => self.force_location_scenarios().await?.join("\n"),
            H::Battery => match self.force_gas_gauge().await? {
                Some(v) => format!("{v:#?}"),
                None => "Batarya ölçümü bulunamadı.".into(),
            },
            H::Wifi => match self.force_wifi_diag().await? {
                Some(v) => format!("{v:#?}"),
                None => "WiFi verisi bulunamadı.".into(),
            },
            H::Syslog => self.force_syslog_line().await?,
            H::ClipboardRead => match self.force_clipboard_read().await? {
                Some(text) => text,
                None => "(pano boş)".into(),
            },
            H::ClipboardWrite(text) => {
                self.force_clipboard_write(text).await?;
                "Panoya yazıldı.".into()
            }
            H::Screenshot => {
                let png = self.force_screenshot().await?;
                format!("Ekran görüntüsü: {} bayt PNG.", png.len())
            }
            H::Rotate(right) => {
                self.force_rotate(*right).await?;
                "Ekran döndürüldü.".into()
            }
            H::Sniff => self.force_network_packet().await?,
            H::Ps => {
                let procs = self.force_running_processes().await?;
                if procs.is_empty() { "(çalışan process yok)".into() } else { procs.join("\n") }
            }
            H::Kill(pid) => {
                self.force_kill_app(*pid).await?;
                format!("{pid} pid öldürüldü.")
            }
            H::Launch(bundle) => {
                let pid = self.force_launch_app(bundle).await?;
                format!("{bundle} pid {pid} ile başlatıldı.")
            }
            H::Ls(path) => self.force_directory_listing(path).await?.join("\n"),
            H::Hardware => format!("{:#?}", self.force_hardware_information().await?),
            H::Sysdiagnose(full) => {
                let (name, length) = self.force_sysdiagnose(!*full, None).await?;
                format!("sysdiagnose ({}): {name}, {length} bayt", if *full { "tam" } else { "dry-run" })
            }
            H::NetInfo => format!("{:#?}", self.force_network_information().await?),
            H::Execname(pid) => self.force_execname_for_pid(*pid).await?,
            H::Debug(name, argv) => match self.force_debug_command(name, argv).await? {
                Some(reply) => reply,
                None => "(debugserver yanıt vermedi)".into(),
            },
            H::WebTargets => {
                let targets = self.force_webinspect_targets().await?;
                if targets.is_empty() { "(inspectable WebKit hedefi yok)".into() } else { targets.join("\n") }
            }
            H::WebEval(app, page, js) => self.force_webinspect_eval(app, *page, js).await?,
        })
    }
}
