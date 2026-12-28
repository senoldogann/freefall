//! Apple's developer image, without which iOS shows nobody its developer services. An update of iOS takes it away. Xcode brings it to a phone on a
//! Mac; here the phone brings it to itself, over its own tunnel (`ios/Route/DeveloperImage.swift`).
//!
//! The image is one for all phones and signed by Apple; iOS mounts it only with a ticket that Apple makes out for this very phone. What is small of
//! it lies beside this file, taken from Xcode 27.1 (iOS_DDI, build 27C47); the disk itself is fetched and has to be byte for byte the one that the
//! identity names. How it is done was learned from pymobiledevice3 and Mobile Dive (Apache-2.0).

use std::time::Duration;

use idevice::cryptexd::{CLIENT_VERSION, Cryptex1Assets, CryptexInstallRequest, CryptexdClient, installed_ddi};
use idevice::tss::TSSRequest;
use idevice::xpc::{Dictionary, XPCObject};
use idevice::{IdeviceError, ReadWrite, RemoteXpcClient, RsdService};
use sha2::{Digest, Sha384};

use crate::remote::device_error;
use crate::way::Route;

const IDENTITY: &[u8] = include_bytes!("image/identity.plist");
const TRUSTCACHE: &[u8] = include_bytes!("image/trustcache");
const INFO: &[u8] = include_bytes!("image/cryptex_info");
const VOLUME: &[u8] = include_bytes!("image/root_hash");
/// Listed only while the image is there.
const SHOWS_IT: &str = "com.apple.coredevice.appservice";

/// What is not a part of the image in a request for a ticket. The library keeps what it has put together to itself, so it is taken out by name.
const ASKED: [&str; 16] = [
    "@HostPlatformInfo", "@VersionInfo", "@UUID", "@Cryptex1,Ticket", "Cryptex1,ChipID", "Cryptex1,ProductClass", "Cryptex1,Type", "Cryptex1,SubType", "Cryptex1,UseProductClass",
    "Cryptex1,NonceDomain", "Cryptex1,Version", "Cryptex1,PreauthorizationVersion", "Cryptex1,Nonce", "Cryptex1,ProductionMode", "Cryptex1,UDID", "Cryptex1,UniqueTagList",
];

/// Fixed words, because they are written into the log.
#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("the phone does not do it: {0}")]
    Phone(String),
    #[error("what lies beside the program is broken: {0}")]
    Broken(&'static str),
    #[error("this is not Apple's image")]
    Foreign,
    #[error("the phone did not answer within {0:?}")]
    Slow(Duration),
}

impl From<IdeviceError> for ImageError {
    fn from(error: IdeviceError) -> Self {
        Self::Phone(device_error(&error))
    }
}

/// So often and with this pause iOS is asked whether the services of an image that was just mounted have come.
const LOOKS: usize = 20;
const BETWEEN_LOOKS: Duration = Duration::from_millis(250);

fn is_listed(route: &Route) -> bool {
    route.services.services.contains_key(SHOWS_IT)
}

/// What Apple has to be asked for a ticket with, or nothing if the image is there. iOS has told that when it let us in, so it costs nothing then.
pub async fn missing(route: &mut Route) -> Result<Option<Vec<u8>>, ImageError> {
    if is_listed(route) {
        return Ok(None);
    }
    // a Mac may have brought it since
    route.read_services().await?;
    if is_listed(route) {
        return Ok(None);
    }
    if installed_ddi(&mut route.tunnel, &mut route.services).await?.is_some() {
        return Err(ImageError::Phone("the image is there, but not its services".into()));
    }
    question(route).await.map(Some)
}

fn identity() -> Result<plist::Dictionary, ImageError> {
    plist::from_bytes(IDENTITY).map_err(|_| ImageError::Broken("identity"))
}

/// Everything but the disk.
fn assets() -> Result<Cryptex1Assets, ImageError> {
    Ok(Cryptex1Assets::from_parts(Vec::new(), TRUSTCACHE.to_vec(), INFO.to_vec(), VOLUME.to_vec(), identity()?))
}

async fn client(route: &mut Route) -> Result<CryptexdClient<Box<dyn ReadWrite>>, IdeviceError> {
    CryptexdClient::connect_rsd(&mut route.tunnel, &mut route.services).await
}

