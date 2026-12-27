use std::borrow::Cow;
use std::error::Error;
use std::io;
use idevice::IdeviceError;
use serde::{Deserialize, Serialize};
use tokio::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    TunnelInterface,
    FirstTcp,
    PairingCheck,
    Listener,
    SecondTcp,
    Tls,
    ServiceDirectory,
    Service,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PortSource {
    Bonjour,
    Announced,
    LastGood,
    Usual,
    Explicit,
    ListenerReply,
    TunnelReply,
    ServiceDirectory,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, thiserror::Error)]
#[error("step={stage:?} ms={ms} port={port:?} port_source={port_source:?} service={service:?} error={error}")]
pub struct RouteFailure {
    pub stage: Stage,
    pub ms: u128,
    pub port: Option<u16>,
    pub port_source: PortSource,
    pub service: Option<Cow<'static, str>>,
    pub error: String,
}

pub(crate) struct Step {
    pub(crate) stage: Stage,
    start: Instant,
    port: Option<u16>,
    source: PortSource,
    service: Option<Cow<'static, str>>,
}

impl Step {
    pub(crate) fn at(stage: Stage, start: Instant, port: u16, source: PortSource) -> Self {
        Self {
            stage,
            start,
            port: Some(port),
            source,
            service: None,
        }
    }

    pub(crate) fn service(start: Instant, name: Cow<'static, str>, port: Option<u16>) -> Self {
        Self {
            stage: Stage::Service,
            start,
            port,
            source: PortSource::ServiceDirectory,
            service: Some(name),
        }
    }

    pub(crate) fn failed(&self, error: impl Into<String>) -> RouteFailure {
        RouteFailure {
            stage: self.stage,
            ms: self.start.elapsed().as_millis(),
            port: self.port,
            port_source: self.source,
            service: self.service.clone(),
            error: error.into(),
        }
    }

    pub(crate) fn device(&self, error: &IdeviceError) -> RouteFailure {
        self.failed(device_error(error))
    }
}

pub(crate) fn io_error(error: &io::Error) -> String {
    let kind = error.kind();
    match error.raw_os_error() {
        Some(errno) => format!("{kind:?} (errno {errno})"),
        None => format!("{kind:?}"),
    }
}

pub(crate) fn device_error(error: &IdeviceError) -> String {
    let mut cause: Option<&(dyn Error + 'static)> = Some(error);
    while let Some(current) = cause {
        if let Some(io) = current.downcast_ref::<io::Error>() {
            return io_error(io);
        }
        cause = current.source();
    }
    // Some upstream error messages embed the entire reply. Record only fixed labels and numeric codes.
    match error {
        IdeviceError::Timeout => "timeout".to_owned(),
        IdeviceError::Json(_) => "invalid_json".to_owned(),
        IdeviceError::UnexpectedResponse(reason) if reason == "HTTP/2 connection closed by peer" => "UnexpectedEof".to_owned(),
        IdeviceError::UnexpectedResponse(_) => "unexpected_reply".to_owned(),
        IdeviceError::ServiceNotFound => "service_not_advertised".to_owned(),
        IdeviceError::DeviceLocked => "device_locked".to_owned(),
        error => format!("idevice {}/{}", error.code(), error.sub_code()),
    }
}
