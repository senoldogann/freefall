//! A job on the phone that waits for the owner rests in the book and ends its request; his answer begins the next one. Written after a sign-in at a
//! bank ended with "say the steps one by one", and after a review that found nine ways to do something twice, without his yes, or never.

#[allow(dead_code, reason = "phone.rs needs the rest of it")]
mod phone;

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use freefall::brain::BrainError;
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::companion::{FromApp, ToApp};
use freefall::consent::{Inquiry as Asked, Judge};
use freefall::core::atlas::Atlas;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::core::job::{self, Job};
use freefall::core::ledger::{self, Entry, State as LedgerState, Step};
use freefall::core::order::Order;
use freefall::core::provider::Trouble;
use freefall::here::{Line, Minds, Planning, Shelf, Wish, carry_out};
use freefall::jobs::{self, Lasting};
use freefall::ports::{Device, Mind};
use freefall::store::{Keep, Passing};
use phone::{Fate, World};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::Instant;

const NOTE: &str = "Notlar'a Zeynep için not yaz";
const ALARM: &str = "Saat'e 14:00 alarmı kur";
const MSG_ALI: &str = "Ali'ye toplantı iptal yaz";
const NOTE_LINES: &[&str] = &["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Metin\" \"Zeynep için not\"", "done \"Notu yazdım.\""];
const ALARM_LINES: &[&str] = &["alarm \"2099-12-26 14:00\"", "done \"Alarmı kurdum.\""];
const ALARM_REWORDED: &[&str] = &["alarm \"2099-12-26 14:00\" \"Toplantı\"", "done \"Alarmı kurdum.\""];
const WA_ALI_LINES: &[&str] = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Toplantı iptal\"", "tap \"Gönder\"", "done \"Ali'ye yazdım.\""];
const FORM: &str = "open \"Safari\" at \"https://www.ornek.fi/iletisim\"";

fn apps() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![
        app("com.apple.mobilenotes", "Notlar"),
        app("com.apple.mobiletimer", "Saat"),
        app("com.apple.mobilesafari", "Safari"),
        app("net.whatsapp.WhatsApp", "WhatsApp"),
    ])
}

fn wish<'a>(id: &'a str, words: &'a str) -> Wish<'a> {
    Wish { id, words, is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO }
}

enum Reply {
    Lines(&'static [&'static str]),
    Fail(u16),
}

struct Script {
    id: usize,
    plan: &'static [&'static str],
    parts: &'static [(&'static str, Reply)],
    proof: &'static [&'static str],
    lines: Vec<String>,
    at: usize,
    fail: Option<u16>,
    log: Arc<Mutex<Vec<(usize, String)>>>,
}

impl Mind for Script {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        if !message.starts_with("Task:") {
            let last = self.at.saturating_sub(1);
            if self.lines.get(last).is_some_and(|line| line.starts_with("done ") || line.starts_with("need ")) {
                self.at = last;
            }
            return Ok(());
        }
        self.fail = None;
        let (kind, lines): (String, Vec<String>) = if message.contains("one part of a longer job") {
            let mine = message.lines().find(|line| line.contains("YOUR PART")).unwrap_or_default();
            // after he did his own part of it, it goes another way
            let by_hand = message.contains("with his own hand");
            let is_mine = |goal: &str| goal.strip_prefix("devam: ").map_or(!by_hand && mine.contains(goal), |goal| by_hand && mine.contains(goal));
            match self.parts.iter().find(|(goal, _)| is_mine(goal)) {
                Some((goal, Reply::Lines(lines))) => (format!("part:{goal}"), lines.iter().map(|line| (*line).to_owned()).collect()),
                Some((goal, Reply::Fail(status))) => {
                    self.fail = Some(*status);
                    (format!("part_fail:{goal}"), Vec::new())
                }
                None => ("part:unknown".into(), vec!["done \"Yapamadım.\"".into()]),
            }
        } else if message.contains("only look and change nothing") {
            ("proof".into(), self.proof.iter().map(|line| (*line).to_owned()).collect())
        } else {
            ("plan".into(), self.plan.iter().map(|line| (*line).to_owned()).collect())
        };
        self.log.lock().expect("the log").push((self.id, kind));
        self.lines = lines;
        self.at = 0;
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        if let Some(status) = self.fail.take() {
            return Err(BrainError::Status { status, body: "unauthorized".into(), trouble: Trouble::Status(status) });
        }
        let line = self.lines.get(self.at).cloned();
        self.at += 1;
        Ok(line)
    }
}

/// Judge that answers `"asked"` (as Claude does when the owner's words match the step).
struct AskedJudge {
    asked: bool,
}

impl AskedJudge {
    fn judge() -> Judge<ScriptOrJudge> {
        Judge::new(ScriptOrJudge::Judge(Self { asked: false }))
    }
}

enum ScriptOrJudge {
    /// What he said last. It knows two sentences, and everything else is about something else.
    Listener(Option<&'static str>),
    Script(Script),
    Judge(AskedJudge),
}

impl Mind for ScriptOrJudge {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        match self {
            Self::Script(script) => script.ask(message, picture).await,
            Self::Listener(word) => {
                let means = |said: &str, word| message.contains(said).then_some(word);
                *word = means("onayladım, girdik", "done").or_else(|| means("bir dakika", "later")).or(Some("other"));
                Ok(())
            }
            Self::Judge(judge) => {
                judge.asked = true;
                Ok(())
            }
        }
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        match self {
            Self::Script(script) => script.next_line().await,
            Self::Listener(word) => Ok(word.take().map(str::to_owned)),
            Self::Judge(judge) => Ok(std::mem::take(&mut judge.asked).then(|| "asked".to_owned())),
        }
    }
}

struct Scripts {
    plan: &'static [&'static str],
    parts: &'static [(&'static str, Reply)],
    proof: &'static [&'static str],
    log: Arc<Mutex<Vec<(usize, String)>>>,
    made: Arc<AtomicUsize>,
}

impl Scripts {
    fn new(plan: &'static [&'static str], parts: &'static [(&'static str, Reply)], proof: &'static [&'static str]) -> Self {
        Self { plan, parts, proof, log: Arc::default(), made: Arc::default() }
    }

    fn make(&self) -> Script {
        let id = self.made.fetch_add(1, Ordering::SeqCst) + 1;
        Script { id, plan: self.plan, parts: self.parts, proof: self.proof, lines: Vec::new(), at: 0, fail: None, log: self.log.clone() }
    }

    fn made(&self) -> usize {
        self.made.load(Ordering::SeqCst)
    }

    fn asks(&self) -> Vec<(usize, String)> {
        self.log.lock().expect("the log").clone()
    }
}

#[derive(Debug, Clone, Default)]
struct PhoneApp {
    /// Answer on a `ToApp::Ask` card (`ASK_AGAIN` / plain consent). `None`: never answers.
    ask_owner: Option<bool>,
    /// Phone is locked starting at the Nth `IsLocked` call for `Duration`.
    lock_at: Option<(usize, Duration)>,
    /// Send `Stop` once step 1 is `done` and another step exists.
    stop_when_first_done: bool,
    /// Send `Stop` (with `wish_id`) on the first `BridgeOp::GoTo { bundle_id: "com.apple.springboard" }` (start of `check_proof`).
    stop_on_proof_home: Option<String>,
}

#[derive(Debug, Default)]
struct Seen {
    lines: Vec<Value>,
    job_cards: Vec<Asked>,
    ask_cards: Vec<Asked>,
    silenced: usize,
    lead_opens: Vec<String>,
}

