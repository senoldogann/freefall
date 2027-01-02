//! A request that is done inside the app of the phone, without a Mac. The app is played here: whatever goes to it and comes from it is a
//! line of JSON, and its hands are the simulated phone behind `alone::perform`.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use freefall::brain::{Brain, BrainError, Endpoint, Thinker};
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::companion::{FromApp, ToApp};
use freefall::consent::{Inquiry, TIME_TO_ANSWER};
use freefall::core::atlas::Atlas;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::core::prompt;
use freefall::here::{Line, Minds, Planning, Shelf, Wish, carry_out, known, speaking};
use freefall::jobs::Lasting;
use freefall::ports::{Device, Mind};
use freefall::store::{Keep, Passing};
use freefall::watch::Until;
use freefall::web::{Found, Question, Web};
use phone::request::Voice;
use phone::{Fate, World};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

fn apps() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![app("com.apple.mobilesafari", "Safari"), app("com.spotify.client", "Spotify"), app("net.whatsapp.WhatsApp", "WhatsApp"), app("com.apple.mobiletimer", "Saat"), app("com.apple.mobilenotes", "Notlar")])
}

/// Nobody who thinks.
fn nobody() -> Brain {
    Brain::Nobody { why: "nobody thinks in this test".into() }
}

/// What the owner does with a question.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Owner {
    Yes,
    Words(bool),
    Add,
    No,
    Nothing,
    YesAfter(Duration),
    /// The phone sleeps for so long before he says yes. No timer notices that.
    YesAfterSleep(Duration),
    /// The same without an answer.
    NothingAfterSleep(Duration),
    /// The app goes while he is asked.
    HangUp,
}

/// What goes wrong, at the operation of the hands with this number. A keyboard that is let go is not counted: nobody waits for that.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Trouble {
    Nothing,
    /// He says stop while it is done.
    Stop(usize),
    /// He says it as soon as the opening of an answer is there.
    StopWhenTold,
    AddWhenTold,
    AddWhileTyping,
    AddWhileWaiting,
    /// From then on nothing is done, and every answer is ax_closed.
    Closed(usize),
    /// This one is done, and its answer is ax_closed as all after it.
    Lost(usize),
    /// The app hangs up.
    HangUp(usize),
    Locked,
}

/// What the app has seen.
#[derive(Debug, Default)]
struct Seen {
    lines: Vec<Value>,
    asked: Vec<Inquiry>,
    ops: usize,
    /// How often something had been pressed when he said stop.
    presses: Option<usize>,
}

fn sent(to: &mpsc::UnboundedSender<FromApp>, line: &Value) {
    let line = serde_json::from_str::<FromApp>(&line.to_string()).expect("a line of the app");
    // it may be over by then
    let _ = to.send(line);
}

/// The app: its hands, the owner in front of it, and what it does by itself.
async fn attend(world: &World, mut from: mpsc::UnboundedReceiver<ToApp>, to: mpsc::UnboundedSender<FromApp>, owner: Owner, trouble: Trouble, slept: &AtomicU64) -> Seen {
    let (mut hands, mut seen) = (world.phone(&Fate::new(&[])), Seen::default());
    while let Some(message) = from.recv().await {
        let line: Value = serde_json::from_str(&serde_json::to_string(&message).expect("written")).expect("read");
        seen.lines.push(line.clone());
        match line["type"].as_str() {
            Some("bridge") => {
                let op: BridgeOp = serde_json::from_value(line["op"].clone()).expect("an operation");
                let at = if op == BridgeOp::LetGo { usize::MAX } else { seen.ops };
                seen.ops += usize::from(op != BridgeOp::LetGo);
                if trouble == Trouble::Stop(at) {
                    sent(&to, &json!({ "type": "stop", "id": "a1" }));
                }
                if trouble == Trouble::AddWhileTyping && matches!(op, BridgeOp::TypeText { .. }) {
                    sent(&to, &json!({"type":"say", "id":"a1", "text":"gönderme"}));
                }
                let reply = match (op, trouble) {
                    (BridgeOp::Picture, _) => BridgeReply::Picture { image_b64: "/9j/2Q==".into() },
                    (_, Trouble::HangUp(from)) if at >= from && at != usize::MAX => return seen,
                    (_, Trouble::Closed(from)) if at >= from => BridgeReply::AxClosed,
                    (BridgeOp::IsLocked, _) => BridgeReply::Bool { value: trouble == Trouble::Locked },
                    (BridgeOp::Apps, _) => BridgeReply::Apps { apps: hands.apps().await.expect("apps") },
                    (op, _) => freefall::alone::perform(&mut hands, op, phone::HOME).await,
                };
                let reply = if matches!(trouble, Trouble::Lost(from) if at >= from) { BridgeReply::AxClosed } else { reply };
                if trouble == Trouble::Stop(at) {
                    seen.presses = Some(world.presses());
                }
                sent(&to, &json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
            }
            Some("ask") => {
                let inquiry: Inquiry = serde_json::from_value(line).expect("a question");
                let answer = |is_given: bool| json!({ "type": "consent", "about": inquiry.id(), "is_given": is_given });
                match owner {
                    Owner::Words(given) => {
                        let mut line = answer(given);
                        line["words"] = json!("öde");
                        sent(&to, &line);
                    }
                    Owner::Add => {
                        sent(&to, &json!({"type":"say", "id":"a1", "text":"bekle"}));
                        sent(&to, &answer(true));
                    }
                    Owner::Yes => sent(&to, &answer(true)),
                    Owner::No => sent(&to, &answer(false)),
                    Owner::Nothing => {}
                    Owner::HangUp => return seen,
                    Owner::NothingAfterSleep(time) => drop(slept.fetch_add(time.as_secs(), Ordering::SeqCst)),
                    Owner::YesAfter(time) => {
                        let (to, yes) = (to.clone(), answer(true));
                        tokio::spawn(async move {
                            tokio::time::sleep(time).await;
                            sent(&to, &yes);
                        });
                    }
                    Owner::YesAfterSleep(time) => {
                        slept.fetch_add(time.as_secs(), Ordering::SeqCst);
                        sent(&to, &answer(true));
                    }
                }
                seen.asked.push(inquiry);
            }
            Some("helpers") if trouble == Trouble::AddWhileWaiting && seen.lines.iter().filter(|line| line["type"] == "helpers").count() == 1 => {
                sent(&to, &json!({"type":"say", "id":"a1", "text":"vazgeçtim"}));
            }
            Some("opening") if trouble == Trouble::AddWhenTold => sent(&to, &json!({"type":"say", "id":"a1", "text":"kısalt"})),
            Some("opening") if trouble == Trouble::StopWhenTold => sent(&to, &json!({ "type": "stop", "id": "a1" })),
            Some("order") => sent(&to, &json!({ "type": "did", "id": line["id"], "is_done": true, "text": "Kuruldu." })),
            _ => {}
        }
    }
    seen
}

/// How a request ended: the one last line, and what came before it.
#[derive(Debug)]
struct End {
    kind: String,
    text: String,
    seen: Seen,
}

impl End {
    fn is(&self, kind: &str, part: &str) -> bool {
        self.kind == kind && self.text.contains(part)
    }

    fn lines(&self, kind: &str) -> usize {
        self.seen.lines.iter().filter(|line| line["type"] == kind).count()
    }
}

struct Request<'a> {
    wish: Wish<'a>,
    mode: Mode,
    lasting: Lasting,
    owner: Owner,
    trouble: Trouble,
}