/// It names this phone, as every request of Xcode's does.
async fn question(route: &mut Route) -> Result<Vec<u8>, ImageError> {
    let assets = assets()?;
    let phone = client(route).await?.read_personalization_identifiers().await?;
    let nonce = client(route).await?.cryptex_nonce(assets.nonce_domain()?).await?;
    asked(&assets.build_identity, &phone, &nonce)
}

fn asked(identity: &plist::Dictionary, phone: &plist::Dictionary, nonce: &[u8]) -> Result<Vec<u8>, ImageError> {
    let mut whole = TSSRequest::new();
    whole.add_cryptex1_tags(identity, phone, nonce)?;
    let signed = identity.get("Manifest").and_then(plist::Value::as_dictionary).ok_or(ImageError::Broken("manifest"))?;
    let is_signed = |part: &plist::Value| part.as_dictionary().and_then(|part| part.get("Info")?.as_dictionary()?.get("Personalize")?.as_boolean()) == Some(true);
    let parts = signed.iter().filter(|(_, part)| is_signed(part)).map(|(name, _)| name.as_str());
    let mut question = plist::Dictionary::new();
    for name in ASKED.into_iter().chain(parts) {
        question.insert(name.to_owned(), whole.remove(name).ok_or(ImageError::Broken("question"))?);
    }
    let mut written = Vec::new();
    plist::Value::Dictionary(question).to_writer_xml(&mut written).map_err(|_| ImageError::Broken("question"))?;
    Ok(written)
}

/// Mounts the image, with the ticket Apple has made out for it.
///
/// The tunnel may take 50 MB in all and the disk has 20. The library makes one copy of it for the way; so whoever calls has it mapped, and nothing
/// here holds a second one.
pub async fn mount(route: &mut Route, disk: &[u8], ticket: &[u8]) -> Result<(), ImageError> {
    if !is_apples(disk)? {
        return Err(ImageError::Foreign);
    }
    let assets = assets()?;
    let request = CryptexInstallRequest::new(Vec::new(), assets.trustcache.clone(), ticket.to_vec(), assets.info.clone(), assets.volumehash.clone(), assets.cryptex1_properties()?);
    let parts: [(&str, &[u8]); 5] = [("image", disk), ("trustcache", &request.trustcache), ("im4m", &request.im4m), ("info", &request.info), ("volumehash", &request.volumehash)];
    let port = route.services.services.get(CryptexdClient::<Box<dyn ReadWrite>>::rsd_service_name().as_ref()).ok_or(IdeviceError::ServiceNotFound)?.port;
    let stream = route.tunnel.connect(port).await.map_err(IdeviceError::from)?;
    let mut line = RemoteXpcClient::new(Box::new(stream) as Box<dyn ReadWrite>).await?;
    line.do_handshake().await?;
    line.send_object(announcement(&request, &parts), true).await?;
    for (number, (_, part)) in (1..).zip(parts) {
        line.send_file_transfer(number, part).await?;
    }
    let reply = line.recv().await?;
    let reply = reply.as_dictionary().ok_or(ImageError::Phone("its reply is not a list".into()))?;
    if reply.contains_key("cferr") || reply.get("error").and_then(plist::Value::as_signed_integer).unwrap_or(0) != 0 {
        let error = reply.get("cferr").and_then(plist::Value::as_dictionary);
        let domain = error.and_then(|error| error.get("cferr_domain")?.as_string()).unwrap_or("no domain");
        let code = error.map_or_else(|| reply.get("error"), |error| error.get("cferr_code")).and_then(plist::Value::as_signed_integer);
        return Err(ImageError::Phone(format!("it refuses the image: {domain} {}", code.map_or_else(|| "without a number".to_owned(), |code| code.to_string()))));
    }
    for _ in 0..LOOKS {
        route.read_services().await?;
        if is_listed(route) {
            return Ok(());
        }
        tokio::time::sleep(BETWEEN_LOOKS).await;
    }
    Err(ImageError::Phone("the image was taken, but its services do not come".into()))
}