fn sent(to: &mpsc::UnboundedSender<FromApp>, line: &Value) {
    let line = serde_json::from_str::<FromApp>(&line.to_string()).expect("a line of the app");
    let _ = to.send(line);
}

async fn attend(world: &World, mut from: mpsc::UnboundedReceiver<ToApp>, to: mpsc::UnboundedSender<FromApp>, app: PhoneApp, start: Instant) -> Seen {
    let (mut hands, mut seen) = (world.phone(&Fate::new(&[])), Seen::default());
    let mut answered = HashSet::new();
    let mut stopped = false;
    let mut locks = 0usize;
    let mut lock_until = None;
    while let Some(message) = from.recv().await {
        let line: Value = serde_json::from_str(&serde_json::to_string(&message).expect("written")).expect("read");
        seen.lines.push(line.clone());
        match line["type"].as_str() {
            Some("bridge") => {
                let op: BridgeOp = serde_json::from_value(line["op"].clone()).expect("an operation");
                if let BridgeOp::Open { bundle_id, link: None } = &op {
                    seen.lead_opens.push(bundle_id.clone());
                }
                if let (Some(stop_id), BridgeOp::GoTo { bundle_id, .. }) = (&app.stop_on_proof_home, &op)
                    && bundle_id == "com.apple.springboard"
                    && !stopped
                {
                    stopped = true;
                    sent(&to, &json!({ "type": "stop", "id": stop_id }));
                }
                let reply = match op {
                    BridgeOp::IsLocked => {
                        locks += 1;
                        if let Some((at, time)) = app.lock_at
                            && locks >= at
                            && lock_until.is_none()
                        {
                            lock_until = Some(start + time);
                        }
                        let is_locked = lock_until.is_some_and(|until| Instant::now() < until);
                        BridgeReply::Bool { value: is_locked }
                    }
                    BridgeOp::Apps => BridgeReply::Apps { apps: hands.apps().await.expect("apps") },
                    op => freefall::alone::perform(&mut hands, op, phone::HOME).await,
                };
                sent(&to, &json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
            }
            Some("order") => {
                let id = line["id"].as_str().unwrap_or_default().to_owned();
                let order: Order = serde_json::from_value(line["order"].clone()).expect("an order");
                if matches!(order, Order::Silence { .. }) {
                    seen.silenced += 1;
                    sent(&to, &json!({ "type": "did", "id": id, "is_done": true, "text": "Alarmları kapattım." }));
                } else if let Some(Ok(text)) = world.carry_out(&Fate::new(&[]), &id, &order).await {
                    sent(&to, &json!({ "type": "did", "id": id, "is_done": true, "text": text }));
                }
            }
            Some("ask") => {
                let inquiry: Asked = serde_json::from_value(line).expect("a question");
                seen.ask_cards.push(inquiry.clone());
                if let Some(answer) = app.ask_owner {
                    sent(&to, &json!({ "type": "consent", "about": inquiry.id(), "is_given": answer }));
                }
            }
            Some("job") => {
                let Some(job) = line["job"].as_object() else { continue };
                let steps = job["steps"].as_array().cloned().unwrap_or_default();
                let first_done = steps.first().is_some_and(|step| step["state"] == "done");
                let has_next = steps.len() > 1;
                if let Some(need) = job.get("need").filter(|need| !need.is_null()) {
                    let inquiry: Asked = serde_json::from_value(need.clone()).expect("a question");
                    if answered.insert(inquiry.id()) {
                        seen.job_cards.push(inquiry);
                    }
                }
                if first_done && has_next && app.stop_when_first_done && !stopped {
                    stopped = true;
                    sent(&to, &json!({ "type": "stop", "id": job["id"] }));
                }
            }
            _ => {}
        }
    }
    seen
}

#[expect(clippy::too_many_arguments, reason = "each of them is another circumstance of a test")]
async fn run_all(
    world: &World,
    wish: &Wish<'_>,
    task: Option<&str>,
    mode: Mode,
    scripts: &Scripts,
    with_judge: bool,
    book: &mut dyn Keep,
    app: PhoneApp,
    uptime: Duration,
) -> (Value, Seen) {
    let (tell, from) = mpsc::unbounded_channel();
    let (to, mut incoming) = mpsc::unbounded_channel();
    let start = Instant::now();
    let clock = || uptime + start.elapsed();
    let mut maker = || Some(ScriptOrJudge::Script(scripts.make()));
    let mut judge = with_judge.then(AskedJudge::judge);
    let mut listener = ScriptOrJudge::Listener(None);
    let minds = Minds { mind: &mut maker, judge: judge.as_mut(), listener: Some(&mut listener), web: None, vault: &[], heard: None };
    let app_future = attend(world, from, to, app, start);
    let work = async {
        let outgoing = tell;
        carry_out(wish, mode, &apps(), minds, Shelf { jobs: book, lasting: Lasting::Kept, planning: Planning { plans: None, task }, layouts: None, habits: &[], facts: &[], ways: &[], atlas: &Atlas::default(), memory: None }, Line { incoming: &mut incoming, outgoing: &outgoing, turns: &phone::alone() }, &clock).await.last
    };
    let (last, seen) = tokio::join!(work, app_future);
    let last = serde_json::from_str(&serde_json::to_string(&last).expect("written")).expect("read");
    (last, seen)
}

async fn run_with_clock(
    world: &World,
    wish: &Wish<'_>,
    mode: Mode,
    scripts: &Scripts,
    book: &mut dyn Keep,
    app: PhoneApp,
    uptime: Duration,
) -> (Value, Seen) {
    run_all(world, wish, None, mode, scripts, false, book, app, uptime).await
}

async fn run(world: &World, wish: &Wish<'_>, mode: Mode, scripts: &Scripts, book: &mut dyn Keep, app: PhoneApp) -> (Value, Seen) {
    run_all(world, wish, None, mode, scripts, false, book, app, Duration::ZERO).await
}

async fn run_judged(world: &World, wish: &Wish<'_>, mode: Mode, scripts: &Scripts, book: &mut dyn Keep, app: PhoneApp) -> (Value, Seen) {
    run_all(world, wish, None, mode, scripts, true, book, app, Duration::ZERO).await
}

/// He answers the card that the last request left there.
async fn answered(world: &World, id: &str, words: &str, seen: &Seen, is_yes: bool, scripts: &Scripts, book: &mut dyn Keep) -> (Value, Seen) {
    let card = seen.job_cards.last().expect("a card to answer").id();
    let wish = Wish { answer: Some((card, is_yes, None)), ..wish(id, words) };
    run_judged(world, &wish, Mode::Smart, scripts, book, PhoneApp::default()).await
}

fn last_line(last: &Value) -> (&str, &str) {
    (last["type"].as_str().unwrap_or_default(), last["text"].as_str().unwrap_or_default())
}


const TAX: &str = "Vergi dairesinin sitesine gir, girişte Örnek Banka'yı seç, kullanıcı numaram 40302010, ben onaylayınca vergi oranımı söyle";
const BANK: &str = "== com.apple.mobilesafari Safari
# giris at vergi.ornek.fi
title Vergi Dairesi
button Giriş yap -> banka
# banka
title Kimlik doğrulama
button Örnek Banka -> numara
button Uzak Banka -> uzak
# uzak
title Uzak Banka
# numara
title Örnek Banka
field Kullanıcı numarası
button Devam -> !numara: {Kullanıcı numarası}; =onay
# onay
[!onaylandi] title Onay bekleniyor
[!onaylandi] text İsteği bankanın uygulamasında onayla
[onaylandi] title Hoş geldin
[onaylandi] text Vergi oranın %18,5
== com.apple.mobilenotes Notlar
# notlar
title Notlar
";
const TO_THE_BANK: &[&str] = &[
    "open \"Safari\" at \"https://vergi.ornek.fi\"", "tap \"Giriş yap\"", "tap \"Örnek Banka\"", "type \"Kullanıcı numarası\" \"40302010\"", "tap \"Devam\"",
    "need login \"İsteği bankanın uygulamasında onayla\"",
];
const RATE: &[&str] = &["expect \"%18,5\"", "done \"Vergi oranın %18,5.\""];

/// He asks for it, looks after the bank for some minutes, wants something else meanwhile, and comes back.
async fn at_the_bank(plan: &'static [&'static str], parts: &'static [(&'static str, Reply)], begin: impl AsyncFn(&World, &Seen, &Scripts, &mut Passing) -> (Value, Seen)) {
    let world = World::staged(phone::scene::Scene::read(BANK), &[], &[], phone::Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    let scripts = Scripts::new(plan, parts, &[]);
    let mut book = Passing::default();
    let (last, seen) = run_judged(&world, &wish("v1", TAX), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last).0, "rests", "{last}, {:?}", scripts.asks());
    let card = seen.job_cards.last().expect("he is told that it is his turn");
    assert!(card.content.contains("bankanın uygulamasında onayla"), "{card:?}");

    // while it waits, everything else is done as always, and nothing of the job is touched
    let other = Scripts::new(&["done \"Saat on.\""], &[], &[]);
    let (between, _) = run_judged(&world, &wish("s1", "Saat kaç, bir de günlerden ne"), Mode::Smart, &other, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&between), ("done", "Saat on."));
    tokio::time::sleep(Duration::from_secs(600)).await;

    world.raise("onaylandi");
    let (last, _) = begin(&world, &seen, &scripts, &mut book).await;
    assert_eq!(last_line(&last).0, "done", "{last}, {:?}", scripts.asks());
    assert!(last_line(&last).1.contains("%18,5"), "{last}");
    assert_eq!(world.count("numara: 40302010"), 1, "sent once, and as he said it: {:?}", world.facts());
    assert!(book.all().iter().all(|job| job.end.is_some()), "nothing stays open");
}

