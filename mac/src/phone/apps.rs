//! Which apps there are, and bringing one to the front.

use std::collections::HashMap;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use idevice::core_device::AppServiceClient;
use idevice::installation_proxy::InstallationProxyClient;
use idevice::{IdeviceError, RsdService};
use plist::{Dictionary, Value};

use super::{Coming, Phone, PhoneError, dictionary, from};
use crate::ax::{self, AxError, ObjectRef};
use crate::core::catalog::App;
use crate::core::screen::HOME_SCREEN;

/// Whoever has to wait longer to hear which app is in front opens it.
const TIME_TO_SAY_WHICH: Duration = Duration::from_millis(200);

/// How long an app may take to say anything at all.
const LONGEST_START: Duration = Duration::from_secs(5);
/// How long it may be read before iOS says that it is in front. None took longer than 1.5 s.
const LONGEST_WAY: Duration = Duration::from_millis(2500);
const BETWEEN_LOOKS: Duration = Duration::from_millis(20);

/// An empty property list, for launches without special options.
const NO_OPTIONS: &[u8] = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict/></plist>";

impl Phone {
    /// Brings an app to the front, at a link inside it if one is given. Returns its process.
    pub async fn open(&mut self, bundle_id: &str, link: Option<&str>) -> Result<i64, PhoneError> {
        self.expect(None);
        // while apps change places questions get stuck behind a tree, and nobody else sorts the sessions out during a job
        if self.companion.has_left() {
            self.settle().await;
        }
        if link.is_none()
            && let Some(process) = self.is_open(bundle_id).await
        {
            return Ok(process);
        }
        let mut options = vec![
            ("arguments", Value::Array(Vec::new())),
            ("environmentVariables", dictionary(Vec::new())),
            ("standardIOUsesPseudoterminals", true.into()),
            ("startStopped", false.into()),
            ("terminateExisting", false.into()),
            ("user", dictionary(vec![("active", true.into())])),
            ("platformSpecificOptions", Value::Data(NO_OPTIONS.to_vec())),
        ];
        options.extend(link.map(|link| ("payloadURL", dictionary(vec![("relative", link.into())]))));
        let name = dictionary(vec![("bundleIdentifier", dictionary(vec![("_0", bundle_id.into())]))]);
        let request = [("applicationSpecifier", name), ("options", dictionary(options)), ("standardIOIdentifiers", dictionary(Vec::new()))];
        let request = request.into_iter().map(|(key, value)| (key.to_owned(), value)).collect();
        let answer = self.apps.invoke_with_plist("com.apple.coredevice.feature.launchapplication", request).await.map_err(from("app service"))?;
        let process = answer.as_dictionary().and_then(|answer| answer.get("processToken")).and_then(|token| token.as_dictionary());
        let pid = process.and_then(|token| token.get("processIdentifier")).and_then(|pid| pid.as_signed_integer());
        let process = pid.ok_or_else(|| from("app service")(IdeviceError::UnexpectedResponse("no process in the launch answer".into())))?;
        self.opened = Some((bundle_id.to_owned(), process));
        Ok(process)
    }

    /// Brings an app to the front and returns as soon as it can be read and pressed. The app itself answers 0.2 to 0.6 s after it was
    /// asked for, and iOS says only 0.4 to 0.7 s later that it is in front (measured on the phone 2026-12-26, twelve apps, none hung).
    pub async fn go_to(&mut self, bundle_id: &str) -> Result<(), PhoneError> {
        // it was sent for while he was still speaking, and iOS does not say yet that it is in front
        if on_its_way(self.opened.as_ref(), self.coming(), bundle_id, Instant::now()).is_some() {
            return Ok(());
        }
        let process = self.open(bundle_id, None).await?;
        self.expect(Some(Coming { process, until: Instant::now() + LONGEST_START }));
        while self.coming().is_some() {
            if self.answers(process).await {
                // from now on it is only a matter of what iOS shows meanwhile
                self.expect(self.coming().map(|coming| Coming { until: Instant::now() + LONGEST_WAY, ..coming }));
                return Ok(());
            }
            self.root().await.ok();
            tokio::time::sleep(BETWEEN_LOOKS).await;
        }
        Ok(())
    }

    /// Whether an app has something on its page by now.
    async fn answers(&self, process: i64) -> bool {
        let look = async { ax::look_at(self.eyes(), ax::app_by_process(self.eyes(), process).await?).await };
        look.await.is_ok_and(|app: ax::Element| !app.children.is_empty())
    }

    /// What is to be read: the app that is on its way, or whatever is in front.
    pub async fn root(&self) -> Result<ObjectRef, AxError> {
        let Some(coming) = self.coming() else { return ax::front_app(self.eyes()).await };
        let (front, app) = tokio::join!(ax::front_app(self.eyes()), ax::app_by_process(self.eyes(), coming.process));
        // something else may be in front for good, such as a question of iOS
        if Instant::now() > coming.until || front.as_ref().is_ok_and(|front| front.pid == coming.process) {
            self.expect(None);
            return front;
        }
        app
    }

    /// Waits until the app that was sent for is in front. A finger and a keyboard reach whatever is there, not the app they are meant for.
    pub async fn be_there(&self) {
        while self.coming().is_some() && self.root().await.is_ok() && self.coming().is_some() {
            tokio::time::sleep(BETWEEN_LOOKS).await;
        }
    }