/// He called for it in the usual mode, and his yes is needed for nothing.
fn said(words: &str) -> Request<'_> {
    Request { wish: Wish { id: "a1", words, is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO }, mode: Mode::Smart, lasting: Lasting::Kept, owner: Owner::Nothing, trouble: Trouble::Nothing }
}

async fn done<M: Mind>(world: &World, request: &Request<'_>, mind: &mut M, book: &mut dyn Keep) -> End {
    done_with(world, request, mind, book, None).await
}

async fn done_with<M: Mind>(world: &World, request: &Request<'_>, mind: &mut M, book: &mut dyn Keep, web: Option<Web>) -> End {
    let (tell, from) = mpsc::unbounded_channel();
    let (to, mut incoming) = mpsc::unbounded_channel();
    let (start, slept) = (Instant::now(), AtomicU64::new(0));
    let clock = || start.elapsed() + Duration::from_secs(slept.load(Ordering::SeqCst));
    let work = async {
        // the app hears nothing more once this is over
        let outgoing = tell;
        let mut first = Some(mind);
        let mut maker = || first.take();
        let minds = Minds { web, ..Minds::alone(&mut maker) };
        carry_out(&request.wish, request.mode, &apps(), minds, Shelf { jobs: book, lasting: request.lasting, planning: Planning::default(), layouts: None, habits: &[], facts: &[], ways: &[], atlas: &Atlas::default(), memory: None }, Line { incoming: &mut incoming, outgoing: &outgoing, turns: &phone::alone() }, &clock).await.last
    };
    let (last, seen) = tokio::join!(work, attend(world, from, to, request.owner, request.trouble, &slept));
    let last: Value = serde_json::from_str(&serde_json::to_string(&last).expect("written")).expect("read");
    let is_last = |line: &Value| ["done", "answer", "failed", "rests"].contains(&line["type"].as_str().unwrap_or_default());
    assert!(is_last(&last) && !seen.lines.iter().any(is_last), "exactly one last line: {last}, {:?}", seen.lines);
    let mut ops = seen.lines.iter().filter(|line| line["type"] == "bridge");
    // A job that rests may have asked about the lock after letting go of the keyboard.
    if last["type"] == "rests" {
        assert!(ops.any(|line| line["op"]["op"] == "let_go"));
    } else {
        assert!(matches!(request.trouble, Trouble::HangUp(_)) || request.owner == Owner::HangUp || ops.next_back().is_none_or(|line| line["op"]["op"] == "let_go"), "our keyboard would stay");
    }
    End { kind: last["type"].as_str().unwrap_or_default().into(), text: last["text"].as_str().unwrap_or_default().into(), seen }
}

// Without a thought

#[test]
fn only_what_needs_neither_a_thought_nor_a_yes_is_known() {
    for words in ["Telefonu kilitle", "Feneri aç", "Spotify'ı aç", "Geri dön", "Aşağı kaydır"] {
        assert!(known(words, Mode::Smart, &apps()).is_some(), "{words}");
    }
    for words in ["Wi-Fi'ı kapat", "Telefonu yeniden başlat", "Spotify uygulamasını sil", "Ana ekranımı düzenle", "Ali'ye geliyorum yaz", "Ekşi Sözlük'ü aç"] {
        assert_eq!(known(words, Mode::Smart, &apps()), None, "{words}");
        assert_eq!(known(words, Mode::Full, &apps()), None, "{words}");
    }
    assert_eq!(known("Feneri aç", Mode::Ask, &apps()), None);
    assert!(known("Telefonu kilitle", Mode::Ask, &apps()).is_some(), "nobody is asked for that");
}

#[tokio::test(start_paused = true)]
async fn what_is_known_is_done_with_nobody_who_thinks() {
    for words in ["Telefonu kilitle", "Feneri aç", "Spotify'ı aç", "Aşağı kaydır"] {
        let world = World::new();
        world.open(&["com.apple.mobiletimer"]);
        let end = done(&world, &said(words), &mut nobody(), &mut Passing::default()).await;
        assert!(end.kind == "done" && end.seen.asked.is_empty(), "{words}: {end:?}");
        let is_there = match words {
            "Telefonu kilitle" => world.count("Lock") == 1,
            "Feneri aç" => world.is_on("El Feneri"),
            "Spotify'ı aç" => world.apps().0 == "com.spotify.client",
            _ => world.moves() == 1,
        };
        assert!(is_there, "{words}: {:?}", world.facts());
    }
}

#[tokio::test(start_paused = true)]
async fn whoever_needs_a_thought_hears_that_there_is_nobody() {
    let world = World::new();
    let end = done(&world, &said("Ali'ye geliyorum yaz"), &mut nobody(), &mut Passing::default()).await;
    assert!(end.is("failed", "düşünmem gerekiyor") && world.facts().is_empty(), "{end:?}");
}