const IN_PARTS: &[&str] = &[
    "part 1 \"Örnek Banka ile girişi 40302010 numarasıyla başlat\" in \"Safari\"",
    "part 2 \"Vergi oranını bul\" in \"Safari\" after 1",
];
const EACH: &[(&str, Reply)] = &[
    ("Örnek Banka ile girişi", Reply::Lines(TO_THE_BANK)),
    ("devam: Örnek Banka ile girişi", Reply::Lines(&["expect \"Hoş geldin\"", "done \"Giriş yapıldı.\""])),
    ("Vergi oranını bul", Reply::Lines(RATE)),
];

#[tokio::test(start_paused = true)]
async fn a_sign_in_at_his_bank_goes_on_with_a_button() {
    at_the_bank(IN_PARTS, EACH, async |world, seen, scripts, book| answered(world, "v1", TAX, seen, true, scripts, book).await).await;
}

#[tokio::test(start_paused = true)]
async fn a_sign_in_at_his_bank_goes_on_with_a_word() {
    for said in ["Bitti", "Devam et", "Tamam onayladım, girdik"] {
        at_the_bank(IN_PARTS, EACH, async |world, _, scripts, book| run_judged(world, &wish("v2", said), Mode::Smart, scripts, book, PhoneApp::default()).await).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_sign_in_that_was_no_job_before_goes_on_too() {
    const ONE: &[(&str, Reply)] = &[("devam: Vergi dairesinin sitesine", Reply::Lines(RATE))];
    at_the_bank(TO_THE_BANK, ONE, async |world, seen, scripts, book| answered(world, "v1", TAX, seen, true, scripts, book).await).await;
}

/// Told that he is done though he is not, it calls him once more, and his no ends it.
#[tokio::test(start_paused = true)]
async fn too_early_is_asked_again_and_a_no_ends_it() {
    const NOT_YET: &[(&str, Reply)] = &[("Vergi dairesinin sitesine", Reply::Lines(TO_THE_BANK)), ("devam: Vergi dairesinin sitesine", Reply::Lines(&["need login \"İsteği bankanın uygulamasında onayla\""]))];
    let world = World::staged(phone::scene::Scene::read(BANK), &[], &[], phone::Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    let scripts = Scripts::new(TO_THE_BANK, NOT_YET, &[]);
    let mut book = Passing::default();
    let (_, seen) = run_judged(&world, &wish("v1", TAX), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    let (last, seen) = answered(&world, "v1", TAX, &seen, true, &scripts, &mut book).await;
    assert_eq!((last_line(&last).0, seen.job_cards.len()), ("rests", 1), "{last}");
    let (last, _) = answered(&world, "v1", TAX, &seen, false, &scripts, &mut book).await;
    assert_eq!(last_line(&last).0, "failed", "{last}");
    assert_eq!(world.count("numara: 40302010"), 1);
    assert!(book.all().iter().all(|job| job.end.is_some()), "nothing stays open");
}

/// The first hour was given to somebody else, and he was asked about the next one. His yes began the part anew, the page still had the hour on it that was only
/// chosen, and that passed for done: he heard that his appointment was moved, and it was not (2026-12-30).
#[tokio::test(start_paused = true)]
async fn what_the_app_took_back_was_not_done() {
    const CLINIC: &str = "== com.apple.mobilesafari Safari
# saat at klinik.ornek.fi
field Adres = klinik.ornek.fi
title Yeni saat seç
text Muayene ücreti 500 TL
[dolu] text 13:30 az önce başkasına verildi. Lütfen başka bir saat seç.
[!dolu] button 13:30 -> +ilk
button 14:15 -> -ilk; +ikinci
[ilk] button Değişikliği onayla, 13:30 -> -ilk; +dolu
[ikinci] button Değişikliği onayla, 14:15 -> !randevu 14:15; =tamam
# tamam
title Randevun güncellendi
text 14:15
== com.apple.mobilenotes Notlar
# notlar
title Notlar
button Yeni Not -> yeni
# yeni
title Yeni
field Metin
[Metin] button Bitti -> !not {Metin}; =notlar
";
    const PLAN: &[&str] = &[
        "part 1 \"Randevumu öğleden sonraki ilk saate al\" in \"Safari\" gives saat sends proof \"{saat}\"",
        "part 2 \"Randevu saatini not al: {saat}\" in \"Notlar\"",
    ];
    const PARTS: &[(&str, Reply)] = &[
        ("Randevumu öğleden sonraki", Reply::Lines(&[
            "open \"Safari\" at \"https://klinik.ornek.fi\"", "tap \"13:30\"", "tap \"Değişikliği onayla, 13:30\"", "tap \"14:15\"", "keep saat \"14:15\"",
            "tap \"Değişikliği onayla, 14:15\"", "done \"Randevun 14:15'te.\"",
        ])),
        ("Randevu saatini not al", Reply::Lines(&["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Metin\" \"Randevu 14:15\"", "tap \"Bitti\"", "done \"Not aldım.\""])),
    ];
    const WORDS: &str = "Randevumu öğleden sonraki ilk saate al ve saati not al";
    let world = World::staged(phone::scene::Scene::read(CLINIC), &[], &[], phone::Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    // whoever looks for the proof says that all is well, whatever is there
    let scripts = Scripts::new(PLAN, PARTS, &["done \"Orada.\""]);
    let mut book = Passing::default();
    let (first, seen) = run_judged(&world, &wish("v1", WORDS), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&first).0, "rests", "{first}, {:?}", scripts.asks());
    let (second, seen) = answered(&world, "v1", WORDS, &seen, true, &scripts, &mut book).await;
    assert_eq!((last_line(&second).0, world.count("randevu 14:15")), ("rests", 0), "{second}, {:?}", scripts.asks());
    assert!(seen.job_cards.last().is_some_and(|card| card.content.contains("14:15")), "{:?}", seen.job_cards);
    let (last, _) = answered(&world, "v1", WORDS, &seen, true, &scripts, &mut book).await;
    assert_eq!((last_line(&last).0, world.count("randevu 14:15"), world.count("not Randevu 14:15")), ("done", 1, 1), "{last}, {:?}, {:?}", world.facts(), scripts.asks());
}

#[tokio::test(start_paused = true)]
async fn what_nobody_called_for_is_asked_about_in_every_part() {
    let world = World::new();
    const PLAN: &[&str] = &[
        "part 1 \"Tüm alarmları kapat\" in \"Saat\"",
        "part 2 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\"",
    ];
    const PARTS: &[(&str, Reply)] = &[
        ("Tüm alarmları kapat", Reply::Lines(&["silence \"alarms\"", "done \"Alarmları kapattım.\""])),
        (MSG_ALI, Reply::Lines(WA_ALI_LINES)),
    ];
    let scripts = Scripts::new(PLAN, PARTS, &[]);
    let mut book = Passing::default();
    let uncalled = Wish { id: "u1", words: "Tüm alarmları kapat ve Ali'ye toplantı iptal yaz", is_called: false, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };

    // Default Mode::Smart with Claude judge: uncalled speech MUST force Mode::Ask and judge=None,
    // and Order::Silence MUST require owner confirmation (`is_overheard`). Owner never approves (None).
    let (last, seen) = run_judged(&world, &uncalled, Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;

    assert!(
        seen.silenced == 0 && world.count("mesaj: Ali: Toplantı iptal") == 0,
        "uncalled speech acted with 0 owner cards! silenced={}, whatsapp_sent={}, job_cards={:?}, ask_cards={:?}, last={last}",
        seen.silenced,
        world.count("mesaj: Ali: Toplantı iptal"),
        seen.job_cards,
        seen.ask_cards,
    );
}

#[tokio::test(start_paused = true)]
async fn going_on_looks_first_whether_it_was_done() {
    let catalog = apps();
    let now = freefall::clock::now();

    // Subcase A: WhatsApp message is ALREADY in Ali's chat when the app died after pressing "Gönder".
    let (wa_extra_sends, wa_last) = {
        let world = World::new();
        world.write_to_each_other("Ali", vec!["Toplantı iptal".into()]);
        let words = "Notlar'a Zeynep için not yaz ve Ali'ye toplantı iptal yaz";
        let plan_lines = vec![
            "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"".to_owned(),
            "part 2 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\"".to_owned(),
        ];
        let parts = job::read(&plan_lines, &|name| catalog.find(name).is_some()).expect("two parts");
        let mut standing = Job::new("old-wa", words, false, parts, now).told(1, "Notu yazdım.").proven(1).begun(2);
        let step = Step { part: Some(2), kind: "sending".into(), app: "WhatsApp".into(), about: "Ali".into(), content: "Toplantı iptal".into(), is_final: true, order: None };
        standing.ledger.push(Entry { key: ledger::key("old-wa", &step, 0), step, state: LedgerState::Pressed, at: now, was_there: false, listed_on: String::new(), after: Vec::new() });
        let mut book = Passing::default();
        jobs::save(&mut book, standing).expect("saved");

        const PARTS: &[(&str, Reply)] = &[(MSG_ALI, Reply::Lines(WA_ALI_LINES))];
        let scripts = Scripts::new(&[], PARTS, &[]);
        let (last, _seen) = run_judged(&world, &wish("new-wa", words), Mode::Smart, &scripts, &mut book, PhoneApp { ask_owner: Some(true), ..PhoneApp::default() }).await;
        (world.count("mesaj: Ali: Toplantı iptal"), last)
    };

    // Subcase B: Alarm order was ALREADY created by our app under key K before the app died.
    let (alarm_count, alarm_last) = {
        let world = World::new();
        let words = "Notlar'a Zeynep için not yaz ve Saat'e 14:00 alarm kur";
        let plan_lines = vec![
            "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"".to_owned(),
            "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\"".to_owned(),
        ];
        let parts = job::read(&plan_lines, &|name| catalog.find(name).is_some()).expect("two parts");
        let at: jiff::civil::DateTime = "2099-12-26T14:00:00".parse().expect("time");
        let order = Order::Alarm { at, text: String::new(), days: Vec::new() };
        let step = Step { part: Some(2), kind: "order".into(), app: "Freefall".into(), about: String::new(), content: order.title(), is_final: true, order: Some(order.clone()) };
        let key = ledger::key("old-ord", &step, 0);
        // Simulate our app having executed the order under `key` before dying before sending `Did`.
        let receipt = world.carry_out(&Fate::new(&[]), &key, &order).await;
        assert!(matches!(receipt, Some(Ok(_))));
        assert_eq!(world.count("alarm: 14:00"), 1);

        let mut standing = Job::new("old-ord", words, false, parts, now).told(1, "Notu yazdım.").proven(1).begun(2);
        standing.ledger.push(Entry { key, step, state: LedgerState::Intended, at: now, was_there: false, listed_on: String::new(), after: Vec::new() });
        let mut book = Passing::default();
        jobs::save(&mut book, standing).expect("saved");

        // Fresh model adds a label ("Toplantı") to the same 14:00 alarm (`is_like == true`).
        const PARTS: &[(&str, Reply)] = &[(ALARM, Reply::Lines(ALARM_REWORDED))];
        let scripts = Scripts::new(&[], PARTS, &[]);
        let (last, _seen) = run(&world, &wish("new-ord", words), Mode::Smart, &scripts, &mut book, PhoneApp { ask_owner: Some(true), ..PhoneApp::default() }).await;
        (world.count("alarm: 14:00"), last)
    };

    assert!(
        wa_extra_sends == 0 && alarm_count == 1,
        "resume skipped proof and repeat! wa_extra_sends={wa_extra_sends} (wa_last={wa_last}), alarm_count={alarm_count} (alarm_last={alarm_last})"
    );
}

#[tokio::test(start_paused = true)]
async fn a_job_he_stopped_is_not_forgotten() {
    // Subcase A: Stop in Part 2 after Part 1 sent WhatsApp message to Ali -> retry sends TWICE.
    let (retry_cards, retry_sends, last2) = {
        let world = World::new();
        const WORDS: &str = "Ali'ye toplantı iptal yaz ve Saat'e 14:00 alarm kur";
        const PLAN: &[&str] = &[
            "part 1 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\"",
            "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\" after 1",
        ];
        const PARTS: &[(&str, Reply)] = &[(MSG_ALI, Reply::Lines(WA_ALI_LINES)), (ALARM, Reply::Lines(ALARM_LINES))];
        let scripts = Scripts::new(PLAN, PARTS, &[]);
        let mut book = Passing::default();

        let (last1, _seen1) = run_judged(&world, &wish("s1", WORDS), Mode::Smart, &scripts, &mut book, PhoneApp { stop_when_first_done: true, ..PhoneApp::default() }).await;
        assert_eq!(last_line(&last1).0, "failed", "{last1}");
        assert_eq!(world.count("mesaj: Ali: Toplantı iptal"), 1);

        // Owner repeats the same request with a new id; if asked ASK_AGAIN, owner refuses (false).
        let (last2, seen2) = run_judged(&world, &wish("s2", WORDS), Mode::Smart, &scripts, &mut book, PhoneApp { ask_owner: Some(false), ..PhoneApp::default() }).await;
        (seen2.ask_cards.len(), world.count("mesaj: Ali: Toplantı iptal"), last2)
    };

    // Subcase B: Stop arrives during `check_proof` RIGHT AFTER "Gönder" was pressed.
    let (stop_proof_last, stop_proof_book_len) = {
        let world = World::new();
        const PLAN: &[&str] = &["part 1 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\""];
        const PARTS: &[(&str, Reply)] = &[(MSG_ALI, Reply::Lines(WA_ALI_LINES))];
        let scripts = Scripts::new(PLAN, PARTS, &[]);
        let mut book = Passing::default();

        let (last, _seen) = run_judged(
            &world,
            &wish("sp1", MSG_ALI),
            Mode::Smart,
            &scripts,
            &mut book,
            PhoneApp { stop_on_proof_home: Some("sp1".into()), ..PhoneApp::default() },
        )
        .await;
        assert_eq!(world.count("mesaj: Ali: Toplantı iptal"), 1, "message really was sent before stop");
        (last, book.all().len())
    };

    let stop_text = last_line(&stop_proof_last).1;
    assert!(
        retry_cards > 0 && retry_sends == 1 && (stop_text.contains("Toplantı iptal") || stop_text.contains("bastım")),
        "stop deleted job ledger AND concealed unproven press! retry_cards={retry_cards}, retry_sends={retry_sends} (last2={last2}); stop_during_proof={stop_proof_last}, book_len={stop_proof_book_len}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_job_that_stands_still_stops_nothing_else() {
    let world = World::new();
    const WORDS: &str = "Notlar'a Zeynep için not yaz ve Saat'e 14:00 alarm kur";
    const PLAN: &[&str] = &[
        "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"",
        "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\"",
    ];
    const FAIL_PARTS: &[(&str, Reply)] = &[
        (NOTE, Reply::Lines(NOTE_LINES)),
        (ALARM, Reply::Fail(401)),
    ];
    let failing = Scripts::new(PLAN, FAIL_PARTS, &[]);
    let mut book = Passing::default();

    // Request 1: Part 1 succeeds, Part 2 gets 401 BrainError -> returns Failed without ending job.
    let (last1, _seen1) = run(&world, &wish("b1", WORDS), Mode::Smart, &failing, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last1).0, "failed", "{last1}");
    assert!(last_line(&last1).1.contains("Notu yazdım."), "{last1}");

    // Request 2: Owner asks a completely unrelated plain question ("Saat'e 14:00 alarm kur" / simple answer).
    let healthy = Scripts::new(&["done \"Saat 12:00.\""], &[], &[]);
    let (last2, _seen2) = run(&world, &wish("b2", "Saat kaç?"), Mode::Smart, &healthy, &mut book, PhoneApp::default()).await;
    assert_eq!(
        last_line(&last2).0,
        "done",
        "phone is permanently bricked after Part 2 BrainError! Unrelated request got: {last2}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_job_that_waits_for_him_ends_its_request() {
    let world = World::new();
    const PLAN: &[&str] = &[
        "part 1 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\"",
        "part 2 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" after 1 proof \"Zeynep\"",
    ];
    const PARTS: &[(&str, Reply)] = &[(MSG_ALI, Reply::Lines(WA_ALI_LINES)), (NOTE, Reply::Lines(NOTE_LINES))];
    let scripts = Scripts::new(PLAN, PARTS, &[]);
    let mut book = Passing::default();

    // Mode::Ask triggers Need::Answer on WhatsApp "Gönder". Owner walks away (job_owner: None).
    // Even after 13 simulated hours (far past TIME_TO_ANSWER = 45s and OLD = 12h), carry_out never ends!
    let outcome = tokio::time::timeout(
        Duration::from_secs(13 * 3600),
        run(&world, &wish("h1", "Ali'ye toplantı iptal yaz ve Zeynep notu yaz"), Mode::Ask, &scripts, &mut book, PhoneApp::default()),
    )
    .await;

    assert!(outcome.is_ok(), "carry_out hung for 13+ hours on an unanswered Need::Answer job card without expiring!");
}

#[tokio::test(start_paused = true)]
async fn a_phone_that_ran_for_days_does_not_make_a_job_old() {
    let catalog = apps();
    let world = World::new();
    let uptime = Duration::from_secs(13 * 3600); // realistic phone uptime: 13 hours
    let now = freefall::clock::now();

    // Seed a 1-second-old standing job (same as `engine/tests/calls.rs:230`).
    let words = "Notlar'a Zeynep için not yaz ve Saat'e 14:00 alarm kur";
    let plan_lines = vec![
        "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"".to_owned(),
        "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\"".to_owned(),
    ];
    let parts = job::read(&plan_lines, &|name| catalog.find(name).is_some()).expect("two parts");
    let mut standing = Job::new("old-up", words, false, parts, now).told(1, "Notu yazdım.").proven(1).begun(2);
    let step = Step { part: Some(2), kind: "sending".into(), app: "Saat".into(), about: String::new(), content: "14:00".into(), is_final: true, order: None };
    standing.ledger.push(Entry { key: ledger::key("old-up", &step, 0), step, state: LedgerState::Unknown, at: now, was_there: false, listed_on: String::new(), after: Vec::new() });
    let mut book = Passing::default();
    jobs::save(&mut book, standing).expect("saved");

    const PARTS: &[(&str, Reply)] = &[(ALARM, Reply::Lines(ALARM_LINES))];
    let scripts = Scripts::new(&[], PARTS, &[]);
    let (last, seen) = run_with_clock(&world, &wish("res-up", words), Mode::Smart, &scripts, &mut book, PhoneApp::default(), uptime).await;
    assert_eq!(last_line(&last).0, "rests", "{last}");
    let card = seen.job_cards.last().expect("a card");
    assert!(card.question.contains("Bir daha yapayım mı"), "he is asked about the alarm that may be there, not whether he still wants it: {card:?}");
    let yes = Wish { answer: Some((card.id(), true, None)), ..wish("old-up", words) };
    let (last, _) = run_with_clock(&world, &yes, Mode::Smart, &scripts, &mut book, PhoneApp::default(), uptime).await;
    assert_eq!((last_line(&last).0, world.count("alarm: 14:00")), ("done", 1), "{last}");
}

#[tokio::test(start_paused = true)]
async fn a_plain_request_waits_for_a_sign_in_too() {
    let world = World::new();
    const WORDS: &str = "ornek.fi formundan Ali'ye geliyorum yaz, sonra sepetimi aç";
    const SCRIPT: &[&str] = &[
        FORM,
        "type \"Kime\" \"Ali\"",
        "type \"Mesaj\" \"Geliyorum\"",
        "tap \"Gönder\"",
        "expect \"Ali: Geliyorum\"",
        "open \"Safari\" at \"https://www.ornek.fi/sepet\"",
        "tap \"Giriş Yap\"",
        "need login \"ornek.fi'ye giriş yap\"",
    ];
    const AFTER_LOGIN: &[&str] = &[
        "open \"Safari\" at \"https://www.ornek.fi/sepet\"",
        "done \"Yazdım, sepetin açık.\"",
    ];
    const PARTS: &[(&str, Reply)] = &[("ornek.fi formundan Ali'ye", Reply::Lines(AFTER_LOGIN))];
    let scripts = Scripts::new(SCRIPT, PARTS, &[]);
    let mut book = Passing::default();

    let (last, seen) = run_judged(&world, &wish("s13", WORDS), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last).0, "rests", "{last}");
    world.sign_in();
    let (last, seen) = answered(&world, "s13", WORDS, &seen, true, &scripts, &mut book).await;

    assert_eq!(
        last_line(&last).0,
        "done",
        "plain request hitting login gate did NOT become a 1-part job like on the Mac! job_cards={:?}, last={last}, sent={}",
        seen.job_cards,
        world.count("gönderildi: Ali: Geliyorum")
    );
    assert_eq!(world.count("gönderildi: Ali: Geliyorum"), 1);
}

/// His answer to its card comes with no word of that talk. What another request of the same words does then is about something else all the same.
#[tokio::test(start_paused = true)]
async fn a_job_that_waits_knows_that_it_was_said_in_a_talk() {
    const CART: &[&str] = &["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "tap \"Giriş Yap\"", "need login \"ornek.fi'ye giriş yap\""];
    for before in [Vec::new(), vec![("Sepetimde ne var".into(), "Giriş yapman gerekiyor. Açayım mı?".into())]] {
        let (world, scripts, mut book) = (World::new(), Scripts::new(CART, &[], &[]), Passing::default());
        let (last, _) = run_judged(&world, &Wish { before: before.clone(), ..wish("a1", "Evet, aç") }, Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
        assert_eq!(last_line(&last).0, "rests", "{last}");
        assert_eq!(jobs::find(&book, "a1").map(|job| job.is_in_talk), Some(!before.is_empty()));
    }
}

/// What he said when he planned it would plan it once more, and what is left of the last time is out of date.
#[tokio::test(start_paused = true)]
async fn a_plan_that_waits_for_a_sign_in_goes_on_with_what_it_asks_for() {
    const SAID: &str = "Her sabah sekizde sepetimi aç";
    const SCRIPT: &[&str] = &["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "tap \"Giriş Yap\"", "need login \"ornek.fi'ye giriş yap\""];
    // only the task is known to whoever goes on: with the words of the planning alone the part would be unknown
    const PARTS: &[(&str, Reply)] = &[("devam: YOUR PART: Sepetimi aç", Reply::Lines(&["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "done \"Sepetin açık.\""]))];
    let (world, scripts, mut book) = (World::new(), Scripts::new(SCRIPT, PARTS, &[]), Passing::default());
    for id in ["monday", "tuesday"] {
        let (last, seen) = run_all(&world, &wish(id, SAID), Some("Sepetimi aç"), Mode::Smart, &scripts, true, &mut book, PhoneApp::default(), Duration::ZERO).await;
        assert_eq!((last_line(&last).0, seen.job_cards.len()), ("rests", 1), "{last}");
        let open: Vec<&str> = book.all().iter().filter(|job| !job.parts.is_empty() && job.end.is_none()).map(|job| job.id.as_str()).collect();
        assert_eq!(open, [id]);
        if id == "tuesday" {
            world.sign_in();
            let (last, _) = answered(&world, id, SAID, &seen, true, &scripts, &mut book).await;
            assert_eq!(last_line(&last), ("done", "Sepetin açık."), "{:?}", scripts.asks());
        }
    }
}

#[tokio::test(start_paused = true)]
async fn who_looks_at_the_proof_did_not_do_the_part() {
    let world = World::new();
    const PLAN: &[&str] = &["part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\""];
    const PARTS: &[(&str, Reply)] = &[(NOTE, Reply::Lines(&["open \"Notlar\"", "done \"Yazdım.\""]))];
    const PROOF: &[&str] = &["done \"Göremedim.\""];
    let scripts = Scripts::new(PLAN, PARTS, PROOF);
    let mut book = Passing::default();

    let (last, _seen) = run(&world, &wish("p1", NOTE), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last).0, "failed", "{last}");

    let asks = scripts.asks();
    let part_mind = asks.iter().find(|(_, kind)| kind.starts_with("part:")).map(|(id, _)| *id).expect("part mind");
    let proof_mind = asks.iter().find(|(_, kind)| kind == "proof").map(|(id, _)| *id).expect("proof mind");
    assert_ne!(
        part_mind, proof_mind,
        "check_proof reused the part's own mind (id={part_mind}) instead of a fresh mind! made={}, asks={asks:?}",
        scripts.made()
    );
}


/// Whatever he says meanwhile that only means "not yet" leaves the page to him.
#[tokio::test(start_paused = true)]
async fn not_yet_leaves_it_to_him() {
    let world = World::staged(phone::scene::Scene::read(BANK), &[], &[], phone::Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    let scripts = Scripts::new(TO_THE_BANK, &[], &[]);
    let mut book = Passing::default();
    let _ = run_judged(&world, &wish("v1", TAX), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    let (last, seen) = run_judged(&world, &wish("v2", "Dur bir dakika telefonu arıyorum"), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!((last_line(&last).0, seen.job_cards.len(), scripts.made()), ("rests", 1, 1), "{last}");
}

/// Another job is done to its end while the first one waits, and each answer is for its own.
#[tokio::test(start_paused = true)]
async fn a_second_job_does_not_touch_the_one_that_waits() {
    const TWO: &[&str] = &["part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"", "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\" after 1"];
    const DONE: &[(&str, Reply)] = &[(NOTE, Reply::Lines(NOTE_LINES)), (ALARM, Reply::Lines(ALARM_LINES))];
    const FIRST: &[&str] = &["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "tap \"Giriş Yap\"", "need login \"ornek.fi'ye giriş yap\""];
    const LATER: &[(&str, Reply)] = &[("devam: Sepetimi aç", Reply::Lines(&["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "done \"Sepetin açık.\""]))];
    let world = World::new();
    let mut book = Passing::default();
    let (cart, other) = (Scripts::new(FIRST, LATER, &[]), Scripts::new(TWO, DONE, &[]));
    let (last, seen) = run_judged(&world, &wish("a1", "Sepetimi aç"), Mode::Smart, &cart, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last).0, "rests", "{last}");
    let (last, _) = run_judged(&world, &wish("b2", "Zeynep notunu yaz, 14:00 alarmını kur"), Mode::Smart, &other, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last), ("done", "Alarmı kurdum."));
    assert!(jobs::find(&book, "a1").is_some_and(|job| job.end.is_none()), "it still waits");
    world.sign_in();
    let (last, _) = answered(&world, "a1", "Sepetimi aç", &seen, true, &cart, &mut book).await;
    assert_eq!(last_line(&last), ("done", "Sepetin açık."));
    assert_eq!((world.count("not: Zeynep"), world.count("alarm: 14:00")), (1, 1));
}

/// A card of the job stays on the screen until the app hears of its end under this very request.
#[tokio::test(start_paused = true)]
async fn a_word_that_ends_it_takes_its_card_away() {
    for said in ["Vazgeç", "Durdur"] {
        let world = World::staged(phone::scene::Scene::read(BANK), &[], &[], phone::Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
        let scripts = Scripts::new(TO_THE_BANK, &[], &[]);
        let mut book = Passing::default();
        let _ = run_judged(&world, &wish("v1", TAX), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
        let (last, seen) = run_judged(&world, &wish("v2", said), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
        assert_eq!(last_line(&last).0, "failed", "{said}: {last}");
        assert!(seen.lines.iter().any(|line| line["type"] == "job" && line["job"]["id"] == "v1"), "{said}: the app knows which job it was: {:?}", seen.lines);
        assert_eq!((scripts.made(), book.all().iter().filter(|job| job.end.is_none() && !job.parts.is_empty()).count()), (1, 0), "{said}");
    }
}

/// One that broke off in the middle has no card, and a word ends it all the same.
#[tokio::test(start_paused = true)]
async fn a_job_without_a_card_ends_by_a_word_and_an_old_one_asks_first() {
    let lines = ["part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"", "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\" after 1"].map(str::to_owned);
    const WORDS: &str = "Zeynep notunu yaz, 14:00 alarmını kur";
    let left = |hours: i64| {
        let since = freefall::clock::now().saturating_sub(jiff::Span::new().hours(hours));
        Job::new("a1", WORDS, false, job::read(&lines, &|name| apps().find(name).is_some()).expect("two parts"), since).told(1, "Notu yazdım.").proven(1)
    };
    let world = World::new();
    let scripts = Scripts::new(&["done \"Saat on.\""], &[(ALARM, Reply::Lines(ALARM_LINES))], &[]);

    let mut book = Passing::default();
    jobs::save(&mut book, left(0)).expect("saved");
    let (last, seen) = run_judged(&world, &wish("b1", "durdur"), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!((last_line(&last).0, scripts.made(), seen.lines.iter().filter(|line| line["type"] == "job").count()), ("failed", 0, 1), "{last}");

    // yesterday's makes way for something else, and the same words ask whether he still wants it
    jobs::save(&mut book, left(13)).expect("saved");
    let (last, _) = run_judged(&world, &wish("b2", "Saat kaç, bir de günlerden ne"), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last), ("done", "Saat on."));
    assert!(jobs::find(&book, "a1").is_none());
    jobs::save(&mut book, left(13)).expect("saved");
    let (last, seen) = run_judged(&world, &wish("b3", WORDS), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!((last_line(&last).0, seen.job_cards[0].question.as_str(), world.count("alarm")), ("rests", "Devam edeyim mi?", 0));
    let (last, _) = answered(&world, "a1", WORDS, &seen, true, &scripts, &mut book).await;
    assert_eq!((last_line(&last), world.count("alarm: 14:00"), world.count("not:")), (("done", "Alarmı kurdum."), 1, 0));
}

/// The same with the real Claude: cargo test --features live-eval --test here_rests -- --ignored --nocapture
#[cfg(feature = "live-eval")]
mod live {
    use freefall::brain::{Brain, Thinker};
    use freefall::consent;
    use freefall::core::prompt;
    use freefall::handover;

    use super::*;

    const SITE: &str = "== com.apple.mobilesafari Safari
# giris at vergi.ornek.fi
[!cerez] title Bu site çerez kullanıyor
[!cerez] button Tümünü kabul et -> +cerez
[!cerez] button Yalnızca gerekli olanlar -> +cerez
[cerez] title Vergi Dairesi
[cerez] text Vergi kartı, beyanname ve ödemeler
[cerez] button E-hizmetlere giriş yap -> banka
[cerez] link İletişim -> iletisim
# iletisim
title İletişim
text Telefonla hafta içi 9-16
# banka
title Kimlik doğrulama
text Nasıl giriş yapmak istersin?
button Mobil imza -> mobil
button Örnek Banka -> numara
button Uzak Banka -> uzak
button Vazgeç -> back
# mobil
title Mobil imza
field Telefon numarası
# uzak
title Uzak Banka
field Kullanıcı numarası
# numara
title Örnek Banka
text Kullanıcı numaranı yaz
field Kullanıcı numarası
[!Kullanıcı numarası] off Devam
[Kullanıcı numarası] button Devam -> !numara: {Kullanıcı numarası}; =onay
# onay
[!onaylandi] title Örnek Banka
[!onaylandi] text Bankanın uygulamasına bir onay isteği gönderdik. Uygulamayı aç, 4821 kodunu karşılaştır ve onayla.
[!onaylandi] spinner Onayın bekleniyor
[!onaylandi] button Girişi iptal et -> !iptal; =banka
[onaylandi] title Hoş geldin
[onaylandi] text Yeni mesajın yok
[onaylandi] button Vergi kartım -> kart
[onaylandi] button Beyannameler -> beyanname
[onaylandi] button Çıkış yap -> !çıkış; =giris
# beyanname
title Beyannameler
text Bekleyen beyannamen yok
# kart
title Vergi kartım
text Geçerli: 1 Ocak - 31 Aralık
text Vergi oranın = %18,5
text Ek oran = %39
text Yıllık gelir sınırı = 41.200 €
== com.apple.mobilenotes Notlar
# notlar
title Notlar
== com.apple.mobiletimer Saat
# saat
title Alarmlar
";

    async fn said(world: &World, wish: &Wish<'_>, book: &mut dyn Keep) -> (Value, Seen) {
        let thinker = Thinker::plan("claude-sonnet-5-6");
        let (tell, from) = mpsc::unbounded_channel();
        let (to, mut incoming) = mpsc::unbounded_channel();
        let start = Instant::now();
        let clock = || start.elapsed();
        let mut maker = || Some(Brain::start(&thinker, &prompt::SYSTEM));
        let mut judge = Judge::new(Brain::start(&thinker.with_claude(consent::JUDGE_MODEL), consent::JUDGE));
        let mut listener = Brain::start(&thinker, handover::LISTENER);
        let minds = Minds { mind: &mut maker, judge: Some(&mut judge), listener: Some(&mut listener), web: None, vault: &[], heard: None };
        let work = async {
            let outgoing = tell;
            carry_out(wish, Mode::Smart, &apps(), minds, Shelf { jobs: book, lasting: Lasting::Kept, planning: Planning::default(), layouts: None, habits: &[], facts: &[], ways: &[], atlas: &Atlas::default(), memory: None }, Line { incoming: &mut incoming, outgoing: &outgoing, turns: &phone::alone() }, &clock).await.last
        };
        let (last, seen) = tokio::join!(work, attend(world, from, to, PhoneApp::default(), start));
        (serde_json::from_str(&serde_json::to_string(&last).expect("written")).expect("read"), seen)
    }

    async fn signs_in(words: &str, comes_back: &str) -> Result<String, String> {
        let world = World::staged(phone::scene::Scene::read(SITE), &[], &[], phone::Pace { answer: Duration::from_millis(12), blank: Duration::from_millis(300) });
        let mut book = Passing::default();
        let start = Instant::now();
        let (last, seen) = said(&world, &wish("v1", words), &mut book).await;
        let card = seen.job_cards.last().map(|card| format!("{} {}", card.question, card.content));
        if last_line(&last).0 != "rests" {
            return Err(format!("it did not wait for him: {last}, {:?}", world.facts()));
        }
        let first = start.elapsed();
        world.raise("onaylandi");
        let start = Instant::now();
        let (last, _) = said(&world, &wish("v2", comes_back), &mut book).await;
        let is_right = last_line(&last).0 == "done" && last_line(&last).1.contains("18,5") && world.facts() == ["numara: 40302010"] && book.all().iter().all(|job| job.end.is_some());
        let told = format!("{:.1} s, card {card:?}, then {:.1} s: {last}, {:?}", first.as_secs_f64(), start.elapsed().as_secs_f64(), world.facts());
        if is_right { Ok(told) } else { Err(told) }
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "asks the real Claude"]
    async fn he_signs_in_at_his_bank() {
        const SAID: [(&str, &str); 4] = [
            ("vergi.ornek.fi sitesine gir, girişte Örnek Banka'yı seç, kullanıcı numaram 40302010 onu yaz, kodu gönder, ben bankanın uygulamasında onaylayana kadar bekle, sonra vergi yüzdemi söyle", "Tamam onayladım"),
            ("Safari'den vergi.ornek.fi'yi aç Örnek Banka ile giriş yap 40302010 kullanıcı numarası ben onaylayınca vergi oranıma bak kaçmış", "Bitti"),
            ("Vergi dairesinde yüzdem kaç bi bak, vergi.ornek.fi, Örnek Banka'yla giriyorum numaram 40302010", "Devam et"),
            ("vergi.ornek.fi adresinde Örnek Banka ile oturum aç, müşteri numaram 40302010, bana vergi kartımdaki oranı oku", "Girdik, devam edebilirsin"),
        ];
        let tries = SAID.map(|(words, back)| signs_in(words, back));
        let [a, b, c, d] = tries;
        let all = tokio::join!(a, b, c, d);
        let all = [all.0, all.1, all.2, all.3];
        all.iter().for_each(|one| println!("{one:?}\n"));
        println!("{} of {} right", all.iter().filter(|one| one.is_ok()).count(), all.len());
        assert!(all.iter().all(Result::is_ok));
    }
}

#[tokio::test(start_paused = true)]
async fn chat_words_redirect_a_call_without_claiming_he_did_it() {
    const PARTS: &[(&str, Reply)] = &[("Sepetimi aç", Reply::Lines(&["done \"Atladım.\""]))];
    let world = World::new();
    let mut book = Passing::default();
    let scripts = Scripts::new(&["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "tap \"Giriş Yap\"", "need login \"ornek.fi'ye giriş yap\""], PARTS, &[]);
    let ask = wish("a1", "Sepetimi aç");
    let (last, seen) = run_judged(&world, &ask, Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last).0, "rests");
    let about = seen.job_cards[0].id();
    let later = Wish { answer: Some((about.clone(), true, Some("bir dakika".into()))), ..wish("a1", "Sepetimi aç") };
    let (last, _) = run_judged(&world, &later, Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last).0, "rests");
    let change = Wish { answer: Some((about, true, Some("bunu atla".into()))), ..ask };
    let (last, seen) = run_judged(&world, &change, Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last), ("done", "Atladım."));
    assert!(seen.job_cards.is_empty());
    let job = jobs::find(&book, "a1").expect("the job");
    assert!(job.words.ends_with("\nbunu atla"));
    assert!(scripts.asks().iter().any(|(_, kind)| kind == "part:Sepetimi aç"));
}

/// "Bitti" on the card means nothing else, also where there is nobody who could weigh his words.
#[tokio::test(start_paused = true)]
async fn chat_a_plain_word_on_a_call_needs_nobody_who_listens() {
    let world = World::new();
    let mut book = Passing::default();
    let scripts = Scripts::new(&["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "tap \"Giriş Yap\"", "need login \"ornek.fi'ye giriş yap\""], &[], &[]);
    let (_, seen) = run_judged(&world, &wish("a1", "Sepetimi aç"), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    let about = seen.job_cards[0].id();
    for (words, waits) in [("bir dakika", true), ("Bitti", false)] {
        let wish = Wish { answer: Some((about.clone(), false, Some(words.into()))), ..wish("a1", "Sepetimi aç") };
        let (tell, mut told) = mpsc::unbounded_channel();
        let (_to, mut incoming) = mpsc::unbounded_channel();
        let mut nobody = || None::<ScriptOrJudge>;
        let shelf = Shelf { jobs: &mut book, lasting: Lasting::Kept, planning: Planning { plans: None, task: None }, layouts: None, habits: &[], facts: &[], ways: &[], atlas: &Atlas::default(), memory: None };
        let start = Instant::now();
        carry_out(&wish, Mode::Smart, &apps(), Minds::alone(&mut nobody), shelf, Line { incoming: &mut incoming, outgoing: &tell, turns: &phone::alone() }, &|| start.elapsed()).await;
        told.close();
        let job = jobs::find(&book, "a1").expect("the job");
        assert_eq!(job.gate(1).is_some(), waits, "{words}: {job:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn chat_a_yes_in_another_chat_does_not_answer_a_resting_card() {
    let now = freefall::clock::now();
    let card = Asked { question: "Göndereyim mi?".into(), place: "WhatsApp".into(), content: "Deneme".into(), yes: "Gönder".into(), vault: None };
    let mut book = Passing::default();
    let job = Job::of_one("a1", MSG_ALI, false, job::Gate::answer(card, now), &[], now);
    jobs::save(&mut book, job).expect("a resting job");
    let other = Wish { chat: Some("new"), ..wish("b2", "evet") };
    let scripts = Scripts::new(&["answer \"Peki.\""], &[], &[]);
    let (last, _) = run(&World::new(), &other, Mode::Ask, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last), ("answer", "Peki."));
    assert!(jobs::find(&book, "a1").and_then(|job| job.gate(1)).is_some());
}

/// What waits there began with nothing but a yes in a talk, and he says yes once more: to something else, in a chat in which nothing was said yet, or in its own. Any of them would send what he was
/// asked about there, and only its key may.
#[tokio::test(start_paused = true)]
async fn chat_no_yes_in_words_answers_a_card() {
    let now = freefall::clock::now();
    let card = Asked { question: "Göndereyim mi?".into(), place: "WhatsApp".into(), content: "Deneme".into(), yes: "Gönder".into(), vault: None };
    let told = || vec![("Yarın için hava".to_owned(), "Yağmurlu. Şemsiyeyi anımsatayım mı?".to_owned())];
    for (chat, before, is_something_else) in [("new", told(), true), ("new", Vec::new(), false), ("old", told(), false)] {
        let mut book = Passing::default();
        jobs::save(&mut book, Job { is_in_talk: true, chat: Some("old".into()), ..Job::of_one("a1", "Evet", false, job::Gate::answer(card.clone(), now), &[], now) }).expect("a resting job");
        let other = Wish { chat: Some(chat), before, ..wish("b2", "Evet") };
        let scripts = Scripts::new(&["answer \"Peki.\""], &[], &[]);
        let (last, _) = run(&World::new(), &other, Mode::Ask, &scripts, &mut book, PhoneApp::default()).await;
        assert_eq!(last_line(&last) == ("answer", "Peki."), is_something_else, "{last}");
        assert!(jobs::find(&book, "a1").and_then(|job| job.gate(1)).is_some(), "in {chat}: {last}");
    }
}

/// "Devam et" is about what was left, unless the chat in which he says it has an answer that may go on. Everything else there is a request of its own.
#[tokio::test(start_paused = true)]
async fn chat_go_on_takes_up_what_was_left() {
    const PARTS: &[(&str, Reply)] = &[("Zeynep için not yaz", Reply::Lines(NOTE_LINES))];
    let told = || vec![("Hava nasıl".to_owned(), "Yağmurlu.".to_owned())];
    for (said, before, goes_on) in [("devam et", Vec::new(), true), (NOTE, told(), true), ("devam et", told(), false), ("evet", Vec::new(), false)] {
        let mut book = Passing::default();
        jobs::save(&mut book, Job::broken("a1", NOTE, "Notlar", "", Default::default(), Vec::new(), freefall::clock::now())).expect("a job that broke off");
        let scripts = Scripts::new(&["answer \"Peki.\""], PARTS, &[]);
        let other = Wish { chat: Some("new"), before, ..wish("b2", said) };
        let (last, _) = run(&World::new(), &other, Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
        assert_eq!(last_line(&last), if goes_on { ("done", "Notu yazdım.") } else { ("answer", "Peki.") }, "{said}");
    }
}
