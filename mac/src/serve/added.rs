//! What he has added to a request, in the service: somebody looks at it once while everything else goes on, and whoever does the request has the words of that and nothing else. The app and the agent
//! are those of `at_once.rs`, and nobody reaches the phone. Whoever looks at pictures is a made-up model on this Mac. Every picture and text is invented.

use std::collections::BTreeSet;
use std::sync::Mutex;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, WriteHalf};
use tokio::net::TcpListener;
use tokio::sync::watch;

use super::at_once::{Stage, says, told};
use super::*;
use crate::brain::{Endpoint, Thinker};
use crate::bridge::{BridgeDevice, BridgeSender};
use crate::core::catalog::App;
use crate::store::Keep;

const RECEIPT: &str = "/9gB";
const LIST: &str = "/9gC";
const WORDS: &str = "Bunu listeme ekle";
const UNREAD: &str = "Ekte bir şey seçemedim. Daha net bir fotoğrafla yeniden dene.";

/// Whoever looks at pictures here.
#[derive(Clone, Default)]
struct Eyes {
    asked: Arc<Mutex<Vec<String>>>,
    /// How often nobody waited any more for what he had to say.
    left: Arc<Mutex<usize>>,
}

impl Eyes {
    /// Says what this makes of the question, which has the pictures in it, after so long.
    async fn of(stage: &mut Stage, after: Duration, sees: fn(&str) -> &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
        stage.service.talk.thinker = Thinker::Other(Endpoint { base, key: None, model: "eyes".into(), effort: None });
        let eyes = Self::default();
        let all = eyes.clone();
        tokio::spawn(async move {
            while let Ok((mut line, _)) = listener.accept().await {
                let eyes = all.clone();
                tokio::spawn(async move {
                    let (mut question, mut part) = (Vec::new(), [0; 4096]);
                    while !is_whole(&question) {
                        let count = line.read(&mut part).await.expect("a question");
                        question.extend_from_slice(&part[..count]);
                    }
                    let question = String::from_utf8(question).expect("text");
                    eyes.asked.lock().expect("the list").push(question.clone());
                    tokio::select! {
                        _ = line.read(&mut part) => return *eyes.left.lock().expect("the count") += 1,
                        () = tokio::time::sleep(after) => {}
                    }
                    let seen = json!({ "choices": [{ "delta": { "content": sees(&question) } }] });
                    line.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {seen}\n\ndata: [DONE]\n\n").as_bytes()).await.expect("somebody waits");
                });
            }
        });
        eyes
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().expect("the list").clone()
    }

    fn left(&self) -> usize {
        *self.left.lock().expect("the count")
    }
}

fn is_whole(request: &[u8]) -> bool {
    let text = String::from_utf8_lossy(request);
    let Some((head, body)) = text.split_once("\r\n\r\n") else { return false };
    body.len() >= head.lines().find_map(|line| line.to_lowercase().strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0)
}

/// Does each request by what it finds in it, after so many seconds: the first of these parts that stands there, and what it says then. That nobody needs the rest of an answer is no question.
fn does(seconds: f32, ways: &[(&str, &str)]) -> Brain {
    let cases: String = ways.iter().map(|(part, lines)| format!("*{part}*) sleep {seconds}; {};; ", says(lines))).collect();
    Brain::played(&format!("while read -r question; do case \"$question\" in *control_request*) ;; {cases} *) {};; esac; done", says("answer \"Bilmiyorum.\"")))
}

/// What was read stands between its tags, where whoever thinks takes it for content of others.
fn inside(part: &str) -> String {
    format!("'<attachment>'*{part}*'</attachment>'")
}

fn task(id: &str, text: &str, pictures: &[&str]) -> Value {
    json!({ "type": "task", "id": id, "text": text, "attachment": { "pictures": pictures, "text": "" } })
}

/// Every line that the app has heard.
#[derive(Clone)]
struct Heard(Arc<Mutex<Vec<Value>>>);

impl Heard {
    fn lines(&self, is_it: impl Fn(&Value) -> bool) -> Vec<Value> {
        self.0.lock().expect("the list").iter().filter(|line| is_it(line)).cloned().collect()
    }

    /// How it ended, each time the app heard of that.
    fn ends(&self, id: &str) -> Vec<String> {
        let ends = self.lines(|line| line["task"] == id && ["done", "answer", "failed"].iter().any(|kind| line["type"] == *kind));
        ends.iter().filter_map(|line| line["text"].as_str().map(str::to_owned)).collect()
    }