    fn coming(&self) -> Option<Coming> {
        *self.coming.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn expect(&self, coming: Option<Coming>) {
        *self.coming.lock().unwrap_or_else(PoisonError::into_inner) = coming;
    }

    /// The process of an app that was opened last and is still in front. An app opens while its name is still being said, and
    /// iOS takes 0.6 s once more to bring to the front what is there already; the screen reader says in 0.03 s that it is.
    /// The home screen has more than one page to come back from, so it is always asked for.
    async fn is_open(&self, bundle_id: &str) -> Option<i64> {
        let (_, process) = self.opened.as_ref().filter(|(opened, _)| opened == bundle_id && opened != HOME_SCREEN)?;
        let in_front = tokio::time::timeout(TIME_TO_SAY_WHICH, ax::front_app(self.eyes())).await;
        in_front.is_ok_and(|app| app.is_ok_and(|app| app.pid == *process)).then_some(*process)
    }

    pub async fn apps(&mut self) -> Result<Vec<App>, PhoneError> {
        let mut service = AppServiceClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(from("app service"))?;
        let apps = service.list_apps(false, true, false, false, true).await.map_err(from("app service"))?;
        let mut schemes = self.schemes().await.map_err(from("list of links"))?;
        let app = |bundle_id: String, name| App { schemes: schemes.remove(&bundle_id).unwrap_or_default(), bundle_id, name };
        Ok(apps.into_iter().filter(|app| !app.is_hidden).map({
            let mut app = app;
            move |found| app(found.bundle_identifier, found.name)
        }).collect())
    }

    /// How the links begin that each app takes as its own, by bundle id.
    async fn schemes(&mut self) -> Result<HashMap<String, Vec<String>>, IdeviceError> {
        let own = |app: &Value| -> Vec<String> {
            let types = app.as_dictionary().and_then(|app| app.get("CFBundleURLTypes")).and_then(Value::as_array);
            let lists = types.into_iter().flatten().filter_map(|kind| kind.as_dictionary()?.get("CFBundleURLSchemes")?.as_array());
            lists.flatten().filter_map(|scheme| scheme.as_string().map(str::to_owned)).collect()
        };
        Ok(self.look_up(&["CFBundleIdentifier", "CFBundleURLTypes"]).await?.iter().map(|(bundle_id, app)| (bundle_id.clone(), own(app))).collect())
    }

    /// What iOS knows about every app that is installed, also about those whose program it has put away for now. Asked for
    /// everything, it sends megabytes.
    pub(super) async fn look_up(&mut self, attributes: &[&str]) -> Result<Dictionary, IdeviceError> {
        let mut service = InstallationProxyClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await?;
        let attributes = attributes.iter().map(|name| Value::from(*name)).collect();
        let options = dictionary(vec![("ApplicationType", "Any".into()), ("ShowPlaceholders", true.into()), ("ReturnAttributes", Value::Array(attributes))]);
        let mut request = Vec::new();
        dictionary(vec![("Command", "Lookup".into()), ("ClientOptions", options)]).to_writer_xml(&mut request)?;
        let length = u32::try_from(request.len()).unwrap_or_default().to_be_bytes();
        service.idevice.send_raw(&[&length[..], &request].concat()).await?;
        let length = service.idevice.read_raw(4).await?;
        let length = <[u8; 4]>::try_from(length).map(u32::from_be_bytes).unwrap_or_default();
        let answer: Value = plist::from_bytes(&service.idevice.read_raw(length as usize).await?)?;
        let apps = answer.into_dictionary().and_then(|mut answer| answer.remove("LookupResult")).and_then(Value::into_dictionary);
        apps.ok_or_else(|| IdeviceError::UnexpectedResponse("no list of apps in the answer".into()))
    }
}

/// The process of this app if it was opened last, has answered and is only not in front yet. Sent for once more, it would come 0.6 s later.
fn on_its_way(opened: Option<&(String, i64)>, coming: Option<Coming>, bundle_id: &str, now: Instant) -> Option<i64> {
    let (_, process) = opened.filter(|(opened, _)| opened == bundle_id)?;
    coming.filter(|coming| coming.process == *process && now < coming.until).map(|coming| coming.process)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_on_its_way_is_not_sent_for_twice() {
        let (now, opened) = (Instant::now(), ("com.example.app".to_owned(), 7));
        let coming = |process, until| Some(Coming { process, until });
        let soon = now + LONGEST_WAY;
        assert_eq!(on_its_way(Some(&opened), coming(7, soon), "com.example.app", now), Some(7));
        assert_eq!(on_its_way(Some(&opened), coming(7, soon), "com.example.other", now), None, "another app");
        assert_eq!(on_its_way(Some(&opened), coming(8, soon), "com.example.app", now), None, "another one has been sent for since");
        assert_eq!(on_its_way(Some(&opened), coming(7, now), "com.example.app", now), None, "it did not come");
        assert_eq!(on_its_way(Some(&opened), None, "com.example.app", now), None, "iOS knows better which app is in front");
        assert_eq!(on_its_way(None, coming(7, soon), "com.example.app", now), None);
    }
}