#[tokio::test(start_paused = true)]
async fn on_a_locked_phone_nothing_is_done() {
    let world = World::new();
    let end = done(&world, &Request { trouble: Trouble::Locked, ..said("Feneri aç") }, &mut nobody(), &mut Passing::default()).await;
    assert!(end.is("failed", "kilitli") && end.seen.ops == 1 && !world.is_on("El Feneri"), "{end:?}");
}

// While he speaks

/// What comes of it after so many milliseconds since the last look, with this page before him.
fn ahead(words: &str, seen: Option<&speaking::Seen>, looked_ms: Option<u64>, opened: Option<&str>) -> speaking::Next {
    speaking::next(&speaking::Hearing { words, mode: Mode::Smart, seen, since_look: looked_ms.map(Duration::from_millis), opened }, &apps())
}

fn looks(next: &speaking::Next) -> bool {
    next.opens.is_none() && matches!(next.op, Some(BridgeOp::ReadFront { .. }))
}

#[test]
fn the_app_he_names_opens_once_and_what_he_looks_at_is_read_now_and_then() {
    assert!(looks(&ahead("", None, None, None)), "he has only just called");
    assert!(looks(&ahead("bunu", None, Some(900), None)) && ahead("bunu", None, Some(899), None).op.is_none());
    let next = ahead("WhatsApp'tan Ali'ye", None, Some(100), None);
    assert!(!next.is_known && next.opens.as_deref() == Some("net.whatsapp.WhatsApp") && matches!(next.op, Some(BridgeOp::Open { link: None, .. })), "{next:?}");
    // it is open, and what is on its page is read once he is done
    assert_eq!(ahead("WhatsApp'tan Ali'ye geliyorum", None, None, Some("net.whatsapp.WhatsApp")), speaking::Next::default());
    // nothing has to come to the front for these, whether he is asked first or not
    for words in ["Telefonu kilitle", "Spotify'ı kapat", "Spotify uygulamasını sil"] {
        let next = ahead(words, None, None, None);
        assert!(next.op.is_none(), "{words}: {next:?}");
    }
    assert!(ahead("Telefonu kilitle", None, None, None).is_known && !ahead("Spotify uygulamasını sil", None, None, None).is_known);
}

/// What opens while the sentence grows word by word, as the app hears it, with this page before him.
fn opened(sentence: &str, seen: Option<&speaking::Seen>) -> Option<(String, String)> {
    let words: Vec<&str> = sentence.split_whitespace().collect();
    (1..=words.len()).find_map(|count| {
        let said = words[..count].join(" ");
        ahead(&said, seen, Some(100), None).opens.map(|app| (said, app))
    })
}

#[test]
fn a_growing_sentence_opens_only_what_it_is_about_whatever_the_verb_will_be() {
    let whatsapp = "net.whatsapp.WhatsApp";
    for (sentence, at, app) in [
        ("WhatsApp'tan Ali'ye geliyorum yaz", "WhatsApp'tan", whatsapp),
        ("Spotify'da caz çal", "Spotify'da", "com.spotify.client"),
        ("Notlar'da alışveriş listesini bul", "Notlar'da", "com.apple.mobilenotes"),
        ("Spotify'ı aç", "Spotify'ı aç", "com.spotify.client"),
        ("Bana WhatsApp mesajlarını oku", "Bana WhatsApp mesajlarını", whatsapp),
    ] {
        assert_eq!(opened(sentence, None), Some((at.to_owned(), app.to_owned())), "{sentence}");
    }
    // closing it would bring him home instead of back to where he was, and what he points at would be gone
    for sentence in ["Spotify'ı kapat", "Spotify uygulamasını sil", "WhatsApp'ı kapat", "Buna WhatsApp'ta gördüm diye cevap yaz", "Bu fotoğrafı WhatsApp'tan Ali'ye gönder"] {
        assert_eq!(opened(sentence, None), None, "{sentence}");
    }
}

#[test]
fn something_on_his_page_with_the_name_of_an_app_is_not_that_app() {
    let tab = |label: &str| {
        let item = json!({ "object": { "pid": 1, "id": 7, "is_app": false }, "role": "tab", "label": label, "value": "", "whole": null, "is_selected": false, "is_enabled": true, "is_focused": false, "is_web": false,
            "frame": { "x": 0.0, "y": 0.0, "width": 80.0, "height": 40.0 } });
        let mut screen = serde_json::to_value(freefall::core::screen::Screen::default()).expect("written");
        (screen["bundle_id"], screen["items"]) = (json!("com.example.office"), json!([item]));
        speaking::Seen { reply: BridgeReply::Screen { screen: serde_json::from_value(screen).expect("a page"), secrets: Vec::new(), is_still: true }, age: Duration::from_millis(300) }
    };
    let seen = tab("Notlar");
    assert_eq!(opened("Notlar sekmesine geç", Some(&seen)), None);
    assert!(ahead("Notlar sekmesine geç", Some(&seen), Some(300), None).is_known);
    assert!(opened("Notlar sekmesine geç", None).is_some(), "nobody has seen his page");
    // a name alone may be the beginning of anything
    assert!(!ahead("Ekran Süresi", Some(&tab("Ekran Süresi")), Some(300), None).is_known);
}

#[tokio::test(start_paused = true)]
async fn a_page_that_was_read_while_he_spoke_is_not_read_again() {
    let world = World::new();
    world.open(&["com.apple.mobiletimer"]);
    let page = async |age: u64| {
        let reply = freefall::alone::perform(&mut world.phone(&Fate::new(&[])), BridgeOp::ReadFront { skeleton: Default::default(), asks_for_code: false, until: Until::Now }, phone::HOME).await;
        speaking::Seen { reply, age: Duration::from_millis(age) }
    };
    // he names what stands there, and that is known before he is done
    let seen = page(300).await;
    assert!(ahead("06:41 düğmesine bas", Some(&seen), Some(300), None).is_known);
    assert!(!ahead("06:41 düğmesine bas", Some(&page(1_600).await), Some(300), None).is_known, "he may be somewhere else by now");
    for (age, reads) in [(300, 0), (1_600, 1)] {
        let request = Request { wish: Wish { seen: Some(page(age).await), ..said("Burada ne yazıyor").wish }, ..said("Burada ne yazıyor") };
        let end = done(&world, &request, &mut Voice::new(&["answer \"Bir alarm.\""]), &mut Passing::default()).await;
        let count = end.seen.lines.iter().filter(|line| line["op"]["op"] == "read_front").count();
        assert!(end.kind == "answer" && count == reads, "{age}: {end:?}");
    }
}

