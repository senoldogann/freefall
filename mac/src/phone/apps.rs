//! Which apps there are, and bringing one to the front.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use idevice::core_device::AppServiceClient;
use idevice::installation_proxy::InstallationProxyClient;
use idevice::{IdeviceError, RsdService};
use plist::{Dictionary, Value};

use super::{Coming, Phone, PhoneError, dictionary, from};
use crate::ax::{self, AxError, ObjectRef, Translator};
use crate::core::catalog::App;
use crate::core::guard;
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
        self.know(bundle_id, process);
        Ok(process)
    }

    /// Brings an app to the front and returns as soon as it can be read and pressed. The app itself answers 0.2 to 0.6 s after it was
    /// asked for, and iOS says only 0.4 to 0.7 s later that it is in front (measured on the phone 2026-12-26, twelve apps, none hung).
    pub async fn go_to(&mut self, bundle_id: &str) -> Result<(), PhoneError> {
        // it was sent for while he was still speaking, and iOS does not say yet that it is in front
        if still_comes(self.eyes(), self.opened.as_ref(), self.coming(), &self.others, bundle_id).await {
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

    /// Waits until the app that was sent for is in front, if one is still on its way.
    pub async fn arrives(&self) -> Result<(), PhoneError> {
        arrives(self.eyes(), &self.coming).await
    }

    /// For a finger and the keyboard, which reach whatever is in front and not the app they are meant for.
    pub async fn is_reached(&self) -> Result<(), PhoneError> {
        is_reached(self.eyes(), &self.coming, &self.others).await
    }

    /// Remembers whose process this is, for `still_comes` and `is_reached`.
    pub(crate) fn know(&self, bundle_id: &str, process: i64) {
        if ![guard::OWN, ""].contains(&bundle_id) {
            self.others.lock().unwrap_or_else(PoisonError::into_inner).insert(process);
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

/// Whether this app was sent for and needs not be sent for again. Ours may have come over it by a button of the phone, so an app that is known to be
/// another one has to be in front. That one is not asked for its name: whoever is just leaving falls asleep in the middle of the answer, and
/// everybody behind it waits.
async fn still_comes(eyes: &impl Translator, opened: Option<&(String, i64)>, coming: Option<Coming>, others: &Mutex<HashSet<i64>>, bundle_id: &str) -> bool {
    if on_its_way(opened, coming, bundle_id, Instant::now()).is_none() {
        return false;
    }
    let in_front = tokio::time::timeout(TIME_TO_SAY_WHICH, ax::front_app(eyes)).await;
    in_front.is_ok_and(|app| app.is_ok_and(|app| others.lock().unwrap_or_else(PoisonError::into_inner).contains(&app.pid)))
}

/// Waits for the app that is coming, if there is one. One that did not come is still expected afterwards, until somebody reads what is there instead,
/// or the next finger would land on that.
async fn arrives(eyes: &impl Translator, expected: &Mutex<Option<Coming>>) -> Result<(), PhoneError> {
    let Some(coming) = *expected.lock().unwrap_or_else(PoisonError::into_inner) else { return Ok(()) };
    while !ax::front_app(eyes).await.is_ok_and(|app| app.pid == coming.process) {
        if Instant::now() > coming.until {
            return Err(PhoneError::NotInFront);
        }
        tokio::time::sleep(BETWEEN_LOOKS).await;
    }
    *expected.lock().unwrap_or_else(PoisonError::into_inner) = None;
    Ok(())
}

/// Whether a finger reaches an app that is not ours. That an app has come says nothing about now: ours comes over it when he ends a sentence by a
/// button of the phone, and that can be long after the app was read in front. Whoever does not answer, or is not known, may be ours.
async fn is_reached(eyes: &impl Translator, expected: &Mutex<Option<Coming>>, others: &Mutex<HashSet<i64>>) -> Result<(), PhoneError> {
    if expected.lock().unwrap_or_else(PoisonError::into_inner).is_some() {
        return arrives(eyes, expected).await;
    }
    let in_front = ax::front_app(eyes).await;
    let is_another = in_front.is_ok_and(|app| others.lock().unwrap_or_else(PoisonError::into_inner).contains(&app.pid));
    if is_another { Ok(()) } else { Err(PhoneError::NotInFront) }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::ax::archive::{Data, Request, Response};

    const HIS: i64 = 3;
    const SENT_FOR: i64 = 7;
    const OURS: i64 = 9;

    /// Says which process is in front, one after the other, and the last one from then on. `None`: it is stuck.
    struct Eyes(&'static [Option<i64>], AtomicUsize);

    impl Translator for Eyes {
        async fn ask(&self, request: Request) -> Result<Response, AxError> {
            let asked = self.1.fetch_add(1, Ordering::SeqCst);
            let Some(pid) = self.0[asked.min(self.0.len() - 1)] else { return std::future::pending().await };
            let fields = HashMap::from([("pid".into(), Data::Int(pid.into())), ("objectID".into(), Data::Int(1)), ("isApplicationElement".into(), Data::Bool(true))]);
            Ok(Response { kind: request.kind, notification: 0, error: 0, object: None, result: Data::Object { class: "AXPTranslationObject".into(), fields } })
        }
    }

    /// He names an app, it opens early, and a button of the phone brings ours over it.
    #[tokio::test(start_paused = true)]
    async fn an_app_is_sent_for_again_if_ours_may_be_in_front() {
        let (others, opened) = (Mutex::new(HashSet::from([HIS, SENT_FOR])), ("com.example.app".to_owned(), SENT_FOR));
        let coming = Some(Coming { process: SENT_FOR, until: Instant::now() + LONGEST_WAY });
        for (in_front, comes) in [(&[Some(HIS)], true), (&[Some(SENT_FOR)], true), (&[Some(OURS)], false), (&[None], false)] {
            let eyes = Eyes(in_front, AtomicUsize::new(0));
            assert_eq!(still_comes(&eyes, Some(&opened), coming, &others, "com.example.app").await, comes, "{in_front:?}");
            assert_eq!(eyes.1.into_inner(), 1, "one question");
        }
        let eyes = Eyes(&[Some(HIS)], AtomicUsize::new(0));
        assert!(!still_comes(&eyes, None, None, &others, "com.example.app").await);
        assert_eq!(eyes.1.into_inner(), 0, "nothing is asked for an app that was not sent for");
    }

    #[tokio::test]
    async fn a_finger_waits_for_the_app_and_does_not_land_on_what_is_there_instead() {
        let expected = |time| Mutex::new(Some(Coming { process: SENT_FOR, until: Instant::now() + time }));
        let (eyes, soon) = (Eyes(&[Some(HIS), Some(HIS), Some(SENT_FOR)], AtomicUsize::new(0)), expected(LONGEST_WAY));
        assert!(arrives(&eyes, &soon).await.is_ok() && soon.lock().expect("whole").is_none());
        assert_eq!(eyes.1.into_inner(), 3);
        for instead in [&[Some(OURS)], &[Some(HIS)]] {
            let (eyes, never) = (Eyes(instead, AtomicUsize::new(0)), expected(BETWEEN_LOOKS));
            for _ in 0..2 {
                assert!(matches!(arrives(&eyes, &never).await, Err(PhoneError::NotInFront)), "{instead:?}: nobody has looked meanwhile");
            }
        }
    }

    /// The app came and was read, he went on speaking and ended the sentence by a button of the phone, which brings ours over it.
    #[tokio::test]
    async fn a_finger_does_not_land_in_our_app_that_came_after_the_one_he_named() {
        let (others, expected) = (Mutex::new(HashSet::from([HIS, SENT_FOR])), Mutex::new(Some(Coming { process: SENT_FOR, until: Instant::now() + LONGEST_WAY })));
        let eyes = Eyes(&[Some(HIS), Some(SENT_FOR), Some(SENT_FOR), Some(OURS), Some(HIS)], AtomicUsize::new(0));
        assert!(is_reached(&eyes, &expected, &others).await.is_ok(), "it waits for the app");
        assert_eq!(eyes.1.load(Ordering::SeqCst), 2);
        assert!(is_reached(&eyes, &expected, &others).await.is_ok(), "the app is still there");
        assert!(matches!(is_reached(&eyes, &expected, &others).await, Err(PhoneError::NotInFront)), "ours has come over it");
        assert!(is_reached(&eyes, &expected, &others).await.is_ok(), "nobody sent for this one, but it was read");
        assert_eq!(eyes.1.into_inner(), 5, "one question for each finger");
    }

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