/// Whether these are the bytes that the identity names.
fn is_apples(disk: &[u8]) -> Result<bool, ImageError> {
    let identity = identity()?;
    let digest = |name: &str| identity.get("Manifest")?.as_dictionary()?.get(name)?.as_dictionary()?.get("Digest")?.as_data();
    Ok(digest("Cryptex1,GenericDmg").ok_or(ImageError::Broken("digest"))? == &Sha384::digest(disk)[..])
}

/// As the library writes it (`CryptexdClient::install`), but the disk does not have to be in its hands for that.
fn announcement(request: &CryptexInstallRequest, parts: &[(&str, &[u8])]) -> XPCObject {
    let mut wishes = Dictionary::new();
    wishes.insert("auth".into(), XPCObject::UInt64(request.auth));
    wishes.insert("client-version".into(), XPCObject::UInt64(CLIENT_VERSION));
    wishes.insert("cryptex1-properties".into(), XPCObject::Dictionary(request.cryptex1_properties.clone()));
    wishes.insert("image-type-index".into(), XPCObject::Int64(request.image_type_index));
    wishes.insert("nonce-persistence".into(), XPCObject::UInt64(request.nonce_persistence));
    wishes.insert("persistence".into(), XPCObject::UInt64(request.persistence));
    for (number, (name, part)) in (1..).zip(parts) {
        let size = Dictionary::from_iter([("s".to_owned(), XPCObject::UInt64(part.len() as u64))]);
        wishes.insert((*name).to_owned(), XPCObject::FileTransfer { msg_id: number, data: Box::new(XPCObject::Dictionary(size)) });
    }
    XPCObject::Dictionary(Dictionary::from_iter([("routine".to_owned(), XPCObject::String("install".into())), ("argv".to_owned(), XPCObject::Dictionary(wishes))]))
}

/// Takes the image away, to see that it comes back. Only for a trial (`mac/src/bin/lab.rs`).
pub async fn take_off(route: &mut Route) -> Result<bool, ImageError> {
    let Some(there) = installed_ddi(&mut route.tunnel, &mut route.services).await? else { return Ok(false) };
    client(route).await?.uninstall(&there.identifier, Some(&there.version)).await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_lies_here_belongs_together() {
        let identity = identity().expect("a list");
        let manifest = identity.get("Manifest").and_then(plist::Value::as_dictionary).expect("parts");
        for (name, part) in [("Cryptex1,GenericTrustCache", TRUSTCACHE), ("Cryptex1,CryptexInfoPlist", INFO), ("Cryptex1,GenericVolume", VOLUME)] {
            let digest = manifest.get(name).and_then(|part| part.as_dictionary()?.get("Digest")?.as_data());
            assert_eq!(digest, Some(&Sha384::digest(part)[..]), "{name}");
        }
        assert!(!is_apples(b"something else").expect("a digest"));
        assert!(String::from_utf8_lossy(INFO).contains("com.apple.MobileAsset.DDI"));
        assert!(assets().expect("a list").cryptex1_properties().is_ok());
    }

    #[test]
    fn apple_is_asked_for_the_three_small_parts_and_told_which_phone() {
        let phone = plist::Dictionary::from_iter([("img4_chip_cpro", plist::Value::from(true)), ("img4_chip_chip", 0x8150_u64.into()), ("img4_chip_ecid", 0x1122_u64.into())]);
        let question = asked(&identity().expect("a list"), &phone, &[7; 32]).expect("a question");
        let question: plist::Dictionary = plist::from_bytes(&question).expect("a list");
        assert_eq!(question.get("Cryptex1,Nonce").and_then(plist::Value::as_data), Some(&[7; 32][..]));
        assert_eq!(question.get("Cryptex1,UDID").and_then(plist::Value::as_data), Some(&[0, 0, 0, 0, 0, 0, 0x81, 0x50, 0, 0, 0, 0, 0, 0, 0x11, 0x22][..]));
        let parts: Vec<_> = ["Cryptex1,GenericDmg", "Cryptex1,GenericTrustCache", "Cryptex1,CryptexInfoPlist", "Cryptex1,GenericVolume"].into_iter().filter(|part| question.contains_key(part)).collect();
        assert_eq!(parts, ["Cryptex1,GenericTrustCache", "Cryptex1,CryptexInfoPlist", "Cryptex1,GenericVolume"]);
    }
}
