//! Several requests at once in the service itself: what it does with what the app says while it is at something, and what it takes over from a request beside. `mac/tests/beside.rs` has the rest,
//! with a phone. Here nobody reaches one, whoever thinks is a script, and the clock is the real one.

use std::sync::Mutex;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, DuplexStream, WriteHalf};
use tokio::net::TcpListener;
use tokio::sync::watch;

use super::beside::Over;
use super::lending::is_for_the_service;
use super::*;
use crate::afar::AsksLock;
use crate::agent::{Outcome, Report};
use crate::brain::{Endpoint, Thinker};
use crate::brains::News;
use crate::bridge::{BridgeDevice, BridgeReply, BridgeSender};
use crate::companion::Before;
use crate::consent::Inquiry;
use crate::core::catalog::App;
use crate::core::job::{self, Gate, Job, Need};
use crate::core::order::Order;
use crate::core::prompt;
use crate::core::provider::{Effort, Offered, Provider};
use crate::here::Carried;
use crate::memory::{KEEPER, Turn};
use crate::seal::Seal;
use crate::store::{Keep, Passing};
use crate::teacher::TEACHER;
use crate::{handover, jobs, recount};

/// The service with the app on the line.
pub(super) struct Stage {
    pub(super) service: Service,
    pub(super) app: Companion,
    pub(super) phone: WriteHalf<DuplexStream>,
    /// Every line that the app has heard.
    pub(super) heard: Arc<Mutex<Vec<Value>>>,
    folder: std::path::PathBuf,
}

/// Says one of these to each question, a while after it was asked.
fn plays(answers: &[&str]) -> Brain {
    Brain::played(&format!("{} cat > /dev/null", answers.iter().map(|lines| format!("read -r question; sleep 0.4; {}; ", says(lines))).collect::<String>()))
}

/// The line of a script that says this.
pub(super) fn says(lines: &str) -> String {
    let (text, over) = (json!({ "type": "stream_event", "event": { "delta": { "type": "text_delta", "text": format!("{lines}\n") } } }), json!({ "type": "result", "result": lines }));
    format!("printf '%s\\n' '{text}' '{over}'")
}