    /// How often he has read that somebody looks at it.
    fn looks(&self, id: &str) -> usize {
        self.lines(|line| line["task"] == id && line["text"] == "Eki inceliyorum" && line["doing"] == "reading").len()
    }

    /// What the app was told to do, each number once.
    fn orders(&self) -> BTreeSet<String> {
        self.lines(|line| line["type"] == "order").iter().filter_map(|line| line["id"].as_str().map(str::to_owned)).collect()
    }
}

/// The app does what it is told from now on, each time it is told, on a phone with an empty page.
async fn obeys(phone: &mut WriteHalf<DuplexStream>, heard: &Heard) {
    let mut known = heard.lines(|_| true).len();
    loop {
        for line in heard.lines(|_| true).split_off(known) {
            known += 1;
            let reply = match (line["type"].as_str(), line["op"]["op"].as_str()) {
                (Some("order"), _) => json!({ "type": "did", "id": line["id"], "is_done": true, "text": "Eklendi." }),
                (Some("bridge"), Some("is_locked")) => json!({ "type": "bridge_result", "id": line["id"], "reply": { "kind": "bool", "value": false } }),
                (Some("bridge"), Some("read_front")) => json!({ "type": "bridge_result", "id": line["id"], "reply": { "kind": "screen", "screen": Screen::default(), "secrets": [], "is_still": true } }),
                (Some("bridge"), Some("open")) => json!({ "type": "bridge_result", "id": line["id"], "reply": { "kind": "pid", "pid": 1 } }),
                (Some("bridge"), _) => json!({ "type": "bridge_result", "id": line["id"], "reply": { "kind": "ok" } }),
                _ => continue,
            };
            phone.write_all(format!("{reply}\n").as_bytes()).await.expect("the line is there");
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// What `Service::attend` does with requests.
async fn attends(service: &mut Service, app: &mut Companion, until: impl Fn() -> bool) {
    let catalog = Catalog::new(vec![App { bundle_id: "com.apple.reminders".into(), name: "Anımsatıcılar".into(), schemes: Vec::new() }]);
    while !until() {
        while let Some(over) = service.beside.ended.pop_front() {
            service.sees_out(over, Some(app)).expect("nothing breaks");
        }
        let message = match service.next_put_off().or_else(|| service.beside.comes_up().map(FromApp::from)) {
            Some(message) => message,
            None => tokio::select! {
                biased;
                Some(over) = service.beside.overs.recv() => {
                    service.beside.ended.push_back(over);
                    continue;
                }
                Some(read) = service.beside.reads.recv() => {
                    service.beside.has_read(read);
                    continue;
                }
                Some(message) = app.incoming.recv() => message,
                Some(wanted) = service.beside.wants.recv() => {
                    service.beside.answers(&wanted, beside::known(&wanted.op, &[]));
                    continue;
                }
                () = tokio::time::sleep(Duration::from_millis(20)) => continue,
            },
        };
        let Some(message) = service.listen(message, &mut None, Some(app)).await.expect("nothing breaks") else { continue };
        let Some(mut asked) = Asked::of(&message) else { continue };
        service.recall(&asked.id);
        let is_begun = service.is_begun(&asked.id);
        let at_hand = if is_begun { None } else { service.takes_itself(&mut asked, &catalog) };
        if !is_begun && at_hand.is_none() {
            continue;
        }
        if at_hand.is_some() {
            let wish = Wish { id: &asked.id, is_watched: true, request: &asked.text, words: &asked.text, is_called: true, page: None, attachment: asked.attachment.as_ref().map(|added| added.text.as_str()), share: None };
            if let Some(result) = service.fulfil(wish, None, Reach::Afar, &catalog, Some(app)).await.expect("nothing breaks") {
                service.remembers(&asked.id, result);
            }
        }
        drop(at_hand);
        service.tell_all(&asked.id, Some(app)).expect("nothing breaks");
    }
}

impl Stage {
    fn heard(&self) -> Heard {
        Heard(self.heard.clone())
    }

    /// The service and the app go on until this is so.
    async fn goes_on(&mut self, until: impl Fn() -> bool) {
        let heard = self.heard();
        let Self { service, app, phone, .. } = self;
        tokio::select! {
            () = attends(service, app, until) => {}
            () = obeys(phone, &heard) => unreachable!("it goes on for ever"),
            () = tokio::time::sleep(Duration::from_secs(10)) => panic!("it does not come to that: {:?}", heard.lines(|line| line.get("task").is_some())),
        }
    }

    /// One more line of the app, which the service may not have to see.
    async fn sends(&mut self, line: &Value) {
        self.phone.write_all(format!("{line}\n").as_bytes()).await.expect("the line is there");
    }
}

/// He says something more meanwhile, and asks for something else, which is done before anybody has looked. Nothing that was read is in the book, and nothing goes to the memory.
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_with_the_first_request_is_looked_at_and_then_it_is_done() {
    let mut stage = Stage::new(true);
    let (heard, eyes) = (stage.heard(), Eyes::of(&mut stage, Duration::from_millis(900), |_| "Fiş\nToplam 84,50 TL").await);
    stage.service.talk.current = does(0.1, &[(&inside("84,50"), "answer \"84,50 lira.\""), ("gezegen", "answer \"Sekiz.\"")]);
    stage.has_said(&[task("first", "Ne ödeyeceğim", &[RECEIPT]), json!({ "type": "say", "id": "first", "text": "Bahşiş verme" }), json!({ "type": "task", "id": "other", "text": "Kaç gezegen var" })]).await;
    stage.goes_on(|| !heard.ends("other").is_empty()).await;
    assert!(heard.ends("other") == ["Sekiz."] && heard.ends("first").is_empty() && heard.looks("first") == 1, "nobody waits for whoever looks");
    stage.goes_on(|| !heard.ends("first").is_empty()).await;
    assert_eq!(heard.ends("first"), ["84,50 lira."]);
    assert_eq!(heard.lines(|line| line["type"] == "heard" && line["task"] == "first").len(), 1);
    let asked = eyes.asked();
    assert!(asked.len() == 1 && asked[0].contains(&format!("base64,{RECEIPT}")) && asked[0].contains("Ne ödeyeceğim") && asked[0].contains("You look at pictures"));
    assert!(!stage.service.keeper.said().iter().any(|said| said.contains("ödeyeceğim")) && !format!("{:?}", stage.service.jobs.all()).contains("84,50"));
}

/// It is looked at, begun and over while the first one still thinks.
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_with_one_more_request_is_looked_at_beside_the_one_at_hand() {
    let mut stage = Stage::new(true);
    let (heard, eyes) = (stage.heard(), Eyes::of(&mut stage, Duration::from_millis(200), |_| "Toplam 84,50 TL").await);
    stage.service.talk.current = Brain::played(&format!("read -r question; sleep 2; {}; cat > /dev/null", says("answer \"Bir varmış.\"")));
    stage.service.talk.spare = does(0.1, &[(&inside("84,50"), "answer \"84,50 lira.\"")]);
    assert_eq!(stage.does_the_first(&[task("second", "Ne ödeyeceğim", &[RECEIPT])]).await, told());
    assert_eq!((stage.service.beside.ended.len(), heard.ends("second"), eyes.asked().len()), (1, vec!["84,50 lira.".to_owned()], 1));
}

/// There is no other way than that of the service itself. What comes after it does not wait for whoever looks, and nobody looks again if the app asks for it once more.
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_from_afar_is_looked_at_while_others_are_done() {
    let mut stage = Stage::new(true);
    let (heard, eyes) = (stage.heard(), Eyes::of(&mut stage, Duration::from_millis(900), |_| "Toplam 84,50 TL").await);
    stage.service.talk.current = does(0.1, &[(&inside("84,50"), "answer \"84,50 lira.\""), ("gezegen", "answer \"Sekiz.\"")]);
    stage.service.is_afar = true;
    stage.service.let_in(&stage.app);
    let receipt = task("first", "Ne ödeyeceğim", &[RECEIPT]);
    stage.has_said(&[receipt.clone(), json!({ "type": "task", "id": "other", "text": "Kaç gezegen var" }), receipt]).await;
    let (own, _theirs) = tokio::io::duplex(64);
    let app = std::mem::replace(&mut stage.app, Companion::with_chats_for_a_test(own, true, stage.service.beside.sorts()));
    let (tell_outside, (_shut, is_shut), mut guess) = (watch::channel(false).0, watch::channel(true), None);
    let ends = async {
        while heard.ends("first").is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::select! {
        _ = stage.service.listen_from_afar(app, None, std::future::pending(), &tell_outside, is_shut, &mut guess) => panic!("the app is still on the line"),
        ends = tokio::time::timeout(Duration::from_secs(10), ends) => ends.expect("it is done"),
    }
    let answers: Vec<Value> = heard.lines(|line| line["type"] == "answer").iter().map(|line| line["text"].clone()).collect();
    assert_eq!((answers, heard.looks("first"), eyes.asked().len()), (vec![json!("Sekiz."), json!("84,50 lira.")], 2, 1));
}

/// The app asks for it again as soon as it has a line, with what was added: while it is looked at, and after it is over.
#[tokio::test(flavor = "multi_thread")]
async fn after_a_broken_line_nobody_looks_twice_and_nothing_is_done_twice() {
    let mut stage = Stage::new(true);
    let (heard, eyes) = (stage.heard(), Eyes::of(&mut stage, Duration::from_millis(500), |_| "Süt").await);
    stage.service.talk.current = does(0.1, &[(&inside("Süt"), "remind \"süt al\"\ndone \"Ekledim.\"")]);
    let asks = task("first", WORDS, &[LIST]);
    for count in [1, 2] {
        stage.has_said(std::slice::from_ref(&asks)).await;
        stage.goes_on(|| heard.looks("first") == count).await;
    }
    stage.goes_on(|| !heard.ends("first").is_empty()).await;
    // how it ended is known where the line comes in
    stage.sends(&asks).await;
    stage.goes_on(|| heard.ends("first").len() == 2).await;
    assert_eq!((heard.ends("first"), heard.orders().len(), heard.looks("first"), eyes.asked().len()), (vec!["Ekledim.".to_owned(); 2], 1, 2, 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_while_it_is_looked_at_ends_all_of_it() {
    let mut stage = Stage::new(true);
    let (heard, eyes) = (stage.heard(), Eyes::of(&mut stage, Duration::from_secs(30), |_| "Süt").await);
    stage.service.talk.current = does(0.1, &[]);
    stage.has_said(&[task("first", WORDS, &[LIST])]).await;
    stage.goes_on(|| eyes.asked().len() == 1).await;
    assert!(!stage.service.beside.is_empty());
    stage.has_said(&[json!({ "type": "stop", "id": "first" })]).await;
    stage.goes_on(|| eyes.left() == 1).await;
    assert!(stage.service.beside.is_empty() && stage.service.talk.last_used.is_none() && heard.ends("first").is_empty(), "nobody begins with it");
}

/// Both are under way at the same time, one in the hands of the service and the other one beside it, and either may come to its order first. Of the same picture the app does one thing once.
#[tokio::test(flavor = "multi_thread")]
async fn the_same_words_with_two_pictures_are_two_requests() {
    for (pictures, seconds, orders) in [([RECEIPT, LIST], [0.1, 0.5], 2), ([RECEIPT, LIST], [0.8, 0.1], 2), ([LIST, LIST], [0.1, 0.5], 1)] {
        let mut stage = Stage::new(true);
        Eyes::of(&mut stage, Duration::from_millis(100), |question| if question.contains(RECEIPT) { "Ekmek" } else { "Süt" }).await;
        let ways = [(inside("Ekmek"), "remind \"ekmek al\"\ndone \"Ekledim.\""), (inside("Süt"), "remind \"süt al\"\ndone \"Ekledim.\"")];
        let ways: Vec<(&str, &str)> = ways.iter().map(|(part, lines)| (part.as_str(), *lines)).collect();
        (stage.service.talk.current, stage.service.talk.spare) = (does(seconds[0], &ways), does(seconds[1], &ways));
        let heard = stage.heard();
        stage.has_said(&[task("first", WORDS, &pictures[..1]), task("second", WORDS, &pictures[1..])]).await;
        stage.goes_on(|| !heard.ends("first").is_empty() && !heard.ends("second").is_empty()).await;
        assert_eq!(([heard.ends("first"), heard.ends("second")], heard.orders().len()), ([vec!["Ekledim.".to_owned()], vec!["Ekledim.".to_owned()]], orders), "{pictures:?} {seconds:?}");
    }
}

/// An app that did not hear it asks again, and hears just that. Too much of it, or nothing, no app of ours sends.
#[tokio::test(flavor = "multi_thread")]
async fn what_cannot_be_read_is_told_and_nothing_is_begun() {
    let mut stage = Stage::new(true);
    let (heard, eyes) = (stage.heard(), Eyes::of(&mut stage, Duration::ZERO, |_| "UNREADABLE.").await);
    let dark = task("dark", WORDS, &[LIST]);
    stage.has_said(&[dark.clone(), task("many", WORDS, &[LIST; 9]), task("empty", WORDS, &[""]), task("nothing", WORDS, &[])]).await;
    stage.goes_on(|| ["dark", "many", "empty", "nothing"].iter().all(|id| !heard.ends(id).is_empty())).await;
    stage.sends(&dark).await;
    stage.goes_on(|| heard.ends("dark").len() == 2).await;
    assert_eq!(["dark", "many", "empty", "nothing"].map(|id| heard.ends(id)), [vec![UNREAD.to_owned(); 2], vec![UNREAD.into()], vec![UNREAD.into()], vec![UNREAD.into()]]);
    assert!(eyes.asked().len() == 1 && stage.service.beside.is_empty() && stage.service.talk.last_used.is_none());
}

/// The phone would lock itself for the first of them, a habit would answer the second, and the third is about the memory. A text nobody has to look at.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_that_goes_by_the_words_answers_it() {
    let mut stage = Stage::new(true);
    let (heard, eyes) = (stage.heard(), Eyes::of(&mut stage, Duration::ZERO, |_| "?").await);
    stage.service.habits.learn("Faturayı oku", vec!["answer \"Alışkanlık.\"".into()], now()).expect("kept");
    stage.service.talk.current = does(0.1, &[(&inside("Gizli"), "answer \"Ekte yazıyor.\""), ("Peki", "answer \"Aynısı.\"")]);
    for (id, words) in [("lock", "Telefonu kilitle"), ("habit", "Faturayı oku"), ("memory", "Hakkımda ne biliyorsun")] {
        stage.has_said(&[json!({ "type": "task", "id": id, "text": words, "attachment": { "pictures": [], "text": "Gizli" } })]).await;
        stage.goes_on(|| !heard.ends(id).is_empty()).await;
        assert_eq!((heard.ends(id), heard.looks(id)), (vec!["Ekte yazıyor.".to_owned()], 0), "{words}");
    }
    // what he says next about it is his own again
    stage.has_said(&[json!({ "type": "task", "id": "next", "text": "Peki sonra ne olacak" })]).await;
    stage.goes_on(|| !heard.ends("next").is_empty()).await;
    assert_eq!((heard.ends("next"), stage.service.keeper.said(), eyes.asked().len()), (vec!["Aynısı.".to_owned()], vec!["Peki sonra ne olacak"], 0));
}

/// Without anything added somebody is asked to make a habit of it each time. With it nobody is, nor for what he says next in that talk, which may be about it.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_learned_from_it() {
    const WAY: &str = "open \"Safari\" at \"https://www.apple.com/?q=Gizli\"\ndone \"Buldum.\"";
    let catalog = Catalog::new(vec![App { bundle_id: "com.apple.mobilesafari".into(), name: "Safari".into(), schemes: Vec::new() }]);
    for (attachment, lessons) in [(None, 2), (Some("Gizli"), 0)] {
        let mut stage = Stage::new(true);
        let (heard, teacher) = (stage.heard(), Eyes::of(&mut stage, Duration::ZERO, |_| "no").await);
        stage.service.talk.current = does(0.1, &[("sayfas", WAY)]);
        for (id, words, attachment) in [("first", "Safari'de bunun sayfasını aç", attachment), ("next", "Safari'de elmanın sayfasını göster", None)] {
            let wish = Wish { id, is_watched: true, request: words, words, is_called: true, page: None, attachment, share: None };
            let (sender, mut pump) = BridgeSender::new();
            let mut device = BridgeDevice::new(sender);
            let Stage { service, app, phone, .. } = &mut stage;
            tokio::select! {
                result = service.fulfil(wish, None, Reach::Bridge(&mut device, &mut pump), &catalog, Some(app)) => assert_eq!(result.expect("nothing breaks"), Some(ToApp::Done { text: "Buldum.".into() })),
                () = obeys(phone, &heard) => unreachable!("it goes on for ever"),
            }
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(teacher.asked().len(), lessons, "{attachment:?}");
    }
}

/// Claude Code has no door of its own for pictures, and is asked with them all the same.
#[tokio::test]
async fn claude_code_looks_at_pictures_as_well() {
    let claude = || Brain::played(&format!("read -r question; case \"$question\" in *{RECEIPT}*image/jpeg*{LIST}*image/jpeg*) {};; *) {};; esac; cat > /dev/null", says("Fiş ve liste"), says("UNREADABLE")));
    let (both, none) = (claude().inspect("Ne yazıyor", vec![RECEIPT.into(), LIST.into()]).await, claude().inspect("Ne yazıyor", vec!["no picture".into()]).await);
    assert_eq!((both.expect("an answer").as_str(), none.expect("an answer").as_str()), ("Fiş ve liste", ""));
}