// With somebody who thinks

const MESSAGE: &[&str] = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""];
const WORDS: &str = "WhatsApp'tan Ali'ye geliyorum yaz";
const SENT: &str = "mesaj: Ali: Geliyorum";
/// Longer than the whole request takes, and shorter than anything waits for somebody who does not answer.
const SOON: Duration = Duration::from_secs(15);

/// Writes the message, and says this if something did not work.
fn writer(then: &'static [&'static str]) -> Voice {
    let mut voice = Voice::new(MESSAGE);
    voice.then(then);
    voice
}

#[tokio::test(start_paused = true)]
async fn an_app_is_opened_and_its_rows_are_pressed() {
    let world = World::new();
    let mut mind = Voice::new(&["open \"Saat\"", "tap \"06:41\"", "done \"Alarmın açık.\""]);
    let end = done(&world, &said("Sabahki alarmımı göster"), &mut mind, &mut Passing::default()).await;
    assert!(end.is("done", "Alarmın açık.") && end.lines("working") > 2, "{end:?}");
    assert_eq!((world.page().as_str(), mind.asked.len()), ("alarm:06:41", 1));
}

/// Takes its time to think, so that whatever comes late still finds the request open.
struct Slow(Voice);

impl Mind for Slow {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        tokio::time::sleep(Duration::from_secs(8)).await;
        self.0.ask(message, picture).await
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        self.0.next_line().await
    }
}

/// Writes each line as a model does: half of it at once, the rest three seconds later.
struct Writing {
    voice: Voice,
    written: watch::Sender<String>,
}

impl Writing {
    fn new(voice: Voice) -> Self {
        Self { voice, written: watch::Sender::new(String::new()) }
    }
}

impl Mind for Writing {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.voice.ask(message, picture).await
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        let Some(line) = self.voice.next_line().await? else { return Ok(None) };
        let half = line.char_indices().nth(line.chars().count() / 2).map_or(line.len(), |(at, _)| at);
        let end = Instant::now() + Duration::from_secs(3);
        self.written.send_replace(line[..half].to_owned());
        if line == SUMMARY {
            // A second piece in the same frame does not make another update or put off the end.
            tokio::time::sleep(Duration::from_millis(20)).await;
            self.written.send_replace(line[..line.floor_char_boundary(half + 8)].to_owned());
        }
        tokio::time::sleep_until(end).await;
        self.written.send_replace(String::new());
        Ok(Some(line))
    }

    fn written(&self) -> Option<watch::Receiver<String>> {
        Some(self.written.subscribe())
    }
}

const SUMMARY: &str = "answer \"Faturan 84,30 €, son gün 9 Ocak.\\n\\n## Ayrıntı\\n- Dönem: Aralık\\n- Sağlayıcı: Kuzey Enerji\\n- Tutar: 84,30 €\\n- Son gün: 9 Ocak\\n- Ödeme: henüz yapılmadı\"";

fn openings(end: &End) -> Vec<String> {
    end.seen.lines.iter().filter(|line| line["type"] == "opening").map(|line| line["text"].as_str().unwrap_or_default().to_owned()).collect()
}

/// On 2026-12-29 he heard a long answer only once it was written to its end, 8.5 s after it was begun. Its opening is said as soon as it is
/// written; that it came while the line was still being written is shown by its being there at all, because nothing is said once the line is whole.
#[tokio::test(start_paused = true)]
async fn the_opening_of_a_long_answer_is_said_before_its_end() {
    let world = World::new();
    let end = done(&world, &said("Son elektrik faturamı özetle"), &mut Writing::new(Voice::new(&[SUMMARY])), &mut Passing::default()).await;
    assert!(end.is("answer", "## Ayrıntı"), "{end:?}");
    assert_eq!(openings(&end), ["Faturan 84,30 €, son gün 9 Ocak."]);
    // a short one is said as a whole, as before
    let end = done(&world, &said("Faturam ne kadar"), &mut Writing::new(Voice::new(&["answer \"84,30 €.\""])), &mut Passing::default()).await;
    assert!(end.is("answer", "84,30 €.") && openings(&end).is_empty(), "{end:?}");
}

const FOUND: &str = "Maç cumartesi 20.00'de.\n\n## Ayrıntı\n- Rakip: Göztepe\n- Yer: Kadıköy\n- Biletler satışta";

/// Somebody who searches: after four seconds the opening is there, if there is one, and after eleven this comes of it.
fn searching(opening: Option<&'static str>, end: Result<&'static str, &'static str>) -> Web {
    let (web, mut questions) = mpsc::unbounded_channel::<Question>();
    tokio::spawn(async move {
        while let Some(question) = questions.recv().await {
            tokio::time::sleep(Duration::from_secs(4)).await;
            if let Some(text) = opening {
                question.writing.send_replace(text.to_owned());
                let _ = question.opening.send(text.to_owned());
            }
            tokio::time::sleep(Duration::from_secs(7)).await;
            let _ = question.reply.send(end.map(|text| Found { text: text.to_owned(), sources: Vec::new() }).map_err(|why| freefall::web::Failure::Other(why.into())));
        }
    });
    web
}

