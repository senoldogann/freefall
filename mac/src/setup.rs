//! Makes Freefall a part of this Mac: started at login, running all the time, reaching the phone without a cable.

use std::path::{Path, PathBuf};
use std::process::Command;

use plist::{Dictionary, Value};

use idevice::IdeviceError;
use idevice::utils::installation::upgrade_package_with_callback_rsd;

use crate::remote;
use crate::store::{self, StoreError};
use crate::way::{self, Kind, Way, WayError};

const LABEL: &str = "dev.freefall.service";

#[derive(Debug, thiserror::Error)]
pub enum SetupError {
    #[error("cannot write {path}: {source}")]
    File { path: PathBuf, source: std::io::Error },
    #[error("cannot write the service description: {0}")]
    Description(#[from] plist::Error),
    #[error("launchctl {0} failed")]
    Launch(&'static str),
    #[error("cannot keep {path} out of backups: tmutil said {said:?}")]
    Backup { path: PathBuf, said: String },
    #[error(transparent)]
    Way(#[from] WayError),
    #[error("the phone does not let this Mac be introduced: {0}")]
    Introduce(#[from] IdeviceError),
    #[error("the phone did not take {app}: {source}")]
    Deliver { app: PathBuf, source: IdeviceError },
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Copies this program to a place where rebuilding does not disturb it and has macOS keep it running.
pub async fn install(udid: &str) -> Result<(), SetupError> {
    // a phone that knows this Mac does not have to be there, so a new version can be installed while its owner is away
    if store::introduction(udid).is_none() {
        let (door, kind) = Way::new(udid, None).door().await?;
        // a phone that answers over the network allows it already
        if kind == Kind::Cable {
            way::allow_network(&door).await?;
        }
        store::keep_introduction(udid, &remote::introduce(door.as_ref()).await?)?;
    }
    let (folder, agent) = (store::folder(), agent());
    let program = folder.join("freefall");
    // what can be refused comes first, so that it does not cost him the version that runs
    write(&folder, |folder| std::fs::create_dir_all(folder))?;
    keep_out_of_backups(&folder)?;
    let seal = store::seal()?;
    // it cannot be replaced while it runs; not running yet is fine
    let _ = launchctl("bootout", &agent);
    let here = std::env::current_exe().map_err(|source| SetupError::File { path: program.clone(), source })?;
    if here != program {
        write(&program, |program| std::fs::copy(&here, program).map(drop))?;
    }
    store::seal_up(&folder, &seal)?;
    describe(&program, &home().join("Library/Logs/Freefall.log"), udid).to_file_xml(&agent)?;
    if !launchctl("bootstrap", &agent) {
        return Err(SetupError::Launch("bootstrap"));
    }
    Ok(())
}

/// Puts an app that was built on this Mac on the phone, over the way that the service takes: Apple's own tools know only the
/// cable and the network at home. What the app keeps stays. The service has to be stopped meanwhile.
pub async fn put(udid: &str, app: &Path) -> Result<(), SetupError> {
    let mut route = Way::new(udid, store::anywhere(udid)?).open().await?;
    let tell = |(percent, ()): (u64, ())| async move { eprint!("\r{percent} %") };
    let put = upgrade_package_with_callback_rsd(&mut route.tunnel, &mut route.services, app, None, tell, ()).await;
    eprintln!();
    put.map_err(|source| SetupError::Deliver { app: app.to_owned(), source })
}

/// Opening apps, the keyboard, the clipboard and pictures come from an image that Xcode puts on the phone, not from iOS.
/// Asking what is in it puts it there again, if the phone is unlocked.
pub async fn bring_tools_back(udid: &str) -> bool {
    let asked = tokio::process::Command::new("xcrun").args(["devicectl", "device", "info", "ddiServices", "--device", udid]).output().await;
    asked.is_ok_and(|asked| asked.status.success())
}

pub fn uninstall() -> Result<(), SetupError> {
    let agent = agent();
    let _ = launchctl("bootout", &agent);
    write(&agent, |agent| std::fs::remove_file(agent))
}

/// Makes room for a version from before there were sealed files, which is to be installed next. It would start without plans
/// and habits otherwise.
pub fn go_back() -> Result<(), SetupError> {
    let seal = store::seal()?;
    let _ = launchctl("bootout", &agent());
    Ok(store::unseal(&store::folder(), &seal)?)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

fn agent() -> PathBuf {
    home().join("Library/LaunchAgents").join(format!("{LABEL}.plist"))
}

fn write(path: &Path, work: impl Fn(&Path) -> std::io::Result<()>) -> Result<(), SetupError> {
    work(path).map_err(|source| SetupError::File { path: path.to_owned(), source })
}

/// What the owner has forgotten must not live on in a backup.
fn keep_out_of_backups(folder: &Path) -> Result<(), SetupError> {
    let output = Command::new("tmutil").arg("addexclusion").arg(folder).output().map_err(|source| SetupError::File { path: folder.to_owned(), source })?;
    if output.status.success() { Ok(()) } else { Err(SetupError::Backup { path: folder.to_owned(), said: String::from_utf8_lossy(&output.stderr).trim().to_owned() }) }
}

fn launchctl(verb: &str, agent: &Path) -> bool {
    let Ok(id) = Command::new("id").arg("-u").output() else { return false };
    let domain = format!("gui/{}", String::from_utf8_lossy(&id.stdout).trim());
    Command::new("launchctl").arg(verb).arg(domain).arg(agent).output().is_ok_and(|output| output.status.success())
}

fn describe(program: &Path, log: &Path, udid: &str) -> Value {
    let text = |path: &Path| Value::String(path.to_string_lossy().into_owned());
    let arguments = [text(program), "serve".into(), "--phone".into(), udid.into()];
    // claude is found the way the owner's shell finds it
    let path = Dictionary::from_iter([("PATH".to_owned(), Value::String(std::env::var("PATH").unwrap_or_default()))]);
    Value::Dictionary(Dictionary::from_iter([
        ("Label".to_owned(), LABEL.into()),
        ("ProgramArguments".to_owned(), Value::Array(arguments.to_vec())),
        ("EnvironmentVariables".to_owned(), Value::Dictionary(path)),
        ("RunAtLoad".to_owned(), true.into()),
        ("KeepAlive".to_owned(), true.into()),
        ("ProcessType".to_owned(), "Interactive".into()),
        ("StandardOutPath".to_owned(), text(log)),
        ("StandardErrorPath".to_owned(), text(log)),
    ]))
}
