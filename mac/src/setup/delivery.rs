use std::io;
use std::path::Path;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use async_zip::base::read::seek::ZipFileReader;
use idevice::installation_proxy::InstallationProxyClient;
use idevice::provider::RsdProvider;
use idevice::utils::installation::upgrade_package_with_callback_rsd;
use idevice::{IdeviceError, ReadWrite, RsdService};
use plist::Value;
use tokio::io::{AsyncRead, AsyncWrite, BufReader, ReadBuf};
use tokio::sync::watch;
use tokio::time::{Instant, sleep, sleep_until, timeout};
use tracing::warn;

use super::SetupError;
use crate::store;
use crate::way::{Route, Way};

const IDLE: Duration = Duration::from_secs(30);
const CONNECT: Duration = Duration::from_secs(30);
const VERIFY: Duration = Duration::from_secs(45);
const BETWEEN_CHECKS: Duration = Duration::from_secs(2);
const BUILD: &str = "CFBundleVersion";

struct Bundle {
    id: String,
    build: String,
}

/// Puts a built app on the phone. The service has to be stopped meanwhile.
pub async fn put(udid: &str, app: &Path) -> Result<(), SetupError> {
    let bundle = read_bundle(app).await?;
    let mut way = Way::new(udid, store::anywhere(udid)?);
    let route = timeout(CONNECT, way.open())
        .await
        .map_err(|_| SetupError::Deliver { app: app.to_owned(), source: IdeviceError::Timeout })??;
    let result = transfer(route, app).await;
    eprintln!();
    confirm(app, &bundle, result, async || verify(&mut way, &bundle.id, &bundle.build).await).await
}

async fn read_bundle(app: &Path) -> Result<Bundle, SetupError> {
    let failed = |reason| SetupError::Bundle { app: app.to_owned(), reason };
    let metadata = tokio::fs::metadata(app).await.map_err(|error| failed(error.to_string()))?;
    let data = if metadata.is_dir() {
        tokio::fs::read(app.join("Info.plist")).await.map_err(|error| failed(error.to_string()))?
    } else if metadata.is_file() {
        let file = tokio::fs::File::open(app).await.map_err(|error| failed(error.to_string()))?;
        let mut zip =
            ZipFileReader::with_tokio(BufReader::new(file)).await.map_err(|error| failed(error.to_string()))?;
        let index = zip
            .file()
            .entries()
            .iter()
            .position(|entry| {
                let Ok(name) = entry.filename().as_str() else { return false };
                let Some(name) = name.strip_prefix("Payload/") else { return false };
                let Some((folder, file)) = name.split_once('/') else { return false };
                folder.ends_with(".app") && file == "Info.plist"
            })
            .ok_or_else(|| failed("no top-level app Info.plist inside Payload".into()))?;
        let mut entry = zip.reader_with_entry(index).await.map_err(|error| failed(error.to_string()))?;
        let mut data = Vec::new();
        entry.read_to_end_checked(&mut data).await.map_err(|error| failed(error.to_string()))?;
        data
    } else {
        return Err(failed("expected a built app directory or an IPA file".into()));
    };
    let info: Value = plist::from_bytes(&data).map_err(|error| failed(error.to_string()))?;
    let info = info.as_dictionary().ok_or_else(|| failed("Info.plist is not a dictionary".into()))?;
    let value = |key| {
        info.get(key)
            .and_then(Value::as_string)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| failed(format!("Info.plist has no {key} string")))
    };
    Ok(Bundle { id: value("CFBundleIdentifier")?, build: value(BUILD)? })
}

async fn transfer(mut route: Route, app: &Path) -> Result<(), IdeviceError> {
    let (progress, mut last) = watch::channel(Instant::now());
    let tunnel = route.tunnel.clone();
    let mut provider = TransferProvider { tunnel: &mut route.tunnel, progress };
    let tell = |(percent, ()): (u64, ())| async move { eprint!("\r{percent} %") };
    let put = upgrade_package_with_callback_rsd(&mut provider, &mut route.services, app, None, tell, ());
    tokio::select! {
        biased;
        result = with_progress(put, &mut last) => result,
        why = tunnel.closed() => Err(io::Error::new(io::ErrorKind::ConnectionAborted, why).into()),
    }
}