#[tokio::test(start_paused = true)]
async fn new_words_wake_the_agent_waiting_for_a_helper() {
    let mut mind = Voice::new(&[r#"help "Roma" "otel""#, "wait"]);
    mind.then(&[r#"fail "Durdum.""#]);
    let start = Instant::now();
    let request = Request { trouble: Trouble::AddWhileWaiting, ..said("Otelleri karşılaştır") };
    let end = done_with(&World::new(), &request, &mut mind, &mut Passing::default(), Some(searching(None, Ok("found \"hotel\"")))).await;
    assert!(end.is("failed", "Durdum") && mind.asked[1].contains("vazgeçtim"), "{end:?}");
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[tokio::test(start_paused = true)]
async fn the_opening_of_what_is_looked_up_is_said_once_and_before_its_end() {
    let world = World::new();
    let ask = async |mut mind: Writing, trouble: Trouble, web: Web| {
        let start = Instant::now();
        let end = done_with(&world, &Request { trouble, ..said("Sonraki maçı araştır") }, &mut mind, &mut Passing::default(), Some(web)).await;
        (end, start.elapsed(), mind.voice.asked.len())
    };
    let first = "Maç cumartesi 20.00'de.";
    let alone: &[&str] = &["web \"=\""];
    let (end, took, _) = ask(Writing::new(Voice::new(alone)), Trouble::Nothing, searching(Some(first), Ok(FOUND))).await;
    assert!(end.kind == "answer" && end.text == FOUND && took >= Duration::from_secs(11), "{took:?}, {end:?}");
    assert_eq!(openings(&end), [first]);
    let written: Vec<_> = end.seen.lines.iter().filter(|line| line["type"] == "writing").map(|line| line["text"].as_str()).collect();
    assert_eq!(written, [Some(first), Some(FOUND)]);
    // a short one has none
    let (end, ..) = ask(Writing::new(Voice::new(alone)), Trouble::Nothing, searching(None, Ok(first))).await;
    assert!(end.is("answer", first) && openings(&end).is_empty(), "{end:?}");
    // it breaks off after it: he hears that, and nobody searches again
    let (end, _, thoughts) = ask(Writing::new(Voice::new(alone)), Trouble::Nothing, searching(Some(first), Err("Yanıt yarıda kaldı."))).await;
    assert!(end.is("failed", "yarıda kaldı") && openings(&end) == [first] && thoughts == 1, "{end:?}");
    // he says stop when he hears it
    let (end, took, _) = ask(Writing::new(Voice::new(alone)), Trouble::StopWhenTold, searching(Some(first), Ok(FOUND))).await;
    assert!(end.kind == "failed" && openings(&end) == [first] && took < Duration::from_secs(8), "{took:?}, {end:?}");
}

/// What is looked up on the way to something else, or together with it, is not what he hears.
#[tokio::test(start_paused = true)]
async fn nothing_is_said_early_of_what_is_only_looked_up_on_the_way() {
    let world = World::new();
    for (lines, end) in [(&["web \"=\"", "answer \"Cumartesi.\""] as &[&str], "Cumartesi."), (&["web \"maç\"", "web \"bilet\""], "Biletler satışta Maç")] {
        let web = Some(searching(Some("Maç cumartesi 20.00'de."), Ok(FOUND)));
        let end_of = done_with(&world, &said("Sonraki maçı araştır"), &mut Writing::new(Voice::new(lines)), &mut Passing::default(), web).await;
        assert!(end_of.is("answer", end) && openings(&end_of).is_empty() && end_of.seen.lines.iter().all(|line| line["type"] != "writing" || line["text"] != "Maç cumartesi 20.00'de."), "{end_of:?}");
    }
}

/// An answer written behind a page that nobody has seen yet is not taken, so nothing of it is said before.
#[tokio::test(start_paused = true)]
async fn nothing_is_said_of_an_answer_that_is_not_taken() {
    let world = World::new();
    let mut voice = Voice::new(&["page \"Pil\"", SUMMARY]);
    voice.then(&["answer \"Pilin yüzde 80.\\n\\n## Ayrıntı\\n- Sağlık: iyi\\n- Şarj: yüzde 80\\n- En çok harcayan: Ekran\""]);
    let end = done(&world, &said("Pilimin durumunu özetle"), &mut Writing::new(voice), &mut Passing::default()).await;
    assert!(end.is("answer", "Pilin yüzde 80."), "{end:?}");
    assert_eq!(openings(&end), ["Pilin yüzde 80."], "{end:?}");
}

#[tokio::test(start_paused = true)]
async fn a_message_goes_only_with_his_yes_and_only_in_time() {
    let late = TIME_TO_ANSWER + Duration::from_secs(3);
    for (owner, messages, expired) in [(Owner::Yes, 1, 0), (Owner::YesAfter(TIME_TO_ANSWER / 2), 1, 0), (Owner::No, 0, 0), (Owner::Nothing, 0, 1), (Owner::YesAfter(late), 0, 1), (Owner::YesAfterSleep(late), 0, 1)] {
        let world = World::new();
        let (mut mind, mut book) = (Slow(writer(&["fail \"Göndermedim.\""])), Passing::default());
        let request = Request { owner, ..said(WORDS) };
        let end = done(&world, &request, &mut mind, &mut book).await;
        assert_eq!((world.count(SENT), end.lines("expired"), end.seen.asked.len()), (messages, expired, 1), "{owner:?}: {end:?}");
        assert!(end.is(if messages == 1 { "done" } else { "failed" }, ""), "{owner:?}: {end:?}");
        assert_eq!((end.seen.asked[0].question.as_str(), end.seen.asked[0].content.as_str()), ("Göndereyim mi?", "Geliyorum"));
        if messages == 1 {
            // an app that has not heard the end asks again
            let again = done(&world, &request, &mut writer(&[]), &mut book).await;
            assert!(again.is("done", "Yazdım.") && world.count(SENT) == 1 && again.seen.lines.is_empty(), "{again:?}");
        }
    }
}

/// Whoever slept through the time for an answer, or has gone, is not waited for.
#[tokio::test(start_paused = true)]
async fn a_question_ends_by_the_clock_and_with_the_app() {
    for owner in [Owner::NothingAfterSleep(TIME_TO_ANSWER), Owner::HangUp] {
        let (world, start) = (World::new(), Instant::now());
        let end = done(&world, &Request { owner, ..said(WORDS) }, &mut writer(&["back", "fail \"Göndermedim.\""]), &mut Passing::default()).await;
        assert!(end.kind == "failed" && world.count(SENT) == 0 && start.elapsed() < SOON, "{owner:?}: {:?}, {end:?}", start.elapsed());
    }
}

/// iOS ends the app right after the press, and the book lasts.
#[tokio::test(start_paused = true)]
async fn what_may_have_been_sent_before_the_app_ended_is_not_sent_again() {
    let (world, mut book) = (World::new(), Passing::default());
    let request = Request { owner: Owner::Yes, ..said(WORDS) };
    let is_sent = async {
        while world.count(SENT) == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let mut mind = writer(&[]);
    tokio::select! {
        end = done(&world, &request, &mut mind, &mut book) => panic!("it was over already: {end:?}"),
        () = is_sent => {}
    }
    let end = done(&world, &request, &mut writer(&[]), &mut book).await;
    assert!(end.is("failed", "bir daha yapmadım: \"Geliyorum\" (Ali, ") && world.count(SENT) == 1, "{end:?}");
}

#[tokio::test(start_paused = true)]
async fn with_a_book_that_does_not_last_nothing_is_done_for_good_and_nobody_is_asked() {
    for mode in [Mode::Ask, Mode::Smart, Mode::Full] {
        // whoever thinks leaves it to him, or tries it once more
        for (then, last) in [(&["need hand \"Gönder'e bas\""][..], "Buradan sonrası sende: Gönder'e bas."), (&["tap \"Gönder\""], "o adım sende")] {
            let (world, mut book) = (World::new(), Passing::default());
            let mut mind = writer(then);
            let end = done(&world, &Request { mode, lasting: Lasting::Lost, owner: Owner::Yes, ..said(WORDS) }, &mut mind, &mut book).await;
            assert!(end.is("failed", last) && end.seen.asked.is_empty(), "{end:?}");
            assert!(mind.asked[1].contains("sending cannot be undone") && mind.asked[1].contains("The owner was not asked"), "{}", mind.asked[1]);
            assert_eq!((world.facts(), book.all().len()), (Vec::new(), 0));
        }
        for lines in [&["power restart"][..], &["uninstall \"WhatsApp\""]] {
            let world = World::new();
            let mut mind = Voice::new(lines);
            mind.then(&["fail \"Yapamadım.\""]);
            let end = done(&world, &Request { mode, lasting: Lasting::Lost, owner: Owner::Yes, ..said("Bunu yap") }, &mut mind, &mut Passing::default()).await;
            assert!(end.is("failed", "Yapamadım.") && end.seen.asked.is_empty() && world.facts().is_empty(), "{lines:?}: {end:?}");
        }
    }
    // what can be set back may be done twice, so he is asked and it is done
    let world = World::new();
    let mut mind = Voice::new(&["switch \"El Feneri\" on"]);
    let end = done(&world, &Request { mode: Mode::Ask, lasting: Lasting::Lost, owner: Owner::Yes, ..said("Feneri aç") }, &mut mind, &mut Passing::default()).await;
    assert!(end.kind == "done" && end.seen.asked.len() == 1 && world.is_on("El Feneri"), "{end:?}");
}

#[tokio::test(start_paused = true)]
async fn what_cannot_be_kept_ends_in_plain_words() {
    let cases: [(&'static [&'static str], &str); 8] = [
        (&["schedule \"daily 08:00\" \"Ali'ye günaydın yaz\"", "done \"Planladım.\""], "planlarına dokunmadım"),
        (&["unschedule 1", "done \"Sildim.\""], "planlarına dokunmadım"),
        (&["icons"], "düzenlemedim"),
        (&["icons \"Sosyal\" (\"WhatsApp\" \"Mesajlar\")", "done \"Ayırdım.\""], "düzenlemedim"),
        (&["icons back", "done \"Geri aldım.\""], "düzenlemedim"),
        (&["web \"=\""], "arama aracım"),
        (&["part 1 \"boş saati bul\" in \"Saat\" gives saat", "part 2 \"{saat} yaz\" in \"WhatsApp\" after 1 sends proof \"{saat}\""], "Adımları tek tek söyle"),
        (&["need login \"Örnek'e giriş yap\""], "Buradan sonrası sende: Örnek'e giriş yap."),
    ];
    for (lines, last) in cases {
        let world = World::new();
        let (home, mut mind) = (world.home(), Voice::new(lines));
        // parts and what waits for him become a job only when the book lasts; without it the sentence stays
        let lasting = if lines.iter().any(|line| line.starts_with("part ") || line.starts_with("need ")) { Lasting::Lost } else { Lasting::Kept };
        let end = done(&world, &Request { owner: Owner::Yes, lasting, ..said("Bunu hallet") }, &mut mind, &mut Passing::default()).await;
        assert!(end.is("failed", last) && end.seen.asked.is_empty() && end.lines("order") == 0, "{lines:?}: {end:?}");
        assert_eq!((world.facts(), world.presses(), mind.asked.len(), world.home() == home), (Vec::new(), 0, 1, true), "{lines:?}");
    }
}

/// An alarm or a timer goes to our own app, which has no need of the screen for it.
#[tokio::test(start_paused = true)]
async fn the_app_does_by_itself_what_needs_no_screen() {
    let end = done(&World::new(), &said("Çayı koydum, on dakika sonra çal"), &mut Voice::new(&["timer \"600\""]), &mut Passing::default()).await;
    assert!(end.is("done", "Kuruldu.") && end.lines("order") == 1, "{end:?}");
}

#[tokio::test(start_paused = true)]
async fn whoever_thinks_hears_how_it_was_called_for() {
    for (is_called, by_phrase, addition) in [(true, true, prompt::BY_PHRASE), (false, false, prompt::NOT_CALLED), (true, false, "Now: ")] {
        let world = World::new();
        let mut mind = Voice::new(&["fail \"\""]);
        let wish = Wish { id: "a1", words: "Oraya bir bak", is_called, by_phrase, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
        let end = done(&world, &Request { wish, ..said("") }, &mut mind, &mut Passing::default()).await;
        assert_eq!((end.kind.as_str(), end.text.as_str()), ("failed", ""));
        assert!(mind.asked[0].contains(addition));
        assert!(mind.asked[0].contains(prompt::NOT_KEPT), "a yes to \"bunu unutma\" would be a promise that nobody keeps");
        assert_eq!([prompt::BY_PHRASE, prompt::NOT_CALLED].iter().filter(|text| mind.asked[0].contains(**text)).count(), usize::from(by_phrase || !is_called));
    }
    // nobody called for it, so it is thought about, and he is asked for what would be free otherwise
    let world = World::new();
    let mut mind = Voice::new(&["switch \"El Feneri\" on"]);
    let wish = Wish { id: "a1", words: "Feneri aç", is_called: false, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let end = done(&world, &Request { wish, mode: Mode::Full, owner: Owner::Yes, ..said("") }, &mut mind, &mut Passing::default()).await;
    assert!(end.seen.asked.len() == 1 && mind.asked.len() == 1 && world.is_on("El Feneri"), "{end:?}");
}

// What goes wrong

/// How many operations the message takes if nothing goes wrong.
async fn operations() -> usize {
    done(&World::new(), &Request { owner: Owner::Yes, ..said(WORDS) }, &mut writer(&[]), &mut Passing::default()).await.seen.ops
}

#[tokio::test(start_paused = true)]
async fn after_his_stop_nothing_more_is_pressed() {
    let all = operations().await;
    assert!(all > 6, "{all}");
    for at in 0..all {
        let world = World::new();
        let end = done(&world, &Request { owner: Owner::Yes, trouble: Trouble::Stop(at), ..said(WORDS) }, &mut writer(&["tap \"Gönder\""]), &mut Passing::default()).await;
        assert!(end.is("failed", "Durdurdum."), "{at}: {end:?}");
        assert_eq!(Some(world.presses()), end.seen.presses, "{at}");
    }
}

/// Whenever the hands fail or the app goes, there is one honest end, soon, and never a second message, also if it is asked for again.
#[tokio::test(start_paused = true)]
async fn hands_that_fail_leave_one_honest_line_and_nothing_twice() {
    let all = operations().await;
    for trouble in (0..all).flat_map(|at| [Trouble::Closed(at), Trouble::Lost(at), Trouble::HangUp(at)]) {
        let (world, mut book, start) = (World::new(), Passing::default(), Instant::now());
        let end = done(&world, &Request { owner: Owner::Yes, trouble, ..said(WORDS) }, &mut writer(&["tap \"Gönder\"", "done \"Yazdım.\""]), &mut book).await;
        assert!(end.kind == "failed" && start.elapsed() < SOON, "{trouble:?}: {:?}, {end:?}", start.elapsed());
        assert!(world.count(SENT) <= 1, "{trouble:?}");
        // what may have happened is in the book, and then it is not begun again
        let (was_sent, is_known) = (world.count(SENT), !book.all().is_empty());
        assert!(is_known || was_sent == 0, "{trouble:?}");
        let again = done(&world, &Request { owner: Owner::Yes, ..said(WORDS) }, &mut writer(&[]), &mut book).await;
        assert_eq!((world.count(SENT), again.kind.as_str()), if is_known { (was_sent, "failed") } else { (1, "done") }, "{trouble:?}: {again:?}");
    }
}

// A model that is asked over HTTP

/// Answers one request after the other with these texts, streamed, and hands over what was asked.
async fn server(answers: Vec<Vec<&'static str>>) -> (String, tokio::task::JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
    let asked = tokio::spawn(async move {
        let mut asked = Vec::new();
        for answer in answers {
            let (mut stream, _) = listener.accept().await.expect("a caller");
            let (mut request, mut buffer) = (Vec::new(), [0; 4096]);
            let body = loop {
                let count = stream.read(&mut buffer).await.expect("a request");
                request.extend_from_slice(&buffer[..count]);
                let text = String::from_utf8_lossy(&request).into_owned();
                let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                let length = head.lines().find_map(|line| line.to_lowercase().strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0);
                if body.len() >= length {
                    break body.to_owned();
                }
            };
            asked.push(serde_json::from_str(&body).expect("a question"));
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").await.expect("a beginning");
            for part in answer {
                stream.write_all(format!("data: {}\n\n", json!({ "choices": [{ "delta": { "content": part } }] })).as_bytes()).await.expect("a part");
            }
            stream.write_all(b"data: [DONE]\n\n").await.expect("an end");
        }
        asked
    });
    (base, asked)
}

#[tokio::test]
async fn a_model_behind_http_does_a_whole_request() {
    let (base, asked) = server(vec![vec!["open \"Saat\"\ntap \"06", ":41\"\nlook\n"], vec!["done \"06:41 alarmın açık.\""]]).await;
    let mut mind = Brain::start(&Thinker::Other(Endpoint { base, key: None, model: "rehearsed".into(), effort: None }), &prompt::SYSTEM);
    let world = World::new();
    let end = done(&world, &said("Sabahki alarmımı göster"), &mut mind, &mut Passing::default()).await;
    assert!(end.is("done", "06:41 alarmın açık.") && world.page() == "alarm:06:41", "{end:?}");
    let asked = asked.await.expect("asked twice");
    assert!(asked[0]["messages"][1]["content"].as_str().is_some_and(|text| text.contains("Task: Sabahki alarmımı göster")), "{}", asked[0]);
    assert!(asked[1]["messages"][3]["content"].as_str().is_some_and(|text| text.contains("Alarmı Düzenle")), "{}", asked[1]);
}

#[tokio::test(start_paused = true)]
async fn what_he_has_just_heard_is_told_with_his_next_words() {
    let before = [("Annemin treni kaçta", "19:40'ta."), ("Trende rötar var mı", "19:52'de iniyorsun.")].map(|(words, answer)| (words.to_owned(), answer.to_owned())).to_vec();
    let mut mind = Voice::new(&["done \"Yazdım.\""]);
    done(&World::new(), &Request { wish: Wish { before, ..said("Anneme yaz o saatte gelsin").wish }, ..said("Anneme yaz o saatte gelsin") }, &mut mind, &mut Passing::default()).await;
    assert!(mind.asked[0].contains("<before>\nhe said: Annemin treni kaçta\nhe heard: 19:40'ta.\nhe said: Trende rötar var mı\nhe heard: 19:52'de iniyorsun.\n</before>"), "{}", mind.asked[0]);
}

/// "yarın" belongs to a question of a quarter of an hour ago, and the alarm of now is for today.
#[tokio::test(start_paused = true)]
async fn a_day_of_an_older_question_does_not_send_an_alarm_back() {
    let world = World::new();
    for (old, thoughts) in [([("Yarın hava nasıl", "Yağmurlu."), ("Pil kaç", "Yüzde kırk.")], 1), ([("Pil kaç", "Yüzde kırk."), ("Yarın ilk toplantım kaçta", "Üçte.")], 2)] {
        let before = old.map(|(words, answer)| (words.to_owned(), answer.to_owned())).to_vec();
        let mut mind = Voice::new(&["alarm \"14:00\"", "done \"Kurdum.\""]);
        mind.then(&["alarm \"2030-01-02 14:00\"", "done \"Kurdum.\""]);
        done(&world, &Request { wish: Wish { before, ..said("Buna bir saat kala alarm kur").wish }, ..said("Buna bir saat kala alarm kur") }, &mut mind, &mut Passing::default()).await;
        assert_eq!(mind.asked.len(), thoughts, "{:?}", mind.asked.last());
    }
}

#[tokio::test(start_paused = true)]
async fn chat_words_are_never_a_yes() {
    for owner in [Owner::Words(true), Owner::Words(false), Owner::Add] {
        let world = World::new();
        let mut mind = writer(&["answer \"Bekliyorum.\""]);
        let end = done(&world, &Request { owner, ..said(WORDS) }, &mut mind, &mut Passing::default()).await;
        assert_eq!(world.count(SENT), 0);
        assert!(end.is("answer", "Bekliyorum.") && end.lines("missed") == 1);
        assert!(mind.asked[1].contains(if owner == Owner::Add { "bekle" } else { "öde" }));
    }
}

#[tokio::test(start_paused = true)]
async fn chat_words_before_send_hold_it_even_in_full_trust() {
    let world = World::new();
    let mut mind = writer(&["answer \"Bekliyorum.\""]);
    let request = Request { mode: Mode::Full, trouble: Trouble::AddWhileTyping, ..said(WORDS) };
    let end = done(&world, &request, &mut mind, &mut Passing::default()).await;
    assert_eq!(world.count(SENT), 0);
    assert!(end.seen.asked.is_empty() && mind.asked[1].contains("gönderme"));
    assert!(end.is("answer", "Bekliyorum."));
}

#[tokio::test(start_paused = true)]
async fn chat_picture_is_the_one_the_agent_looked_at() {
    let world = World::new();
    world.open(&["com.apple.mobiletimer"]);
    let mut mind = Voice::new(&["picture"]);
    mind.then(&["answer \"Bir alarm.\""]);
    let end = done(&world, &said("Resimde ne var"), &mut mind, &mut Passing::default()).await;
    assert_eq!(mind.pictures, [false, true]);
    let picture = end.seen.lines.iter().find(|line| line["type"] == "picture").expect("the same picture");
    assert_eq!(picture["jpeg_b64"], "/9j/2Q==");
    assert!(picture["name"].as_str().is_some_and(|name| name.contains("Saat")), "{:?}", picture["name"]);
}

#[tokio::test(start_paused = true)]
async fn chat_words_go_with_a_request_that_becomes_a_job() {
    let mut mind = writer(&["need hand \"Kendin bak\""]);
    let mut book = Passing::default();
    let end = done(&World::new(), &Request { owner: Owner::Add, ..said(WORDS) }, &mut mind, &mut book).await;
    assert!(end.lines("job") > 0);
    assert!(freefall::jobs::find(&book, "a1").expect("the job").words.ends_with("bekle"));
}

#[tokio::test(start_paused = true)]
async fn chat_words_cannot_pay() {
    let world = World::new();
    world.sign_in();
    let mut mind = Voice::new(&["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "tap \"Siparişi Tamamla\""]);
    mind.then(&["tap \"Siparişi Tamamla\""]);
    mind.then(&["answer \"Bekliyorum.\""]);
    let end = done(&world, &Request { owner: Owner::Words(true), ..said("ornek.fi sepetindekini al") }, &mut mind, &mut Passing::default()).await;
    assert_eq!(world.count("sipariş"), 0);
    assert_eq!(end.seen.asked.len(), 2);
    assert!(end.is("answer", "Bekliyorum.") && mind.asked.iter().any(|ask| ask.contains("öde")));
}

#[tokio::test(start_paused = true)]
async fn chat_writing_takes_no_time() {
    let start = Instant::now();
    let mut mind = Writing::new(Voice::new(&[SUMMARY]));
    let end = done(&World::new(), &said("Faturamı özetle"), &mut mind, &mut Passing::default()).await;
    let lines: Vec<_> = end.seen.lines.iter().filter(|line| line["type"] == "writing").collect();
    eprintln!("elapsed {:?}, {} thoughts, {} operations, {} snapshots", start.elapsed(), mind.voice.asked.len(), end.seen.ops, lines.len());
    assert_eq!((mind.voice.asked.len(), end.seen.ops), (1, 2));
    assert_eq!(start.elapsed(), Duration::from_millis(3036));
    assert_eq!(lines.len(), 2);
    assert!(lines[0]["text"].as_str().is_some_and(|text| text.contains("\n\n") && end.text.starts_with(text)));
    assert_eq!(lines[1]["text"], end.text);
}

#[tokio::test(start_paused = true)]
async fn chat_words_before_the_last_line_are_heard_first() {
    let mut mind = Voice::new(&[SUMMARY]);
    mind.then(&["answer \"Kısa.\""]);
    let mut mind = Writing::new(mind);
    let request = Request { trouble: Trouble::AddWhenTold, ..said("Faturamı özetle") };
    let end = done(&World::new(), &request, &mut mind, &mut Passing::default()).await;
    assert!(end.is("answer", "Kısa.") && mind.voice.asked[1].contains("kısalt"));
    // whoever said it hears that it was not too late
    assert_eq!(end.lines("heard"), 1);
}