impl Stage {
    /// The first app with chats does not keep jobs, and is the one from before here.
    pub(super) fn new(keeps_jobs: bool) -> Self {
        let folder = std::env::temp_dir().join(format!("freefall-test-{:016x}", rand::random::<u64>()));
        let (seal, desk) = (Seal::new(&[7; 32]), Arc::new(Desk::default()));
        desk.turn().lay_out(Passing::default());
        let thinker = Thinker::Other(Endpoint { base: "http://127.0.0.1:9".into(), key: None, model: "nobody".into(), effort: None });
        let choices = Choices::load_from(&folder).expect("none");
        let mut service = Service {
            udid: String::new(), way: Way::new("", None), pairing: Pairing::for_a_test(), talk: Conversation::new(&thinker), judge: None, brains: Brains::with(store::Thoughts::load_from(&folder).expect("none"), Default::default()),
            plans: Plans::load_from(&folder, &seal).expect("none").beside_others(&desk), numbers: Numbers::default(), debts: Debts::at(&folder, &seal).expect("none"), told_at: None, layouts: Layouts::none(),
            is_passcode_wrong: false, is_paired: true, last: None, rehearsals: mpsc::unbounded_channel().1, calls: mpsc::unbounded_channel().1, habits: Habits::load_from(&folder, &seal).expect("none"),
            keeper: Keeper::at(&folder, &seal, thinker).expect("empty"), wanted: Wanted::by(&choices.now()), choices, breaks: 0, is_letting_go: false, joining: Joining::default(), lessons: mpsc::unbounded_channel(), last_habit: None,
            unproven: None, is_weather_refused: false, weather_order: None, sign_in: None, sign_ins: mpsc::unbounded_channel(), looked_at_limit: Instant::now(), jobs: desk.page_of_the_service().expect("it is open"),
            beside: Beside::new(&desk, (folder.clone(), seal.clone()), beside::in_a_thread), runner: Runner::default(), verdict: None, put_off: VecDeque::new(), apps: Apps::load_from(&folder, &seal).expect("none"), catalog: Catalog::default(), is_afar: false,
            bell: Bell::silent(), called: None, last_app: String::new(), opened: None, approved: Vec::new(), broke: None, behind: Behind::unknown(), rehearsed: None, last_rehearsed: String::new(), is_called_in_vain: false,
            has_lost_way_at_rest: false, rang: None, recounter: Recounter::new(),
        };
        let (own, theirs) = tokio::io::duplex(1 << 16);
        let app = Companion::with_chats_for_a_test(own, keeps_jobs, service.beside.sorts());
        service.let_in(&app);
        let (reader, phone) = tokio::io::split(theirs);
        let heard: Arc<Mutex<Vec<Value>>> = Arc::default();
        let hears = heard.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                hears.lock().expect("the list").push(serde_json::from_str(&line).expect("a line"));
            }
        });
        Self { service, app, phone, heard, folder }
    }

    /// Does the first request itself, and the app says this meanwhile. What comes of the request is returned.
    async fn is_at_the_first(&mut self, says: &[Value]) -> Option<ToApp> {
        self.service.talk.current = plays(&["answer \"Bir varmış.\""]);
        self.does_the_first(says).await
    }

    /// The same with whoever thinks already there.
    pub(super) async fn does_the_first(&mut self, says: &[Value]) -> Option<ToApp> {
        let _at_hand = self.service.beside.sits_down("first").expect("the screen is free");
        let wish = Wish { id: "first", is_watched: true, request: "Bana bir masal anlat", words: "Bana bir masal anlat", is_called: true, page: None, attachment: None, share: None };
        let Self { service, app, phone, .. } = self;
        let catalog = Catalog::new(vec![App { bundle_id: "com.apple.mobilenotes".into(), name: "Notes".into(), schemes: Vec::new() }]);
        let (result, ()) = tokio::join!(service.fulfil(wish, None, Reach::Afar, &catalog, Some(app)), async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            for line in says {
                phone.write_all(format!("{line}\n").as_bytes()).await.expect("the line is there");
            }
        });
        result.expect("nothing breaks")
    }

    /// The app says this, and it has come in before anybody looks at the first of it.
    pub(super) async fn has_said(&mut self, lines: &[Value]) {
        for line in lines {
            self.phone.write_all(format!("{line}\n").as_bytes()).await.expect("the line is there");
        }
        while self.app.incoming.len() < lines.len() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// Waits for a line like this.
    async fn hears(&self, is_it: impl Fn(&Value) -> bool) -> Value {
        hears(&self.heard, is_it).await
    }

    /// What was said while it was at something, as the next turn of its loop takes it up.
    async fn heeds_what_was_put_off(&mut self) {
        while let Some(message) = self.service.next_put_off() {
            self.service.listen(message, &mut None, Some(&self.app)).await.expect("nothing breaks");
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        // where nothing was written there is none
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

pub(super) async fn hears(heard: &Mutex<Vec<Value>>, is_it: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..200 {
        if let Some(line) = heard.lock().expect("the list").iter().find(|line| is_it(line)) {
            return line.clone();
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the app hears nothing like it: {:#?}", heard.lock().expect("the list"));
}

pub(super) fn told() -> Option<ToApp> {
    Some(ToApp::Answer { text: "Bir varmış.".into() })
}

fn second(words: &str) -> Value {
    json!({ "type": "task", "chat": "b", "id": "second", "text": words })
}

/// Waits for him in the book, with a card on which he says yes or no.
fn waits(id: &str) -> (Job, String) {
    let card = Inquiry { question: "Göndereyim mi?".into(), place: id.into(), content: "Geliyorum".into(), yes: "Gönder".into(), vault: None };
    let about = card.id();
    (Job::of_one(id, id, false, Gate::answer(card, now()), &[], now()), about)
}

#[tokio::test(flavor = "multi_thread")]
async fn one_more_request_is_begun_beside_the_one_at_hand_and_ends_nothing() {
    let mut stage = Stage::new(true);
    stage.service.talk.spare = plays(&["answer \"Sekiz.\""]);
    assert_eq!(stage.is_at_the_first(&[second("Kaç gezegen var")]).await, told());
    let line = stage.hears(|line| line["task"] == "second" && line["type"] == "answer").await;
    assert_eq!(line["text"], "Sekiz.");
    let over = stage.service.beside.overs.recv().await.expect("it is over");
    stage.service.sees_out(over, Some(&stage.app)).expect("nothing breaks");
    assert!(stage.service.put_off.is_empty() && stage.service.beside.is_empty());
}

/// Whoever reads the line finds nobody yet for whom the stop is, and by the time it is looked at the request is under way.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_that_came_in_before_its_request_was_begun_is_not_lost() {
    let stop = json!({ "type": "stop", "id": "second" });
    for was_put_off in [false, true] {
        let mut stage = Stage::new(true);
        stage.service.talk.spare = plays(&["answer \"Sekiz.\""]);
        let says = [second("Kaç gezegen var"), stop.clone()];
        stage.has_said(&says[..if was_put_off { 1 } else { 2 }]).await;
        if was_put_off {
            stage.service.put_off.push_back(serde_json::from_value(stop.clone()).expect("a stop"));
            let _at_hand = stage.service.beside.sits_down("first").expect("the screen is free");
            let mut asked = Asked::of(&stage.app.incoming.recv().await.expect("a request")).expect("a request");
            assert!(stage.service.takes_itself(&mut asked, &Catalog::default()).is_none());
            stage.heeds_what_was_put_off().await;
            // it asks for what is known without the phone, and goes no further before it knows
            let Beside { wants, lanes, overs, .. } = &mut stage.service.beside;
            while let Some(wanted) = tokio::select! { wanted = wants.recv() => wanted, _ = overs.recv() => None } {
                lanes.answers(&wanted, beside::known(&wanted.op, &[]));
            }
        } else {
            assert_eq!(stage.is_at_the_first(&[]).await, told());
        }
        let end = stage.hears(|line| line["task"] == "second" && (line["type"] == "answer" || line["type"] == "failed")).await;
        assert_eq!(end["text"], "Durdurdum.");
    }
}

/// It sends the next one only if the first is to end, and hears of nothing that is done at the same time.
#[tokio::test(flavor = "multi_thread")]
async fn for_an_app_from_before_the_next_request_ends_the_one_at_hand() {
    let mut stage = Stage::new(false);
    stage.service.talk.spare = plays(&["answer \"Sekiz.\""]);
    let task = second("Kaç gezegen var");
    assert_eq!(stage.is_at_the_first(std::slice::from_ref(&task)).await, Some(ToApp::Failed { text: "Durdurdum.".into() }));
    assert_eq!(stage.service.put_off, [serde_json::from_value::<FromApp>(task).expect("a request")]);
    assert!(stage.service.beside.is_empty() && stage.heard.lock().expect("the list").iter().all(|line| line["task"] != "second"));
}

/// Where several are under way he says which one he means. A card that was answered meanwhile counts, whichever job he was called for last.
#[tokio::test(flavor = "multi_thread")]
async fn what_is_said_about_another_one_waits_and_is_not_lost() {
    let mut stage = Stage::new(true);
    let ((one, about), (two, _)) = (waits("one"), waits("two"));
    jobs::save(&mut stage.service.jobs, one).expect("kept");
    jobs::save(&mut stage.service.jobs, two).expect("kept");
    let says = [json!({ "type": "stop", "id": "two" }), json!({ "type": "consent", "about": about, "is_given": true, "id": "one" })];
    assert_eq!(stage.is_at_the_first(&says).await, told());
    assert_eq!(stage.service.put_off.len(), 2);
    stage.heeds_what_was_put_off().await;
    assert!(jobs::find(&stage.service.jobs, "two").is_none() && stage.service.jobs_answered("one"));
    assert_eq!(stage.service.goes_on_with(true).as_deref(), Some("one"));
}

/// Two requests of the service itself are over before the app, whose line was gone, asks for the first one again.
#[tokio::test(flavor = "multi_thread")]
async fn what_came_of_the_one_before_the_last_is_known_as_well() {
    let mut stage = Stage::new(true);
    for id in ["first", "then"] {
        stage.service.remembers(id, ToApp::Answer { text: format!("{id} is over") });
    }
    stage.phone.write_all(format!("{}\n", json!({ "type": "task", "id": "first", "text": "Bana bir masal anlat" })).as_bytes()).await.expect("the line is there");
    assert_eq!(stage.hears(|line| line["task"] == "first").await["text"], "first is over");
    assert!(stage.app.incoming.is_empty(), "the service does not begin it again");
}

/// It has planned something, and the service, which has the plans in memory, knows that before he can ask for it. What he has said is for the memory, unless he has had something forgotten meanwhile,
/// which may be in it.
#[tokio::test(flavor = "multi_thread")]
async fn the_service_takes_over_what_a_request_beside_leaves() {
    for has_forgotten in [false, true] {
        let mut stage = Stage::new(true);
        stage.service.talk.spare = plays(&["schedule \"daily 08:00\" \"hava durumunu söyle\"\ndone \"Planladım.\""]);
        assert_eq!(stage.is_at_the_first(&[second("Her sabah sekizde havayı söyle")]).await, told());
        let asked = stage.hears(|line| line["task"] == "second" && line["type"] == "ask").await;
        let about = serde_json::from_value::<Inquiry>(asked).expect("a question").id();
        stage.phone.write_all(format!("{}\n", json!({ "type": "consent", "about": about, "is_given": true, "id": "second" })).as_bytes()).await.expect("the line is there");
        stage.hears(|line| line["task"] == "second" && line["type"] == "done").await;
        assert!(stage.service.plans.all().is_empty());
        let mut over = stage.service.beside.overs.try_recv().expect("it is there before the app has heard the end");
        over.forgotten += u64::from(has_forgotten);
        stage.service.sees_out(over, Some(&stage.app)).expect("nothing breaks");
        assert_eq!(stage.service.plans.all().len(), 1);
        stage.hears(|line| line["type"] == "plans" && line["plans"][0]["task"] == "hava durumunu söyle").await;
        assert_eq!(stage.service.keeper.said().contains(&"Her sabah sekizde havayı söyle"), !has_forgotten);
    }
}

/// Its card is answered in the moment in which it ends, and nobody but the service can hear that any more.
#[tokio::test(flavor = "multi_thread")]
async fn a_job_that_was_left_goes_on_with_his_answer() {
    let mut stage = Stage::new(true);
    let desk = Arc::new(Desk::default());
    desk.turn().lay_out(Passing::default());
    stage.service.jobs = desk.page_of_the_service().expect("it is open");
    let (job, about) = waits("lane");
    let mut lane = desk.page("lane").expect("it is open");
    jobs::save(&mut lane, job).expect("kept");
    stage.service.jobs.look_again();
    assert_eq!(stage.service.goes_on_with(true), None, "somebody is at it");
    drop(lane);
    let asked = Asked { id: "lane".into(), text: "lane".into(), is_called: true, by_phrase: false, chat: None, before: Vec::new(), said: tokio::time::Instant::now(), attachment: None };
    let left = vec![FromApp::Consent { about, is_given: true, words: None, id: Some("lane".into()) }];
    stage.service.sees_out(Over { asked, carried: Carried { last: ToApp::Rests, finished: None }, left, forgotten: 0, took: Duration::ZERO }, Some(&stage.app)).expect("nothing breaks");
    assert_eq!(stage.service.goes_on_with(true).as_deref(), Some("lane"), "he is called for it");
    // until then the card stays where the request beside has shown it
    stage.hears(|line| line["type"] == "job" && line["task"] == "lane" && line["job"]["need"]["question"] == "Göndereyim mi?").await;
    stage.heeds_what_was_put_off().await;
    assert!(stage.service.jobs_answered("lane"));
    // and the service does the rest of it, and tells how it ended
    stage.service.talk.current = plays(&["done \"Gönderdim.\""]);
    while stage.service.goes_on_with(true).as_deref() == Some("lane") {
        stage.service.go_on(Reach::Afar, &Catalog::default(), Some(&mut stage.app)).await.expect("nothing breaks");
    }
    let end = stage.hears(|line| line["task"] == "lane" && line["type"] == "done").await;
    assert_eq!(end["text"], "Gönderdim.");
}

/// The service tells which jobs it has whenever something may have changed. That it has none would take the one off the screen that a request beside has just shown.
#[tokio::test(flavor = "multi_thread")]
async fn a_job_that_a_request_beside_shows_stays_on_the_screen() {
    let mut stage = Stage::new(true);
    stage.service.talk.spare = plays(&["part 1 \"ilk notu oku\" in \"Notlar\"\npart 2 \"ikinci notu oku\" in \"Notlar\" after 1"]);
    assert_eq!(stage.is_at_the_first(&[second("İki notuma da bak")]).await, told());
    stage.hears(|line| line["task"] == "second" && line["type"] == "job").await;
    stage.service.show_job(Some(&stage.app));
    // what was said before this is heard before it
    stage.app.send(ToApp::Recounts);
    stage.hears(|line| line["type"] == "recounts").await;
    let jobs = |stage: &Stage| stage.heard.lock().expect("the list").iter().filter(|line| line["type"] == "job").map(|line| line["task"].clone()).collect::<Vec<_>>();
    let shown = jobs(&stage);
    assert!(shown.iter().all(|task| task == "second"));
    // an app that comes back says that it has this job before it, and hears how far it is
    stage.service.heed(FromApp::Keeps { jobs: vec!["second".into()] }, &mut None, Some(&stage.app)).expect("nothing breaks");
    stage.app.send(ToApp::Pong);
    stage.hears(|line| line["type"] == "pong").await;
    assert_eq!(jobs(&stage).len(), shown.len() + 1);
    // he goes out, and nobody has the phone do anything for it any more. It is not over by that, and he reads that it waits
    stage.service.is_afar = true;
    stage.service.beside.hangs_up_on("second");
    let over = tokio::time::timeout(Duration::from_secs(5), stage.service.beside.overs.recv()).await.expect("it comes to an end").expect("it is over");
    stage.service.sees_out(over, Some(&stage.app)).expect("nothing breaks");
    stage.hears(|line| line["task"] == "second" && line["text"] == "Telefona ulaşınca kaldığım yerden devam ederim").await;
    assert!(stage.heard.lock().expect("the list").iter().all(|line| line["type"] != "failed") && jobs::find(&stage.service.jobs, "second").is_some());
}

/// Each stands with its request in the app, so every line says which one it is about, and none of them stands there for ever. That there is none left is said only when that is so.
#[tokio::test(flavor = "multi_thread")]
async fn every_job_has_a_line_of_its_own_and_an_end() {
    let mut stage = Stage::new(true);
    let (service, app) = (&mut stage.service, &stage.app);
    for id in ["done", "given up", "waits"] {
        jobs::save(&mut service.jobs, waits(id).0).expect("kept");
    }
    let broke = jobs::broken_off(&service.jobs, "broke off", "Notu oku", "", &jobs::Trail::default(), now());
    jobs::save(&mut service.jobs, broke).expect("kept");
    service.show_job(Some(app));
    // this may happen while the line of the app is gone. One he has given up with his words, and one is quiet since he has asked for the same once more
    jobs::end(&mut service.jobs, "done", "Gönderdim.", true).expect("kept");
    jobs::remove(&mut service.jobs, "given up").expect("kept");
    service.runner.give_way(&mut service.jobs, now()).expect("kept");
    service.show_job(Some(app));
    jobs::remove(&mut service.jobs, "waits").expect("kept");
    service.show_job(Some(app));
    stage.hears(|line| line["type"] == "job" && line["job"].is_null()).await;
    let lines = stage.heard.lock().expect("the list").clone();
    let about = |id: &str| lines.iter().filter(|line| line["task"] == id).map(|line| if line["type"] == "job" { "stands" } else { line["text"].as_str().unwrap_or_default() }).collect::<Vec<_>>();
    assert_eq!([about("done"), about("given up"), about("broke off")], [["stands", "Gönderdim."], ["stands", "Durdurdum."], ["stands", "Yarım kaldı. Yeniden istersen kaldığım yerden sürdürürüm."]]);
    assert_eq!(about("waits"), ["stands", "stands", "Durdurdum."]);
    let shown: Vec<&Value> = lines.iter().filter(|line| line["type"] == "job").collect();
    assert!(shown.iter().filter(|line| !line["job"].is_null()).all(|line| line["task"] == line["job"]["id"]) && shown.iter().filter(|line| line["job"].is_null()).count() == 1, "{shown:#?}");
}

/// He stops it while our app is asked whether it did what it was told before the line broke, and the app says that it did not.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_that_comes_before_a_receipt_ends_the_job() {
    const WORDS: &str = "Listeme süt ekle";
    let mut stage = Stage::new(true);
    let parts = job::read(&["part 1 \"sütü ekle\" in \"Anımsatıcılar\"".to_owned()], &|_| true).expect("a part");
    jobs::save(&mut stage.service.jobs, Job::new("list", WORDS, false, parts, now())).expect("kept");
    let order = Order::Remind { text: "süt".into(), at: None, days: Vec::new() };
    jobs::Book::new(&mut stage.service.jobs, "list", WORDS, Some(1)).intend_order(&order, now()).expect("kept").expect("allowed");
    stage.service.talk.current = plays(&["remind \"süt al\"\ndone \"Ekledim.\""]);
    let Stage { service, app, phone, heard, .. } = &mut stage;
    let catalog = Catalog::new(vec![App { bundle_id: "com.apple.reminders".into(), name: "Anımsatıcılar".into(), schemes: Vec::new() }]);
    tokio::join!(async { service.go_on(Reach::Afar, &catalog, Some(app)).await.expect("nothing breaks") }, async {
        let order = hears(heard, |line| line["type"] == "order").await;
        for line in [json!({ "type": "stop", "id": "list" }), json!({ "type": "did", "id": order["id"], "is_done": false, "text": "Olmadı." })] {
            phone.write_all(format!("{line}\n").as_bytes()).await.expect("the line is there");
        }
    });
    stage.heeds_what_was_put_off().await;
    assert_eq!(stage.heard.lock().expect("the list").iter().filter(|line| line["type"] == "order").count(), 1);
    assert!(jobs::find(&stage.service.jobs, "list").is_none());
}

/// It was sent to this Mac already, so the app cannot put them to its words by itself.
#[tokio::test(flavor = "multi_thread")]
async fn what_he_adds_to_a_request_that_waits_belongs_to_its_words() {
    const BOTH: &str = "Kaç gezegen var\nCüceleri de say";
    let more = json!({ "type": "say", "id": "second", "text": "Cüceleri de say" });
    let adds = |line: &Value| serde_json::from_value::<FromApp>(line.clone()).expect("a line");
    let mut stage = Stage::new(true);
    stage.service.is_afar = true;
    stage.service.let_in(&stage.app);
    assert_eq!(stage.is_at_the_first(&[second("Kaç gezegen var"), more.clone()]).await, told());
    assert_eq!(stage.hears(|line| line["type"] == "heard").await, json!({ "type": "heard", "count": 1, "task": "second" }));
    // its line breaks, and it asks once more for what it has sent
    assert_eq!(stage.is_at_the_first(&[second("Kaç gezegen var")]).await, told());
    // and he says one more thing while this Mac is at nothing
    stage.service.heed(adds(&json!({ "type": "say", "id": "second", "text": "Uyduları sayma" })), &mut None, Some(&stage.app)).expect("nothing breaks");
    assert_eq!(stage.service.beside.comes_up().map(|asked| asked.text), Some(format!("{BOTH}\nUyduları sayma")));
    // or both have come in while this Mac was at something else
    stage.service.put_off.extend([adds(&second("Kaç gezegen var")), adds(&more)]);
    assert!(matches!(stage.service.next_put_off(), Some(FromApp::Task { text, .. }) if text == BOTH));
    assert!(stage.service.put_off.is_empty());
    // the same while it waits here already, because its line broke
    assert_eq!(stage.is_at_the_first(&[second("Kaç gezegen var")]).await, told());
    stage.service.put_off.extend([adds(&second("Kaç gezegen var")), adds(&more)]);
    let again = stage.service.next_put_off().as_ref().and_then(Asked::of).expect("the request");
    stage.service.beside.lines_up(again, false);
    assert_eq!(stage.service.beside.comes_up().map(|asked| asked.text), Some(BOTH.to_owned()));
}

/// It waits for the phone, and he has more to say before that is there.
#[tokio::test(flavor = "multi_thread")]
async fn what_he_adds_before_the_phone_is_there_belongs_to_its_words() {
    let mut stage = Stage::new(true);
    stage.service.talk.current = Brain::played(&format!("read -r question; case \"$question\" in *Cüceleri*) {};; *) {};; esac; cat > /dev/null", says("answer \"On üç.\""), says("answer \"Sekiz.\"")));
    stage.service.is_afar = true;
    stage.service.let_in(&stage.app);
    stage.has_said(&[json!({ "type": "task", "id": "first", "text": "Kaç gezegen var" }), json!({ "type": "say", "id": "first", "text": "Cüceleri de say" })]).await;
    let (own, _theirs) = tokio::io::duplex(64);
    let app = std::mem::replace(&mut stage.app, Companion::with_chats_for_a_test(own, true, stage.service.beside.sorts()));
    let (tell_outside, (shut, is_shut), mut guess) = (watch::channel(false).0, watch::channel(false), None);
    let heard = stage.heard.clone();
    let ends = async {
        let acknowledged = hears(&heard, |line| line["type"] == "heard").await;
        shut.send_replace(true);
        (acknowledged["task"].clone(), hears(&heard, |line| line["task"] == "first" && line["type"] == "answer").await["text"].clone())
    };
    tokio::select! {
        _ = stage.service.listen_from_afar(app, None, std::future::pending(), &tell_outside, is_shut, &mut guess) => panic!("the app is still on the line"),
        ends = ends => assert_eq!(ends, (json!("first"), json!("On üç."))),
    }
}

/// The phone went away in the middle of it, and it goes on once he asks for it again. In another chat he says yes to something else, or nobody knows to what, and that would send what he was asked
/// about here. A whole sentence says by itself what it is about.
#[tokio::test(flavor = "multi_thread")]
async fn a_yes_takes_up_only_what_broke_off_in_its_own_talk() {
    let mut stage = Stage::new(true);
    for (id, words, chat) in [("left", "Evet", "a"), ("another", "Evet", "d"), ("list", "Listeme süt ekle", "d")] {
        let left = jobs::broken_off(&stage.service.jobs, id, words, "", &jobs::Trail::default(), now().saturating_sub(jiff::Span::new().minutes(20)));
        jobs::save(&mut stage.service.jobs, Job { is_in_talk: true, chat: Some(chat.into()), ..left }).expect("kept");
    }
    let told = || vec![Before { words: "Yarın hava nasıl".into(), answer: "Yağmurlu. Şemsiyeyi anımsatayım mı?".into() }];
    for (chat, before, words, taken_up) in [("b", told(), "Evet", None), ("c", Vec::new(), "Evet", None), ("c", Vec::new(), "Listeme süt ekle", Some("list")), ("a", told(), "Evet", Some("left"))] {
        stage.service.select_chat(Some(chat.into()), before, &mut None);
        stage.service.talk.current = plays(&["answer \"Peki.\""]);
        let (begun, wish) = (now(), Wish { id: "says", is_watched: true, request: words, words, is_called: true, page: None, attachment: None, share: None });
        let answer = stage.service.fulfil(wish, None, Reach::Afar, &Catalog::default(), Some(&mut stage.app)).await.expect("nothing breaks");
        let expected = if taken_up.is_some() { ToApp::Done { text: crate::afar::GOES_ON_LATER.into() } } else { ToApp::Answer { text: "Peki.".into() } };
        assert_eq!(answer, Some(expected), "{words} in {chat}");
        assert_eq!(stage.service.jobs.all().iter().find(|job| job.since >= begun).map(|job| job.id.as_str()), taken_up, "{words} in {chat}");
    }
}

/// The phone is at something for one of them while he puts it away. Whoever begins after that may not take it for open.
#[tokio::test(flavor = "multi_thread")]
async fn whether_the_phone_is_locked_is_asked_anew_while_a_hand_is_lent() {
    let mut stage = Stage::new(true);
    stage.service.talk.spare = plays(&["answer \"Sekiz.\""]);
    let _at_hand = stage.service.beside.sits_down("first").expect("the screen is free");
    let is_locked = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let puts_it_away = is_locked.clone();
    let asks_lock: AsksLock = Box::new(move || Box::pin(std::future::ready(Ok(is_locked.load(std::sync::atomic::Ordering::SeqCst)))));
    let lends = async {
        tokio::time::sleep(Duration::from_millis(600)).await;
        BridgeReply::Bool { value: true }
    };
    let Stage { service, app, phone, .. } = &mut stage;
    let (catalog, mut came) = (Catalog::default(), None);
    tokio::join!(service.hears_until(lends, &asks_lock, &catalog, Some(app), &mut came), async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        puts_it_away.store(true, std::sync::atomic::Ordering::SeqCst);
        phone.write_all(format!("{}\n", second("Kaç gezegen var")).as_bytes()).await.expect("the line is there");
    });
    let end = stage.hears(|line| line["task"] == "second" && (line["type"] == "answer" || line["type"] == "failed")).await;
    assert_eq!(end["text"], "Telefon kilitli. Kilidini açıp yeniden söyle.");
}

/// The line broke before the app heard what became of it, and it asks for it once more, or says that it has it before it.
#[tokio::test(flavor = "multi_thread")]
async fn a_job_that_he_has_declined_is_not_begun_again() {
    let mut stage = Stage::new(true);
    let parts = job::read(&["part 1 \"notu oku\" in \"Notlar\"".to_owned()], &|_| true).expect("a part");
    let old = Job::new("old", "Notuma bak", false, parts, now().saturating_sub(jiff::Span::new().hours(13)));
    jobs::save(&mut stage.service.jobs, old.clone()).expect("kept");
    let declines = FromApp::Consent { about: old.renewal().id(), is_given: false, words: None, id: Some("old".into()) };
    stage.service.heed(declines, &mut None, Some(&stage.app)).expect("nothing breaks");
    assert!(stage.service.is_begun("old"));
    stage.service.recall("old");
    stage.service.tell_last(Some(&stage.app));
    stage.service.heed(FromApp::Keeps { jobs: vec!["old".into()] }, &mut None, Some(&stage.app)).expect("nothing breaks");
    stage.app.send(ToApp::Pong);
    stage.hears(|line| line["type"] == "pong").await;
    let told = stage.heard.lock().expect("the list").iter().filter(|line| line["task"] == "old").map(|line| line["text"].clone()).collect::<Vec<_>>();
    assert_eq!(told, ["Peki, bıraktım.", "Peki, bıraktım."]);
}

/// Another request ends in the ten seconds before it is looked for once more whether that was done.
#[tokio::test(flavor = "multi_thread")]
async fn a_doubt_has_no_card_before_he_is_called_for_it() {
    let mut stage = Stage::new(true);
    jobs::several_tests::in_doubt(&mut stage.service.jobs, "sends", now());
    stage.service.show_job(Some(&stage.app));
    assert!(stage.hears(|line| line["type"] == "job").await["job"]["need"].is_null());
}

/// This Mac was started anew since the app has heard of them last, so nobody here remembers what was shown to it.
#[tokio::test(flavor = "multi_thread")]
async fn each_job_that_the_app_has_before_it_is_shown_or_comes_to_its_end() {
    let mut stage = Stage::new(true);
    for id in ["waits", "done"] {
        jobs::save(&mut stage.service.jobs, waits(id).0).expect("kept");
    }
    jobs::end(&mut stage.service.jobs, "done", "Gönderdim.", true).expect("kept");
    stage.phone.write_all(format!("{}\n", json!({ "type": "keeps", "jobs": ["waits", "done", "gone"] })).as_bytes()).await.expect("the line is there");
    let keeps = stage.app.incoming.recv().await.expect("the line is there");
    assert!(stage.service.heed(keeps, &mut None, Some(&stage.app)).expect("nothing breaks").is_none());
    assert_eq!(stage.hears(|line| line["task"] == "gone").await["text"], "Bu işin kaydı bende kalmamış, ne olduğunu bilmiyorum.");
    let told = stage.heard.lock().expect("the list").iter().filter(|line| line["type"] != "at_once").map(|line| (line["task"].clone(), line["type"].clone(), line["job"]["need"].is_object())).collect::<Vec<_>>();
    assert_eq!(told, [("waits", "job", true), ("done", "done", false), ("gone", "failed", false)].map(|(id, kind, asks)| (json!(id), json!(kind), asks)));
}

/// "Evet, ekle" means something else in every chat. What one of them has done for it says nothing about the other, and nothing about a part of a job, which comes when nobody is at that talk any more.
#[tokio::test(flavor = "multi_thread")]
async fn the_same_words_in_two_chats_are_about_two_things() {
    const YES: &str = "Evet, ekle";
    for has_parts in [false, true] {
        let mut stage = Stage::new(true);
        let desk = Arc::new(Desk::default());
        desk.turn().lay_out(Passing::default());
        stage.service.jobs = desk.page_of_the_service().expect("it is open");
        let mut beside = desk.page("second").expect("it is open");
        stage.service.select_chat(Some("a".into()), vec![Before { words: "Evde süt var mı".into(), answer: "Yok. Listene ekleyeyim mi?".into() }], &mut None);
        let _at_hand = stage.service.beside.sits_down("first").expect("the screen is free");
        let Stage { service, app, phone, heard, .. } = &mut stage;
        let catalog = Catalog::new(vec![App { bundle_id: "com.apple.reminders".into(), name: "Anımsatıcılar".into(), schemes: Vec::new() }]);
        let wish = || Wish { id: "first", is_watched: true, request: YES, words: YES, is_called: true, page: None, attachment: None, share: None };
        if has_parts {
            // a job needs the screen. What he looks at was read while he spoke, so there is a plan before anything is asked of the phone
            let (page, (sender, mut pump)) = (Screen::default(), BridgeSender::new());
            let mut device = BridgeDevice::new(sender);
            service.talk.current = plays(&["part 1 \"sütü ekle\" in \"Anımsatıcılar\"\npart 2 \"ekmeği ekle\" in \"Anımsatıcılar\" after 1"]);
            assert_eq!(service.fulfil(Wish { page: Some(&page), ..wish() }, None, Reach::Bridge(&mut device, &mut pump), &catalog, Some(app)).await.expect("nothing breaks"), None);
        }
        service.talk.current = plays(&["remind \"süt al\"\ndone \"Ekledim.\""]);
        let adds = async {
            if has_parts {
                return service.go_on(Reach::Afar, &catalog, Some(app)).await.expect("nothing breaks");
            }
            assert_eq!(service.fulfil(wish(), None, Reach::Afar, &catalog, Some(app)).await.expect("nothing breaks"), Some(ToApp::Done { text: "Ekledim.".into() }));
        };
        tokio::join!(adds, async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let other = Order::Remind { text: "faturayı öde".into(), at: None, days: Vec::new() };
            jobs::Book::new(&mut beside, "second", YES, None).in_talk(Some("b")).intend_order(&other, now()).expect("kept").expect("allowed");
            let order = hears(heard, |line| line["type"] == "order").await;
            assert_eq!(order["order"]["text"], "süt al");
            phone.write_all(format!("{}\n", json!({ "type": "did", "id": order["id"], "is_done": true, "text": "Eklendi." })).as_bytes()).await.expect("the line is there");
        });
    }
}

/// While he is asked here he stops another request, and says no to one that asks him the same.
#[tokio::test(flavor = "multi_thread")]
async fn a_question_about_the_memory_is_answered_in_its_own_chat() {
    const WORDS: &str = "Her şeyi unut";
    let mut stage = Stage::new(true);
    let _at_hand = stage.service.beside.sits_down("first").expect("the screen is free");
    let wish = Wish { id: "first", is_watched: true, request: WORDS, words: WORDS, is_called: true, page: None, attachment: None, share: None };
    let Stage { service, app, phone, heard, .. } = &mut stage;
    let catalog = Catalog::default();
    let (result, ()) = tokio::join!(service.fulfil(wish, None, Reach::Afar, &catalog, Some(app)), async {
        let about = serde_json::from_value::<Inquiry>(hears(heard, |line| line["type"] == "ask").await).expect("a question").id();
        let answers = |id: &str, is_given: bool| json!({ "type": "consent", "about": about, "is_given": is_given, "id": id });
        for line in [json!({ "type": "stop", "id": "other" }), answers("another", false), answers("first", true)] {
            phone.write_all(format!("{line}\n").as_bytes()).await.expect("the line is there");
        }
    });
    assert_eq!(result.expect("nothing breaks"), Some(ToApp::Done { text: "Unuttum.".into() }));
    assert_eq!(stage.service.put_off.len(), 2);
}

/// Away from home the phone does one thing after the other, and an app whose line was gone asks for all that it has open in one go.
#[tokio::test(flavor = "multi_thread")]
async fn whatever_the_app_asks_for_again_from_afar_is_done_one_after_the_other() {
    let mut stage = Stage::new(true);
    let (one, two) = (plays(&["answer \"Bir.\""]), plays(&["answer \"İki.\""]));
    (stage.service.talk.current, stage.service.talk.spare, stage.service.is_afar) = (one, two, true);
    stage.service.let_in(&stage.app);
    let asks = |id: &str, chat: &str| json!({ "type": "task", "chat": chat, "id": id, "text": format!("{id} kaç eder") });
    // the first one is in the chat in which he was last. For the third nobody can be asked here
    stage.has_said(&[json!({ "type": "task", "id": "bir", "text": "bir kaç eder" }), asks("iki", "b"), asks("üç", "c")]).await;
    let (own, _theirs) = tokio::io::duplex(64);
    let app = std::mem::replace(&mut stage.app, Companion::with_chats_for_a_test(own, true, stage.service.beside.sorts()));
    let (tell_outside, (_shut, is_shut), mut guess) = (watch::channel(false).0, watch::channel(true), None);
    let heard = stage.heard.clone();
    let ends = async {
        loop {
            let ends: std::collections::BTreeSet<String> = heard.lock().expect("the list").iter().filter(|line| line["type"] == "answer" || line["type"] == "failed").map(|line| line["task"].to_string()).collect();
            if ends.len() == 3 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::select! {
        _ = stage.service.listen_from_afar(app, None, std::future::pending(), &tell_outside, is_shut, &mut guess) => panic!("the app is still on the line"),
        ends = tokio::time::timeout(Duration::from_secs(20), ends) => ends.expect("each of them has an end"),
    }
    let answers: Vec<Value> = heard.lock().expect("the list").iter().filter(|line| line["type"] == "answer").map(|line| line["text"].clone()).collect();
    assert_eq!(answers, ["Bir.", "İki."]);
}

/// Nothing goes beside there, so it waits for its turn. What he stops then is that one, and not the one at hand.
#[tokio::test(flavor = "multi_thread")]
async fn from_afar_the_next_one_waits_and_ends_nothing() {
    let mut stage = Stage::new(true);
    stage.service.is_afar = true;
    stage.service.let_in(&stage.app);
    assert_eq!(stage.is_at_the_first(&[second("Kaç gezegen var")]).await, told());
    stage.hears(|line| line["task"] == "second" && line["doing"] == "waiting").await;
    assert_eq!(stage.is_at_the_first(&[json!({ "type": "stop", "id": "second" })]).await, told());
    assert!(stage.service.beside.is_empty());
}

/// It shows one job, and passes over a line about a number that it does not know.
#[tokio::test(flavor = "multi_thread")]
async fn an_app_from_before_is_told_of_one_job_without_a_number() {
    let mut stage = Stage::new(false);
    for id in ["one", "two"] {
        jobs::save(&mut stage.service.jobs, waits(id).0).expect("kept");
    }
    stage.service.show_job(Some(&stage.app));
    for id in ["one", "two"] {
        jobs::remove(&mut stage.service.jobs, id).expect("kept");
    }
    stage.service.show_job(Some(&stage.app));
    stage.hears(|line| line["type"] == "job" && line["job"].is_null()).await;
    let lines = stage.heard.lock().expect("the list").clone();
    assert!(lines.len() == 2 && lines[0]["job"]["id"] == "two" && lines.iter().all(|line| line.get("task").is_none()), "{lines:#?}");
}

/// A payment sheet closes when anything else is opened. What waits for the screen may be known to the app alone, or be another job of this Mac.
#[tokio::test(flavor = "multi_thread")]
async fn the_page_of_a_payment_is_kept_for_him() {
    let mut stage = Stage::new(true);
    let gate = Gate::by_hand(Need::Payment, "Öde", "Safari", "com.apple.mobilesafari", &Screen::default(), now());
    jobs::save(&mut stage.service.jobs, Job::of_one("pay", "Siparişimi tamamla", false, gate, &[], now())).expect("kept");
    for others in [false, true] {
        if others {
            stage.service.beside.lines_up(Asked::of(&serde_json::from_value(second("Kaç gezegen var")).expect("a request")).expect("a request"), false);
        }
        let at_hand = stage.service.beside.sits_down("pay").expect("the screen is free");
        stage.service.leaves_the_screen(&at_hand, "pay");
        drop(at_hand);
        assert!(stage.service.beside.turns.is_free_for("pay") && !stage.service.beside.turns.is_free_for(""), "others: {others}");
    }
    // he does not want it any more
    stage.service.put_off.push_back(FromApp::Stop { id: "pay".into() });
    stage.heeds_what_was_put_off().await;
    assert!(stage.service.beside.turns.is_free_for(""));
}

/// Only the service knows what he can have forgotten, and only it goes on with what stands still. Everything else goes beside.
#[tokio::test(flavor = "multi_thread")]
async fn what_only_the_service_can_do_waits_for_it() {
    let mut stage = Stage::new(true);
    jobs::save(&mut stage.service.jobs, waits("one").0).expect("kept");
    let at_hand = stage.service.beside.sits_down("first").expect("the screen is free");
    for words in ["Hakkımda ne biliyorsun", "Devam et"] {
        let mut asked = Asked { id: words.into(), text: words.into(), is_called: true, by_phrase: false, chat: None, before: Vec::new(), said: tokio::time::Instant::now(), attachment: None };
        assert!(stage.service.takes_itself(&mut asked, &Catalog::default()).is_none() && stage.service.beside.comes_up().is_none(), "{words}");
    }
    // he reads that they wait, and they come up one after the other as soon as the screen is free
    stage.hears(|line| line["task"] == "Devam et" && line["doing"] == "waiting").await;
    // but where he has just heard a tale, the tale goes on, and not what stands still
    let tale = Asked { id: "tale".into(), text: "Devam et".into(), is_called: true, by_phrase: false, chat: None, before: vec![Before { words: "Bana bir masal anlat".into(), answer: "Bir varmış.".into() }], said: tokio::time::Instant::now(), attachment: None };
    assert!(!is_for_the_service(&tale, &stage.service.keeper, &stage.service.beside));
    drop(at_hand);
    assert_eq!([stage.service.beside.comes_up(), stage.service.beside.comes_up()].map(|asked| asked.map(|asked| asked.id)), [Some("Hakkımda ne biliyorsun".into()), Some("Devam et".into())]);
}

/// It was not begun, so nobody but the line has to hear that, and it must not come up when there is room.
#[tokio::test(flavor = "multi_thread")]
async fn one_that_waits_in_line_is_not_begun_once_he_has_stopped_it() {
    let mut stage = Stage::new(true);
    let (waits, stop) = (second("Hakkımda ne biliyorsun"), json!({ "type": "stop", "id": "second" }));
    assert_eq!(stage.is_at_the_first(&[waits.clone(), stop]).await, told());
    assert!(stage.service.beside.is_empty());
    // the same while a request beside has the screen
    let _at_hand = stage.service.beside.sits_down("first").expect("the screen is free");
    let mut asked = Asked::of(&serde_json::from_value(waits).expect("a request")).expect("a request");
    assert!(stage.service.takes_itself(&mut asked, &Catalog::default()).is_none() && !stage.service.beside.is_empty());
    stage.heeds_what_was_put_off().await;
    assert!(stage.service.beside.is_empty());
}

/// From afar the phone does one thing after the other, and nobody has it do anything for a request that was begun at home.
#[tokio::test(flavor = "multi_thread")]
async fn whoever_needs_the_phone_ends_once_it_is_out_of_reach() {
    let mut stage = Stage::new(true);
    // it would not end by itself
    stage.service.talk.spare = plays(&["open \"Notlar\""]);
    let at_hand = stage.service.beside.sits_down("before").expect("the screen is free");
    let mut asked = Asked::of(&serde_json::from_value(second("Notlarıma bak")).expect("a request")).expect("a request");
    assert!(stage.service.takes_itself(&mut asked, &Catalog::default()).is_none());
    drop(at_hand);
    stage.service.is_afar = true;
    stage.service.let_in(&stage.app);
    assert_eq!(stage.is_at_the_first(&[]).await, told());
    stage.hears(|line| line["task"] == "second" && line["type"] == "failed").await;
}

/// A test that waits for something that does not come must not wait for ever.
async fn soon<T>(comes: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(5), comes).await.expect("it comes soon")
}

/// Somebody who thinks for everybody and says this to each, and whoever asked him: how his instructions begin, and how much he was to think.
async fn thinks_for_all(says: &'static str) -> (String, Arc<Mutex<Vec<(String, Value)>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
    let asked: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
    let hears = asked.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let mut stream = BufReader::new(stream);
            let (mut line, mut length) = (String::new(), 0);
            while stream.read_line(&mut line).await.is_ok_and(|count| count > 2) {
                length = line.to_lowercase().strip_prefix("content-length:").map_or(length, |count| count.trim().parse().expect("a number"));
                line.clear();
            }
            let mut body = vec![0; length];
            // whoever asks may hang up at any moment
            if stream.read_exact(&mut body).await.is_err() {
                continue;
            }
            let body: Value = serde_json::from_slice(&body).expect("a question");
            hears.lock().expect("the list").push((body["messages"][0]["content"].as_str().expect("instructions").chars().take(60).collect(), body["reasoning_effort"].clone()));
            let said = json!({ "choices": [{ "delta": { "content": says } }] });
            let answer = format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {said}\n\ndata: [DONE]\n\n");
            let _ = stream.write_all(answer.as_bytes()).await;
        }
    });
    (base, asked)
}