async fn with_progress<T>(
    work: impl Future<Output = Result<T, IdeviceError>>,
    last: &mut watch::Receiver<Instant>,
) -> Result<T, IdeviceError> {
    tokio::pin!(work);
    loop {
        let deadline = *last.borrow_and_update() + IDLE;
        tokio::select! {
            biased;
            result = &mut work => return result,
            Ok(()) = last.changed() => {}
            () = sleep_until(deadline) => return Err(IdeviceError::Timeout),
        }
    }
}

/// Reads from AFC acknowledge uploaded bytes, and reads from Installation Proxy report installation progress.
#[derive(Debug)]
struct TransferProvider<'a> {
    tunnel: &'a mut idevice::tcp::handle::AdapterHandle,
    progress: watch::Sender<Instant>,
}

impl RsdProvider for TransferProvider<'_> {
    async fn connect_to_service_port(&mut self, port: u16) -> Result<Box<dyn ReadWrite>, IdeviceError> {
        let stream = self.tunnel.connect_to_service_port(port).await?;
        Ok(Box::new(TransferStream { stream, progress: self.progress.clone() }))
    }
}

#[derive(Debug)]
struct TransferStream {
    stream: Box<dyn ReadWrite>,
    progress: watch::Sender<Instant>,
}

impl AsyncRead for TransferStream {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let result = Pin::new(&mut *self.stream).poll_read(cx, buf);
        if matches!(result, Poll::Ready(Ok(()))) && buf.filled().len() > before {
            self.progress.send_replace(Instant::now());
        }
        result
    }
}

impl AsyncWrite for TransferStream {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut *self.stream).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut *self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut *self.stream).poll_shutdown(cx)
    }
}

async fn read_installed(way: &mut Way, id: &str) -> Result<Option<String>, String> {
    let mut route = way.open().await.map_err(|error| error.to_string())?;
    let mut proxy = InstallationProxyClient::connect_rsd(&mut route.tunnel, &mut route.services)
        .await
        .map_err(|error| error.to_string())?;
    let apps = proxy.get_apps(None, Some(vec![id.to_owned()])).await.map_err(|error| error.to_string())?;
    apps.get(id)
        .map(|app| {
            app.as_dictionary()
                .and_then(|app| app.get(BUILD))
                .and_then(Value::as_string)
                .filter(|build| !build.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| format!("{id} has no {BUILD} string in the phone's reply"))
        })
        .transpose()
}

/// Until the phone lists this build. After a broken line iOS may still be installing it, so another one counts only once the time is over.
async fn verify(way: &mut Way, id: &str, expected: &str) -> Result<Option<String>, String> {
    let mut last = String::new();
    let mut listed = None;
    let checked = timeout(VERIFY, async {
        loop {
            let attempt = timeout(CONNECT, read_installed(way, id)).await;
            last = match attempt {
                Ok(Ok(found)) if found.as_deref() == Some(expected) => return found,
                Ok(Ok(found)) => {
                    let reason = found.as_ref().map_or_else(|| "the app is absent".to_owned(), |build| format!("the phone lists build {build}"));
                    listed = Some(found);
                    reason
                }
                Ok(Err(reason)) => reason,
                Err(_) => format!("no reply within {} seconds", CONNECT.as_secs()),
            };
            warn!(bundle = id, reason = %last, "could not check the installed build");
            sleep(BETWEEN_CHECKS).await;
            way.hurry();
        }
    })
    .await;
    if let (Err(_), Some(found)) = (&checked, listed) {
        return Ok(found);
    }
    checked.map_err(|_| format!("no build confirmed within {} seconds; last check: {last}", VERIFY.as_secs()))
}