impl Stage {
    /// He chooses this model of Ollama in the app, which has named it.
    fn chooses(&mut self, model: &str) {
        self.service.brains.take(News::Models(Provider::Ollama, vec![Offered { id: model.into(), efforts: vec![Effort::Low, Effort::High] }])).expect("taken");
        self.wants(json!({ "do": "use", "provider": "ollama", "model": model }));
    }

    fn wants(&mut self, wish: Value) {
        let wish = serde_json::from_value(json!({ "type": "brain", "wish": wish })).expect("a wish of the app");
        assert!(self.service.heed(wish, &mut None, Some(&self.app)).expect("nothing breaks").is_none());
    }
}

/// He may have a request thought about for a minute, but not every step of it, nor what is done beside it.
#[tokio::test(flavor = "multi_thread")]
async fn only_whoever_does_a_request_thinks_as_much_as_he_has_chosen() {
    let mut stage = Stage::new(true);
    stage.chooses("small");
    stage.wants(json!({ "do": "effort", "effort": "high" }));
    assert_eq!(stage.hears(|line| line["used"]["effort"] == "high").await["used"]["model"], "small");
    // the same ones, where a test can hear what they are asked
    let (base, asked) = thinks_for_all("answer \"Sekiz.\"\n").await;
    let Service { talk, keeper, .. } = &mut stage.service;
    for thinker in [&mut talk.mind, &mut talk.thinker, &mut keeper.thinker] {
        let Thinker::Other(endpoint) = thinker else { panic!("he has chosen another one") };
        endpoint.base.clone_from(&base);
    }
    talk.renew();
    let begins = |text: &str| text.chars().take(60).collect::<String>();
    let told = |instructions: &str| asked.lock().expect("the list").iter().filter(|(other, _)| *other == begins(instructions)).map(|(_, effort)| effort.as_str().unwrap_or_default().to_owned()).collect::<Vec<_>>();
    let is_asked = async |instructions: &str, times: usize| while told(instructions).len() < times {
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    // the one at hand, what he is asked before he has finished speaking, and one beside it that gets whoever is warm
    let wish = Wish { id: "zero", is_watched: true, request: "Kaç kıta var", words: "Kaç kıta var", is_called: true, page: None, attachment: None, share: None };
    assert_eq!(stage.service.fulfil(wish, None, Reach::Afar, &Catalog::default(), Some(&mut stage.app)).await.expect("nothing breaks"), Some(ToApp::Answer { text: "Sekiz.".into() }));
    stage.service.guess_ahead("Kaç okyanus var".into(), None, None, &Catalog::default()).await.expect("he is asked");
    soon(is_asked(prompt::system(), 2)).await;
    assert_eq!(stage.is_at_the_first(&[second("Kaç gezegen var")]).await, self::told());
    // it may have come to its end before the first one
    let over = match stage.service.beside.ended.pop_front() {
        Some(over) => over,
        None => soon(stage.service.beside.overs.recv()).await.expect("it is over"),
    };
    stage.service.sees_out(over, Some(&stage.app)).expect("nothing breaks");
    // the moments of a request, the memory, a habit, and what he means by what he says to a card
    stage.service.heed(FromApp::Recount { id: "zero".into(), request: recount::Told { said: "Kaç kıta var".into(), told: "Yedi.".into(), steps: Vec::new() } }, &mut None, Some(&stage.app)).expect("nothing breaks");
    stage.hears(|line| line["type"] == "recounted").await;
    stage.service.keeper.hear(Turn { said: "Bundan sonra müziği Spotify'dan aç".into(), ..Turn::default() }, now().date());
    soon(stage.service.keeper.found()).await.expect("somebody has looked it through");
    let way = ["find \"App Store\" \"Duolingo\"", "tap \"Duolingo\"", "done \"Açık.\""].map(str::to_owned).to_vec();
    let report = Report { outcome: Outcome::Done("Açık.".into()), way, page: String::new(), thoughts: 1, is_out_of_date: false, gap: None, steps: Vec::new(), apps: None, sources: Vec::new() };
    stage.service.draw_lesson("App Store'da Duolingo sayfasını aç", None, &report, true, None).expect("nothing breaks");
    let gate = Gate::by_hand(Need::Login, "ornek.fi'ye giriş yap", "Safari", "com.apple.mobilesafari", &Screen::default(), now());
    let about = gate.card.id();
    jobs::save(&mut stage.service.jobs, Job::of_one("login", "Siparişime bak", false, gate, &[], now())).expect("kept");
    stage.service.listen(FromApp::Consent { about, is_given: false, words: Some("bir dakika".into()), id: Some("login".into()) }, &mut None, Some(&stage.app)).await.expect("nothing breaks");
    soon(is_asked(TEACHER, 1)).await;
    assert_eq!(told(prompt::system()), ["high"; 3]);
    for (who, instructions) in [("recount", recount::instructions()), ("memory", KEEPER.into()), ("teacher", TEACHER.into()), ("listener", handover::LISTENER.into())] {
        let told = told(&instructions);
        assert!(!told.is_empty() && told.iter().all(|effort| effort == "low"), "{who}: {told:?}");
    }
}

/// He chooses somebody else while it is under way.
#[tokio::test(flavor = "multi_thread")]
async fn a_request_beside_keeps_whoever_thinks_for_it() {
    let mut stage = Stage::new(true);
    stage.service.talk.spare = plays(&["answer \"Sekiz.\""]);
    let _at_hand = stage.service.beside.sits_down("first").expect("the screen is free");
    let mut asked = Asked::of(&serde_json::from_value(second("Kaç gezegen var")).expect("a request")).expect("a request");
    assert!(stage.service.takes_itself(&mut asked, &Catalog::default()).is_none());
    stage.chooses("small");
    assert!(matches!(&stage.service.talk.mind, Thinker::Other(endpoint) if endpoint.model == "small"));
    let Beside { wants, lanes, overs, .. } = &mut stage.service.beside;
    while let Some(wanted) = soon(async { tokio::select! { wanted = wants.recv() => wanted, _ = overs.recv() => None } }).await {
        lanes.answers(&wanted, beside::known(&wanted.op, &[]));
    }
    assert_eq!(stage.hears(|line| line["task"] == "second" && (line["type"] == "answer" || line["type"] == "failed")).await["text"], "Sekiz.");
}

impl Service {
    /// Whether nothing of it waits for him any more.
    fn jobs_answered(&self, id: &str) -> bool {
        jobs::find(&self.jobs, id).is_some_and(|job| job.gate(1).is_none())
    }
}

#[test]
fn each_of_several_that_were_cut_off_is_known() {
    let mut jobs = Passing::default();
    for id in ["one", "two", "three"] {
        // one that may have done something for good is not given up for the next one
        let screen = Screen { app: "WhatsApp".into(), ..Screen::default() };
        jobs::Book::new(&mut jobs, id, id, None).intend(crate::core::guard::Risk::Send, &screen, "Ali", "Geliyorum", now()).expect("kept").expect("allowed");
    }
    let left: Vec<String> = shift::left_over(&jobs).into_iter().map(|begun| begun.id).collect();
    assert_eq!(left, ["one", "two", "three"]);
}

#[tokio::test]
async fn the_plans_page_can_pause_and_run_the_row_it_saw() {
    for command in ["pause_plan", "run_plan"] {
        let line = json!({"type":command, "id":1, "task":"Weather", "since":"2026-12-28T07:00:00", "is_paused":true});
        assert!(serde_json::from_value::<FromApp>(line).is_ok(), "{command}");
    }
}

#[tokio::test]
async fn paused_plans_neither_wake_the_phone_nor_catch_up() {
    let mut stage = Stage::new(true);
    let s = &mut stage.service;
    let before = now() - jiff::Span::new().days(2);
    s.plans.add(schedule::parse("daily 08:00").expect("daily"), "Weather", "Every day", before).expect("planned");
    assert!(s.until_next().is_some());
    let old = s.plans.all()[0].key();
    s.heed(FromApp::PausePlan { key: old.clone(), is_paused: true }, &mut None, Some(&stage.app)).expect("paused");
    assert_eq!(s.until_next(), None);
    assert!(!s.needs_the_phone());
    s.own_up(None).expect("nothing missed");
    assert!(s.debts.all().is_empty());
    let paused = s.plans.all()[0].key();
    assert!(!s.plans.pause(&old, false, now()).expect("stale"));
    assert!(s.plans.pause(&paused, false, now()).expect("resumed"));
    assert!(s.until_next().is_some());
    assert_eq!(schedule::missed(s.plans.all(), now()), None);
    assert_eq!(schedule::due(s.plans.all(), now()), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn run_plan_now_uses_the_same_report_once_and_leaves_the_phone_open() {
    let mut stage = Stage::new(true);
    let s = &mut stage.service;
    let when = schedule::parse("daily 08:00").expect("daily");
    s.plans.add(when.clone(), "Bana bir masal anlat", "Her sabah bir masal anlat", now()).expect("planned");
    let key = s.plans.all()[0].key();
    s.opened = Some(Instant::now());
    s.talk.current = plays(&["answer \"Bir varmış.\""]);
    for _ in 0..2 {
        s.run_plan(&key, Reach::Afar, &Catalog::default(), &mut stage.app).await.expect("heard");
    }
    assert!(s.opened.is_none() && s.debts.all().is_empty());
    let row = &s.plans.all()[0];
    assert_eq!(row.when, when);
    assert_eq!(row.last.as_ref().expect("last").said.text, "Bir varmış.");
    let report = stage.hears(|line| line["type"] == "report").await;
    assert_eq!(report, json!({"type":"report","request":key.task,"text":"Bir varmış.","has_worked":true}));
    assert_eq!(stage.heard.lock().expect("heard").iter().filter(|line| line["type"] == "report").count(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn restarting_in_the_middle_of_run_plan_owes_one_report_and_never_runs_the_tap_again() {
    let seal = Seal::new(&[7; 32]);
    let open = |folder: &std::path::Path| {
        let desk = Arc::new(Desk::default());
        desk.turn().lay_out(Jobs::load_from(folder, &seal).expect("jobs"));
        desk.page_of_the_service().expect("open")
    };
    let mut first = Stage::new(true);
    let s = &mut first.service;
    s.jobs = open(&first.folder);
    s.plans.add(schedule::parse("daily 08:00").expect("daily"), "Listeme süt ekle", "Her sabah listeme süt ekle", now()).expect("planned");
    s.talk.current = plays(&["remind \"süt al\"\ndone \"Ekledim.\""]);
    let key = s.plans.all()[0].key();
    let catalog = Catalog::default();
    tokio::select! {
        result = s.run_plan(&key, Reach::Afar, &catalog, &mut first.app) => panic!("the receipt has not come: {result:?}"),
        _ = hears(&first.heard, |line| line["type"] == "order") => {}
    }
    let id = s.plans.all()[0].running.as_ref().expect("begun").job.clone();
    assert_eq!(jobs::find(&s.jobs, &id).expect("written before the order").words, "Her sabah listeme süt ekle");
    // Drop the whole service, retaining only the files a new one would find.
    let mut again = Stage::new(true);
    std::mem::swap(&mut first.folder, &mut again.folder);
    drop(first);
    let s = &mut again.service;
    s.jobs = open(&again.folder);
    s.plans = Plans::load_from(&again.folder, &seal).expect("plans");
    s.debts = Debts::at(&again.folder, &seal).expect("debts");
    s.finish_plans(None).expect("interrupted");
    assert!(jobs::find(&s.jobs, &id).is_some());
    assert!(shift::left_over(&s.jobs).is_empty());
    s.run_plan(&key, Reach::Afar, &catalog, &mut again.app).await.expect("stale");
    assert_eq!(s.plans.all()[0].last.as_ref().expect("last").said, schedule::Said::uncertain());
    assert_eq!(s.debts.all().len(), 1);
    for _ in 0..2 {
        s.told_at = None;
        s.tell_owed(Some(&again.app)).expect("told");
    }
    assert!(Debts::at(&again.folder, &seal).expect("read").all().is_empty());
    assert_eq!(again.hears(|line| line["type"] == "report").await["has_worked"], false);
    let heard = again.heard.lock().expect("heard");
    assert!(!heard.iter().any(|line| line["type"] == "order"));
    assert_eq!(heard.iter().filter(|line| line["type"] == "report").count(), 1);
}

#[tokio::test]
async fn a_plan_that_became_a_job_keeps_its_end() {
    let mut stage = Stage::new(true);
    let s = &mut stage.service;
    s.plans.add(schedule::parse("daily 08:00").expect("daily"), "Weather", "Every day", now()).expect("planned");
    let plan = s.plans.all()[0].clone();
    let id = s.begin_plan(&plan, true, None).expect("written").expect("begun");
    jobs::save(&mut s.jobs, waits(&id).0).expect("a job");
    s.finish_plans(None).expect("a job tells itself");
    assert!(s.debts.all().is_empty() && s.plans.all()[0].running.is_some());
    jobs::end(&mut s.jobs, &id, "Sunny.", true).expect("over");
    s.finish_plans(None).expect("kept");
    let plans = Plans::load_from(&stage.folder, &Seal::new(&[7; 32])).expect("read");
    let last = plans.all()[0].last.as_ref().expect("last");
    assert!(last.said.has_worked && last.said.text == "Sunny.");
}

#[tokio::test]
async fn a_plan_waits_for_the_screen_and_lets_answers_through() {
    let mut stage = Stage::new(true);
    let s = &mut stage.service;
    s.plans.add(schedule::parse("daily 08:00").expect("daily"), "Weather", "Every day", now()).expect("planned");
    let key = s.plans.all()[0].key();
    let run = FromApp::RunPlan { key: key.clone() };
    let seat = s.beside.sits_down("another").expect("free");
    s.run_plan(&key, Reach::Afar, &Catalog::default(), &mut stage.app).await.expect("waits");
    assert_eq!(s.plans.all()[0].key(), key);
    assert_eq!(s.put_off.front(), Some(&run));
    for _ in 0..2 {
        assert_eq!(s.heed(run.clone(), &mut None, Some(&stage.app)).expect("queued"), None);
    }
    let stop = FromApp::Stop { id: "another".into() };
    s.put_off.push_back(stop.clone());
    assert_eq!(s.next_put_off(), Some(stop));
    assert_eq!(s.next_put_off(), None);
    drop(seat);
    assert_eq!(s.next_put_off(), Some(run));
    assert_eq!(s.next_put_off(), None);
}