async fn confirm(
    app: &Path,
    bundle: &Bundle,
    transfer: Result<(), IdeviceError>,
    check: impl AsyncFnOnce() -> Result<Option<String>, String>,
) -> Result<(), SetupError> {
    match transfer {
        Ok(()) => println!("Installed {} build {}.", bundle.id, bundle.build),
        Err(source @ (IdeviceError::InstallationProxy(_) | IdeviceError::UnknownErrorType(_))) => {
            return Err(SetupError::Deliver { app: app.to_owned(), source });
        }
        Err(interrupted) => {
            eprintln!("The transfer ended ({interrupted}). Reconnecting to check the installed build.");
            match check().await {
                Ok(Some(build)) if build == bundle.build => {
                    println!("Installed {} build {}, confirmed after reconnecting.", bundle.id, bundle.build)
                }
                Ok(found) => {
                    return Err(SetupError::WrongBuild {
                        app: app.to_owned(),
                        expected: bundle.build.clone(),
                        found: found.map_or_else(
                            || "the app is absent".into(),
                            |build| format!("the phone lists build {build}"),
                        ),
                    });
                }
                Err(reason) => {
                    return Err(SetupError::Unconfirmed {
                        app: app.to_owned(),
                        expected: bundle.build.clone(),
                        interrupted: Box::new(interrupted),
                        reason,
                    });
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

    use super::*;

    const APP: &str = "Freefall.app";
    const PACKAGE: &[u8] = b"app bundle";
    const OLD: &str = "26.1226.1100";
    const NEW: &str = "26.1226.1200";

    fn bundle() -> Bundle {
        Bundle { id: "dev.freefall.app".into(), build: NEW.into() }
    }

    async fn stalled_upload(accepted: usize, installed_after_upload: &str) -> (Result<(), IdeviceError>, String) {
        let installed = Cell::new(OLD);
        let start = Instant::now();
        let (progress, mut last) = watch::channel(start);
        let (mac, mut phone) = duplex(64);
        let mut mac = TransferStream { stream: Box::new(mac), progress };
        let sender = async {
            for byte in PACKAGE {
                mac.write_all(&[*byte]).await?;
                mac.read_u8().await?;
            }
            mac.read_u8().await?;
            Ok(())
        };
        let receiver = async {
            for byte in &PACKAGE[..accepted] {
                sleep(IDLE / 2).await;
                assert_eq!(phone.read_u8().await.expect("a byte from the Mac"), *byte);
                phone.write_u8(1).await.expect("acknowledge the byte");
            }
            if accepted == PACKAGE.len() {
                installed.set(installed_after_upload);
            }
            std::future::pending::<()>().await;
        };
        let result = tokio::select! {
            result = with_progress(sender, &mut last) => result,
            () = receiver => panic!("the phone's transfer line stays silent"),
        };
        assert_eq!(start.elapsed(), (IDLE / 2) * u32::try_from(accepted).expect("a short package") + IDLE);
        assert!(matches!(result, Err(IdeviceError::Timeout)));
        (result, installed.get().into())
    }

    #[tokio::test(start_paused = true)]
    async fn the_last_byte_arrives_and_the_build_is_confirmed_on_a_new_connection() {
        let (transfer, installed) = stalled_upload(PACKAGE.len(), NEW).await;
        assert!(confirm(Path::new(APP), &bundle(), transfer, async || Ok(Some(installed))).await.is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn the_last_byte_never_arrives_and_the_old_build_is_still_on_the_phone() {
        let (transfer, installed) = stalled_upload(PACKAGE.len() - 1, NEW).await;
        let result = confirm(Path::new(APP), &bundle(), transfer, async || Ok(Some(installed))).await;
        assert!(matches!(result, Err(SetupError::WrongBuild { found, .. }) if found.contains(OLD)));
    }

    #[tokio::test(start_paused = true)]
    async fn all_bytes_arrive_but_the_phone_still_lists_the_old_build() {
        let (transfer, installed) = stalled_upload(PACKAGE.len(), OLD).await;
        let result = confirm(Path::new(APP), &bundle(), transfer, async || Ok(Some(installed))).await;
        assert!(matches!(result, Err(SetupError::WrongBuild { found, .. }) if found.contains(OLD)));
    }

    #[tokio::test(start_paused = true)]
    async fn the_outcome_is_unknown_if_the_phone_cannot_report_its_build() {
        let (transfer, _) = stalled_upload(PACKAGE.len(), NEW).await;
        let result =
            confirm(Path::new(APP), &bundle(), transfer, async || Err("the new address did not answer".into())).await;
        assert!(matches!(result, Err(SetupError::Unconfirmed { .. })));
    }
}
