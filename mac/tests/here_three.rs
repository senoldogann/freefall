//! Several requests done at once inside the app of the phone. Each has a mind, an app that listens to it and an owner who answers it; the phone is one for all of them, its hands do one thing after
//! the other, and it is written down who did what on whose page. The book is one for all of them as well.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use freefall::brain::BrainError;
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::companion::{FromApp, ToApp};
use freefall::consent::Inquiry;
use freefall::core::atlas::Atlas;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::core::habit::Habit;
use freefall::core::job::Job;
use freefall::core::order::Order;
use freefall::core::prompt;
use freefall::here::desk::Desk;
use freefall::here::speaking::Seen;
use freefall::here::turns::Turns;
use freefall::here::{Line, Minds, Planning, Shelf, Wish, carry_out};
use freefall::jobs::Lasting;
use freefall::language::Language;
use freefall::ports::{Device, Mind};
use freefall::store::{Keep, StoreError};
use freefall::watch::Until;
use freefall::web::{Found, Question, Web};
use futures_util::FutureExt;
use futures_util::future::join_all;
use phone::scene::Scene;
use phone::{Fate, Fault, Moment, Pace, SimulatedPhone, World};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::Instant;

type Lines = &'static [&'static str];

const fn seconds(count: u64) -> Duration {
    Duration::from_secs(count)
}

const SAFARI: &str = "com.apple.mobilesafari";
const CHATS: &str = "net.whatsapp.WhatsApp";
const CLOCK: &str = "com.apple.mobiletimer";
const NOTES: &str = "com.apple.mobilenotes";

fn apps() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![app(SAFARI, "Safari"), app("com.spotify.client", "Spotify"), app(CHATS, "WhatsApp"), app(CLOCK, "Saat"), app(NOTES, "Notlar")])
}

/// What one request did on the screen, and who had brought up the page on which it did that. Nobody: it was there before.
#[derive(Debug, Clone)]
struct Did {
    who: String,
    what: &'static str,
    is_press: bool,
    page_of: Option<String>,
}

/// What is left of the app once iOS has ended it.
type Bytes = Arc<Mutex<Vec<u8>>>;

/// The book on the disk. With a write the app may end.
struct Disk {
    bytes: Bytes,
    jobs: Vec<Job>,
    fate: Arc<Fate>,
}

impl Keep for Disk {
    fn all(&self) -> &[Job] {
        &self.jobs
    }

    fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
        self.fate.pass(Moment::Disk);
        if !self.fate.is_dead() {
            *self.bytes.lock().expect("the disk") = serde_json::to_vec(&jobs).expect("written");
            self.jobs = jobs;
            self.fate.pass(Moment::Disk);
        }
        Ok(())
    }
}

/// The app of the phone from its start to its end.
struct Stage {
    world: World,
    hands: tokio::sync::Mutex<SimulatedPhone>,
    did: Mutex<Vec<Did>>,
    page_of: Mutex<Option<String>>,
    turns: Arc<Turns>,
    desk: Arc<Desk>,
    fate: Arc<Fate>,
    /// What each request has come to, as soon as the app has heard it.
    ended: Mutex<Vec<(&'static str, String, String)>>,
    start: Instant,
}

impl Stage {
    fn new(world: World) -> Self {
        Self::begun(world, &Bytes::default(), Fate::new(&[]))
    }

    fn begun(world: World, bytes: &Bytes, fate: Arc<Fate>) -> Self {
        let (start, desk) = (Instant::now(), Arc::new(Desk::default()));
        let jobs = serde_json::from_slice(&bytes.lock().expect("the disk")).unwrap_or_default();
        desk.turn().lay_out(Disk { bytes: bytes.clone(), jobs, fate: fate.clone() });
        let (hands, turns) = (tokio::sync::Mutex::new(world.phone(&fate)), Turns::new(Box::new(move || start.elapsed())));
        Self { hands, world, did: Mutex::default(), page_of: Mutex::default(), turns, desk, fate, ended: Mutex::default(), start }
    }

    async fn do_for(&self, who: &str, op: BridgeOp) -> BridgeReply {
        // as the hands of the app: one thing after the other, in the order in which it was asked for
        let mut hands = self.hands.lock().await;
        match op {
            BridgeOp::IsLocked => return BridgeReply::Bool { value: false },
            BridgeOp::Apps => return BridgeReply::Apps { apps: hands.apps().await.expect("apps") },
            _ => {}
        }
        let place = || (self.world.apps().0, self.world.page());
        let (before, what) = (place(), op.name());
        let opens = matches!(op, BridgeOp::Open { .. } | BridgeOp::GoTo { .. });
        let is_press = match &op {
            BridgeOp::Act { request, .. } | BridgeOp::AxAsk { request, .. } => request.kind == 7,
            BridgeOp::TypeText { .. } | BridgeOp::PressReturn | BridgeOp::Touch { .. } | BridgeOp::Drag { .. } => true,
            _ => false,
        };
        self.did.lock().expect("the list").push(Did { who: who.to_owned(), what, is_press, page_of: self.page_of.lock().expect("whose").clone() });
        let reply = freefall::alone::perform(&mut *hands, op, phone::HOME).await;
        if opens || place() != before {
            *self.page_of.lock().expect("whose") = Some(who.to_owned());
        }
        reply
    }

    /// Who had the phone do something else than look, one after the other.
    fn order(&self) -> Vec<String> {
        let mut order: Vec<String> = self.did.lock().expect("the list").iter().filter(|did| did.is_press || did.what.starts_with("going") || did.what == "opening").map(|did| did.who.clone()).collect();
        order.dedup();
        order
    }

    fn nobody_pressed_on_a_page_of_somebody_else(&self) {
        for did in self.did.lock().expect("the list").iter().filter(|did| did.is_press) {
            assert!(did.page_of.as_ref().is_none_or(|owner| *owner == did.who), "{did:?}");
        }
    }

    async fn all(&self, asked: &[Ask]) -> Vec<End> {
        let all = join_all(asked.iter().map(|ask| ask.done(self)));
        tokio::time::timeout(seconds(3_600), all).await.expect("somebody waits for ever")
    }

    fn now(&self) -> Duration {
        self.start.elapsed()
    }
}

/// What comes from the app at some time.
#[derive(Debug, Clone, Copy)]
enum Comes {
    Stop,
    Says(&'static str),
    /// iOS has ended the app, or whatever was at the other end.
    Nobody,
}

#[derive(Clone)]
struct Ask {
    id: &'static str,
    words: &'static str,
    /// What whoever thinks says to each question, one after the other, and what to each part of a job.
    says: &'static [Lines],
    parts: &'static [(&'static str, Lines)],
    /// A thought takes so long.
    thinks: Duration,
    /// His answer to every question, after so long.
    agrees: Option<(bool, Duration)>,
    begins: Duration,
    comes: Option<(Duration, Comes)>,
    breaks: bool,
    seen: Option<(BridgeReply, Duration)>,
    answer: Option<(String, bool)>,
    /// What he says to whether something is to be done once more.
    wants_it_again: bool,
    /// The way in which these words were done before.
    habit: Lines,
    /// What he has said before it in that chat, and what he has heard.
    before: &'static [(&'static str, &'static str)],
    /// It has stood in the line of the app for so long before it begins.
    waited: Duration,
}

fn ask(id: &'static str, words: &'static str, says: &'static [Lines]) -> Ask {
    Ask { id, words, says, parts: &[], thinks: seconds(3), agrees: Some((true, seconds(2))), begins: Duration::ZERO, comes: None, breaks: false, seen: None, answer: None, wants_it_again: false, habit: &[], before: &[], waited: Duration::ZERO }
}

/// What the app has seen of a request, and when.
struct End {
    kind: String,
    text: String,
    /// Whether the habit did not fit any more.
    is_out_of_date: bool,
    lines: Vec<(Duration, Value)>,
    asked: Vec<String>,
    over: Duration,
}

impl std::fmt::Debug for End {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(formatter, "{} {:?} after {:?}", self.kind, self.text, self.over)?;
        for (at, line) in &self.lines {
            let what = match line["type"].as_str() {
                Some("bridge") => format!("{} {}", line["op"]["op"], line["op"]["bundle_id"]),
                Some("job") => format!("{} {}", line["job"]["steps"], line["job"]["need"]),
                _ => format!("{} {}", line["text"], line["question"]),
            };
            writeln!(formatter, "  {at:?} {} {}", line["type"].as_str().unwrap_or_default(), what.replace("null", ""))?;
        }
        Ok(())
    }
}

impl End {
    fn is(&self, kind: &str, part: &str) -> bool {
        self.kind == kind && self.text.contains(part)
    }

    fn told(&self, doing: &str) -> Vec<Duration> {
        self.lines.iter().filter(|(_, line)| line["doing"] == doing).map(|(at, _)| *at).collect()
    }

    /// What it waits for.
    fn card(&self) -> Option<Inquiry> {
        self.lines.iter().rev().find_map(|(_, line)| serde_json::from_value(line["job"]["need"].clone()).ok())
    }

    fn questions(&self) -> Vec<&str> {
        self.lines.iter().filter(|(_, line)| line["type"] == "ask").filter_map(|(_, line)| line["question"].as_str()).collect()
    }
}

struct Thinks {
    ask: Ask,
    turn: usize,
    said: Lines,
    lines: std::slice::Iter<'static, &'static str>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Mind for Thinks {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.asked.lock().expect("the list").push(message.to_owned());
        tokio::time::sleep(self.ask.thinks).await;
        let mine = message.lines().find(|line| line.contains("YOUR PART")).unwrap_or_default();
        let part = self.ask.parts.iter().find(|(goal, _)| mine.contains(goal)).map(|(_, lines)| *lines);
        match part.or_else(|| self.ask.says.get(self.turn).copied()) {
            Some(lines) => self.said = lines,
            None if self.ask.breaks => panic!("a request breaks off in the middle"),
            // shown the page once more after the last line, it says that line again
            None => self.said = &self.said[self.said.len().saturating_sub(1)..],
        }
        self.lines = self.said.iter();
        self.turn += 1;
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        Ok(self.lines.next().map(|line| (*line).to_owned()))
    }
}

const FOUND: &str = "Maç cumartesi 20.00'de.";
const SEARCH: Duration = seconds(11);

fn searching() -> Web {
    let (web, mut questions) = mpsc::unbounded_channel::<Question>();
    tokio::spawn(async move {
        while let Some(question) = questions.recv().await {
            tokio::time::sleep(SEARCH).await;
            drop(question.reply.send(Ok(Found { text: FOUND.into(), sources: Vec::new() })));
        }
    });
    web
}

impl Ask {
    async fn done(&self, stage: &Stage) -> End {
        tokio::time::sleep(self.begins).await;
        let (tell, mut from) = mpsc::unbounded_channel::<ToApp>();
        let (to, mut incoming) = mpsc::unbounded_channel::<FromApp>();
        let (asked, catalog, atlas, clock) = (Arc::new(Mutex::new(Vec::new())), apps(), Atlas::default(), || stage.now());
        let habit = Habit { pattern: self.words.into(), lines: self.habit.iter().map(|line| (*line).to_owned()).collect(), failed: 0, last: freefall::clock::now(), of: None, is_rephrased: true, is_cut: false, language: Language::Turkish };
        let habits = if self.habit.is_empty() { Vec::new() } else { vec![habit] };
        let seen = self.seen.clone().map(|(reply, age)| Seen { reply, age });
        let answer = self.answer.clone().map(|(card, is_given)| (card, is_given, None));
        let before = self.before.iter().map(|(words, answer)| ((*words).to_owned(), (*answer).to_owned())).collect();
        let wish = Wish { id: self.id, words: self.words, is_called: true, by_phrase: false, seen, before, chat: (!self.before.is_empty()).then_some(self.id), is_following: false, answer, attachment: None, waited: self.waited };
        let work = async {
            let outgoing = tell;
            let mut book = stage.desk.page(self.id).expect("it is open");
            let mut maker = || Some(Thinks { ask: self.clone(), turn: 0, said: &[], lines: [].iter(), asked: asked.clone() });
            let minds = Minds { web: Some(searching()), ..Minds::alone(&mut maker) };
            let shelf = Shelf { jobs: &mut book, lasting: Lasting::Kept, planning: Planning::default(), layouts: None, habits: &habits, facts: &[], ways: &[], atlas: &atlas, memory: None };
            let carried = carry_out(&wish, Mode::Smart, &catalog, minds, shelf, Line { incoming: &mut incoming, outgoing: &outgoing, turns: &stage.turns }, &clock);
            // as the thread of a request in the app
            let carried = AssertUnwindSafe(carried).catch_unwind().await.ok();
            drop(book);
            let is_out_of_date = carried.as_ref().and_then(|carried| carried.finished.as_ref()).is_some_and(|finished| finished.report.is_out_of_date);
            let last = carried.map_or_else(|| json!({ "type": "broke off" }), |carried| serde_json::to_value(&carried.last).expect("written"));
            let (kind, text) = (last["type"].as_str().unwrap_or_default().to_owned(), last["text"].as_str().unwrap_or_default().to_owned());
            stage.ended.lock().expect("the list").push((self.id, kind.clone(), text.clone()));
            (kind, text, is_out_of_date, stage.now())
        };
        let app = async {
            let (mut lines, mut to) = (Vec::new(), Some(to));
            let begun = stage.now();
            let mut comes = self.comes;
            loop {
                let due = async {
                    match comes {
                        Some((at, _)) => tokio::time::sleep((begun + at).saturating_sub(stage.now())).await,
                        None => std::future::pending().await,
                    }
                };
                let message = tokio::select! {
                    biased;
                    message = from.recv() => message,
                    () = due => {
                        let line = match comes.take() {
                            Some((_, Comes::Stop)) => json!({ "type": "stop", "id": self.id }),
                            Some((_, Comes::Says(text))) => json!({ "type": "say", "id": self.id, "text": text }),
                            _ => {
                                to = None;
                                continue;
                            }
                        };
                        say(&to, line);
                        continue;
                    }
                };
                let Some(message) = message else { break };
                let line = serde_json::to_value(&message).expect("written");
                lines.push((stage.now(), line.clone()));
                match line["type"].as_str() {
                    Some("bridge") => {
                        let reply = stage.do_for(self.id, serde_json::from_value(line["op"].clone()).expect("an operation")).await;
                        say(&to, json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
                    }
                    Some("order") => {
                        let order: Order = serde_json::from_value(line["order"].clone()).expect("an order");
                        let answer = stage.world.carry_out(&stage.fate, line["id"].as_str().unwrap_or_default(), &order).await.expect("the app is there");
                        say(&to, json!({ "type": "did", "id": line["id"], "is_done": answer.is_ok(), "text": "Kuruldu." }));
                    }
                    Some("ask") => {
                        let inquiry: Inquiry = serde_json::from_value(line).expect("a question");
                        if let (Some((is_given, after)), Some(to)) = (self.agrees, to.clone()) {
                            let is_given = is_given && (self.wants_it_again || inquiry.yes != "Yine de yap");
                            tokio::spawn(async move {
                                tokio::time::sleep(after).await;
                                say(&Some(to), json!({ "type": "consent", "about": inquiry.id(), "is_given": is_given }));
                            });
                        }
                    }
                    _ => {}
                }
            }
            lines
        };
        let ((kind, text, is_out_of_date, over), lines) = tokio::join!(work, app);
        let asked = asked.lock().expect("the list").clone();
        End { kind, text, is_out_of_date, lines, asked, over }
    }
}

fn say(to: &Option<mpsc::UnboundedSender<FromApp>>, line: Value) {
    if let Some(to) = to {
        drop(to.send(serde_json::from_value(line).expect("a line of the app")));
    }
}

fn at_the_clock() -> Stage {
    Stage::new(ready())
}

fn ready() -> World {
    let world = World::new();
    world.open(&[CLOCK]);
    world
}

const SENT: &str = "mesaj: Ali: Geliyorum";

/// Looks it up and needs no screen.
fn searches() -> Ask {
    ask("search", "Sonraki maçı araştır", &[&["web \"=\""]])
}

/// Goes through two apps, with a thought on each page.
fn reads() -> Ask {
    ask("read", "Sabahki alarmıma ve notlarıma bak", &[&["open \"Saat\"", "tap \"06:41\"", "look"], &["open \"Notlar\"", "read down 5"], &["answer \"İkisi de orada.\""]])
}

fn writes() -> Ask {
    ask("write", WORDS, &[&["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""]])
}

const ALMOST: Duration = Duration::from_millis(150);

#[tokio::test(start_paused = true)]
async fn one_searches_and_the_other_reads_and_each_ends_as_soon_as_if_it_were_alone() {
    let alone = [at_the_clock().all(&[searches()]).await.remove(0).over, at_the_clock().all(&[reads()]).await.remove(0).over];
    assert!(alone[0] > seconds(13) && alone[1] > seconds(9), "{alone:?}");
    for second in [0, 500, 4_000] {
        for reader_first in [true, false] {
            let (searcher_begins, reader_begins) = if reader_first { (Duration::from_millis(second), Duration::ZERO) } else { (Duration::ZERO, Duration::from_millis(second)) };
            let stage = at_the_clock();
            let ends = stage.all(&[Ask { begins: searcher_begins, ..searches() }, Ask { begins: reader_begins, ..reads() }]).await;
            assert!(ends[0].is("answer", FOUND) && ends[1].is("answer", "İkisi de orada."), "{ends:#?}");
            // whoever begins while another one has the screen looks at nothing, and is done even sooner
            let late = [ends[0].over.saturating_sub(searcher_begins + alone[0]), ends[1].over.saturating_sub(reader_begins + alone[1])];
            assert!(late.iter().all(|late| *late < ALMOST), "{second} ms, {reader_first}: {late:?}");
            assert!(ends.iter().all(|end| end.told("waiting").is_empty()), "nobody waited for the other one");
            stage.nobody_pressed_on_a_page_of_somebody_else();
        }
    }
}

#[tokio::test(start_paused = true)]
async fn two_that_need_the_screen_take_turns_only_where_an_app_is_opened() {
    let stage = at_the_clock();
    let ends = stage.all(&[reads(), Ask { begins: Duration::from_millis(500), ..writes() }]).await;
    assert!(ends[0].is("answer", "İkisi de orada.") && ends[1].is("done", "Yazdım."), "{ends:#?}");
    // the reader had it first, and lets the other one go first where he opens the next app
    assert_eq!(stage.order(), ["read", "write", "read"], "{:#?}", stage.did);
    stage.nobody_pressed_on_a_page_of_somebody_else();
    assert_eq!(stage.world.count(SENT), 1);
    for end in &ends {
        let waits: Vec<&(Duration, Value)> = end.lines.iter().filter(|(_, line)| line["doing"] == "waiting").collect();
        assert_eq!(waits.len(), 1, "{:#?}", end.lines);
        assert_eq!(waits[0].1, json!({ "type": "working", "text": "Telefonu bekliyorum", "doing": "waiting" }));
        // once it has the screen he is told again what it is at
        let at = end.lines.iter().position(|line| line == waits[0]).expect("there");
        let words = |at: usize| end.lines[at].1["text"].clone();
        assert!(words(at - 1).as_str().is_some_and(|text| text.contains("açılıyor")) && words(at + 1) == words(at - 1), "{:#?}", end.lines);
    }
    // what it read before is not what is in front afterwards, so the page that it opened is read anew
    assert!(ends[0].asked[2].contains("Alışveriş"), "{}", ends[0].asked[2]);
}

/// The app that it was in is in front no more when it opens that once again, and it has to know that.
#[tokio::test(start_paused = true)]
async fn an_app_that_another_one_has_covered_is_opened_again() {
    let stage = at_the_clock();
    let again = ask("again", "Sabahki alarmım açık mı bir bak", &[&["open \"Saat\"", "look"], &["open \"Saat\"", "tap \"06:41\"", "done \"Açık.\""]]);
    let ends = stage.all(&[again, Ask { begins: Duration::from_millis(500), ..writes() }]).await;
    assert!(ends[0].is("done", "Açık.") && ends[1].is("done", "Yazdım."), "{ends:#?}");
    assert_eq!(stage.order(), ["again", "write", "again"], "{:#?}", stage.did);
    stage.nobody_pressed_on_a_page_of_somebody_else();
}

/// Both are in the same app. What the first one comes back to is the page on which the other one has left it, and not the one that it had seen there.
#[tokio::test(start_paused = true)]
async fn an_app_that_both_use_is_read_anew() {
    let stage = at_the_clock();
    let reads = ask("read", "Ali en son ne yazmış bir bak", &[&["open \"WhatsApp\"", "look"], &["open \"WhatsApp\"", "tap \"Ali\"", "look"], &["answer \"Okudum.\""]]);
    let ends = stage.all(&[reads, Ask { begins: Duration::from_millis(500), ..writes() }]).await;
    assert!(ends[0].is("answer", "Okudum.") && ends[1].is("done", "Yazdım."), "{ends:#?}");
    assert_eq!(stage.order(), ["read", "write", "read"], "{:#?}", stage.did);
    assert!(ends[0].asked[1].contains("Sohbetler") && ends[0].asked[2].contains("Geliyorum"), "{}", ends[0].asked[2]);
    // "Ali" was a chat to open, and is the name above the page by now
    let has_pressed = stage.did.lock().expect("the list").iter().any(|did| did.who == "read" && did.is_press);
    assert!(!has_pressed, "what it has seen before is not there any more: {:#?}", stage.did);
}

/// He stays on his page as long as he opens nothing, also while he thinks and while he is asked something.
#[tokio::test(start_paused = true)]
async fn who_has_the_screen_keeps_it_while_he_thinks_and_while_the_owner_is_asked() {
    let stage = at_the_clock();
    let asks = ask("first", "Ali'ye geliyorum yaz", &[&["open \"WhatsApp\"", "tap \"Ali\"", "look"], &["type \"Mesaj\" \"Geliyorum\"", "look"], &["tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""]]);
    let ends = stage.all(&[Ask { agrees: Some((true, seconds(30))), ..asks }, Ask { begins: seconds(4), ..ask("second", "Notlar'ı aç", &[]) }]).await;
    assert!(ends[0].is("done", "Yazdım.") && ends[1].is("done", "Notlar açık."), "{ends:#?}");
    assert!(ends[1].over > ends[0].over && ends[0].over > seconds(39), "{:?} {:?}", ends[0].over, ends[1].over);
    // one that nobody has to think about waits like any other, and nobody is asked for it
    assert!(ends[1].asked.is_empty() && ends[1].told("waiting").len() == 1);
    assert_eq!(stage.order(), ["first", "second"]);
    stage.nobody_pressed_on_a_page_of_somebody_else();
}

#[tokio::test(start_paused = true)]
async fn whoever_begins_while_another_one_has_the_screen_thinks_without_a_page() {
    let stage = at_the_clock();
    let ends = stage.all(&[reads(), Ask { begins: seconds(4), ..writes() }, Ask { begins: seconds(4), ..searches() }]).await;
    assert!(ends[1].is("done", "Yazdım.") && ends[2].is("answer", FOUND), "{ends:#?}");
    for end in &ends[1..] {
        assert!(end.asked[0].contains(prompt::TAKEN) && !end.asked[0].contains("<screen>\n") && end.asked[0].contains("Installed apps"), "{}", end.asked[0]);
    }
    assert!(ends[0].asked[0].contains("06:41") && !ends[0].asked[0].contains(prompt::TAKEN));
    assert!(ends[2].told("waiting").is_empty());
}

/// A line behind a question only reads the answer, and that is no reason to wait for the screen.
#[tokio::test(start_paused = true)]
async fn whoever_reads_what_was_found_waits_for_nobody() {
    let stage = at_the_clock();
    let searches = ask("search", "Sonraki maçı bul ve kısaca anlat", &[&["web \"=\"", "look"], &["answer \"Cumartesi.\""]]);
    let holds = Ask { agrees: None, ..writes() };
    let ends = stage.all(&[holds, Ask { begins: seconds(1), ..searches }]).await;
    assert!(ends[1].is("answer", "Cumartesi.") && ends[1].told("waiting").is_empty(), "{:#?}", ends[1]);
    assert!(ends[1].asked[1].contains(FOUND) && ends[1].asked[1].contains(prompt::TAKEN), "{}", ends[1].asked[1]);
    assert!(ends[1].over < ends[0].over, "the other one waits for an answer of his that does not come");
}

const TWO_SHOPS: &str = "== com.apple.mobilesafari Safari
# kitap
title Kitapçı
button Devam -> !kitap
== com.apple.mobilenotes Notlar
# not
title Notlar
button Devam -> !not
== com.apple.mobiletimer Saat
# saat
title Alarmlar
";

/// Both pages have a button of the same name, and the one that is in front by then is not the one that he has seen.
#[tokio::test(start_paused = true)]
async fn what_was_seen_before_another_one_had_the_screen_is_not_pressed_on_its_page() {
    let world = World::staged(Scene::read(TWO_SHOPS), &[], &[(SAFARI, &["kitap"])], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    let stage = Stage::new(world);
    let presses = ask("press", "Devam düğmesine bir de sen bas", &[&["tap \"Devam\"", "done \"Bastım.\""], &["open \"Safari\"", "tap \"Devam\"", "done \"Bastım.\""]]);
    let opens = Ask { thinks: seconds(1), ..ask("open", "Notlarımı göster bakalım", &[&["open \"Notlar\"", "done \"Açık.\""]]) };
    let ends = stage.all(&[presses, opens]).await;
    assert!(ends[0].is("done", "Bastım.") && ends[1].is("done", "Açık."), "{ends:#?}");
    assert!(ends[0].asked[0].contains("Kitapçı") && ends[0].asked[1].contains("another request of the owner's has used the screen") && ends[0].asked[1].contains("title \"Notlar\""), "{}", ends[0].asked[1]);
    assert_eq!((stage.world.count("kitap"), stage.world.count("not")), (1, 0), "{:?}", stage.world.facts());
    stage.nobody_pressed_on_a_page_of_somebody_else();
}

/// A known way is not out of date because another one has had the screen. One that does not fit his page is.
#[tokio::test(start_paused = true)]
async fn a_habit_is_not_blamed_for_what_another_one_has_opened() {
    let world = || World::staged(Scene::read(TWO_SHOPS), &[], &[(SAFARI, &["kitap"])], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO });
    let presses = |habit: Lines| Ask { habit, ..ask("press", "Devam düğmesine bir de sen bas", &[&["open \"Safari\"", "tap \"Devam\"", "done \"Bastım.\""]]) };
    let opens = Ask { begins: Duration::from_millis(5), ..ask("open", "Notlar'ı aç", &[]) };
    let stage = Stage::new(world());
    let ends = stage.all(&[presses(&["tap \"Devam\"", "done \"Bastım.\""]), opens]).await;
    assert!(ends[0].is("done", "Bastım.") && ends[1].is("done", "Notlar açık."), "{ends:#?}");
    assert!(ends[0].asked[0].contains("another request of the owner's has used the screen"), "{:?}", ends[0].asked);
    assert!(!ends[0].is_out_of_date && (stage.world.count("kitap"), stage.world.count("not")) == (1, 0), "{:?}", stage.world.facts());
    assert!(Stage::new(world()).all(&[presses(&["tap \"Tamam\"", "done \"Bastım.\""])]).await[0].is_out_of_date);
}

/// The page that was read while he spoke is his as long as nobody else has had the screen since.
#[tokio::test(start_paused = true)]
async fn what_he_looked_at_when_he_began_to_speak_counts_only_if_nobody_else_had_the_screen() {
    let stage = at_the_clock();
    let look = BridgeOp::ReadFront { skeleton: Default::default(), asks_for_code: false, until: Until::Now };
    let page = stage.do_for("app", look.clone()).await;
    let says: &[Lines] = &[&["tap \"06:41\"", "done \"Bu.\""], &["answer \"Artık orada değil.\""]];
    let mine = Ask { seen: Some((page.clone(), Duration::from_millis(300))), ..ask("mine", "Şuna bir de sen bak", says) };
    let ends = stage.all(std::slice::from_ref(&mine)).await;
    let looks = |end: &End| end.lines.iter().filter(|(_, line)| line["op"]["op"] == "read_front").count();
    assert!(ends[0].is("done", "Bu.") && ends[0].asked[0].contains("06:41") && looks(&ends[0]) == 0, "{:#?}", ends[0]);
    // another one has opened something while he spoke
    let stage = at_the_clock();
    let quick = Ask { thinks: Duration::ZERO, ..ask("quick", "WhatsApp'ı aç", &[]) };
    let ends = stage.all(&[quick, Ask { begins: Duration::from_millis(400), seen: Some((page, Duration::from_millis(300))), ..mine }]).await;
    assert!(ends[0].is("done", "WhatsApp açık.") && !ends[1].asked[0].contains("06:41") && ends[1].asked[0].contains("Sohbetler"), "{ends:#?}");
}

#[tokio::test(start_paused = true)]
async fn a_stop_ends_one_and_no_other() {
    let alone = at_the_clock().all(&[writes()]).await.remove(0).over;
    // whoever waits hears it at once and has done nothing
    let stage = at_the_clock();
    let ends = stage.all(&[writes(), Ask { begins: seconds(1), comes: Some((Duration::from_millis(3_500), Comes::Stop)), ..reads() }]).await;
    assert!(ends[0].is("done", "Yazdım.") && ends[1].is("failed", "Durdurdum."), "{ends:#?}");
    assert_eq!((ends[0].over, ends[1].over), (alone, Duration::from_millis(4_500)));
    assert_eq!((stage.order(), stage.world.count(SENT)), (vec!["write".to_owned()], 1));
    // and whoever has it leaves it to the next
    let stage = at_the_clock();
    let ends = stage.all(&[Ask { agrees: None, comes: Some((seconds(6), Comes::Stop)), ..writes() }, Ask { begins: seconds(1), ..reads() }]).await;
    assert!(ends[0].is("failed", "Durdurdum.") && ends[1].is("answer", "İkisi de orada."), "{ends:#?}");
    assert!(ends[0].over < seconds(7) && ends[1].told("opening").iter().any(|at| *at >= ends[0].over && *at < ends[0].over + ALMOST), "{ends:#?}");
    assert_eq!(stage.world.count(SENT), 0);
    stage.nobody_pressed_on_a_page_of_somebody_else();
}

/// Whoever thinks needs no screen for that, so nobody has to wait until his words are heard.
#[tokio::test(start_paused = true)]
async fn what_he_says_while_it_waits_is_heard_at_once() {
    let stage = at_the_clock();
    let holds = Ask { agrees: None, ..writes() };
    let waits = Ask { begins: seconds(1), comes: Some((seconds(5), Comes::Says("boş ver, onun yerine maçı söyle"))), ..ask("wait", "Notlarıma bir bak", &[&["open \"Notlar\"", "read down 5"], &["web \"maç\""]]) };
    let ends = stage.all(&[holds, waits]).await;
    assert!(ends[1].is("answer", FOUND) && ends[1].asked.len() == 2, "{:#?}", ends[1]);
    assert!(ends[1].asked[1].contains("<said>boş ver, onun yerine maçı söyle</said>") && ends[1].over < seconds(1 + 5 + 1 + 3 + 11) + ALMOST, "{:?}", ends[1].over);
    assert_eq!(stage.order(), ["write"]);
}

#[tokio::test(start_paused = true)]
async fn a_line_that_breaks_ends_its_own_request() {
    // the one that waits
    let stage = at_the_clock();
    let ends = stage.all(&[writes(), Ask { begins: seconds(1), comes: Some((Duration::from_millis(3_500), Comes::Nobody)), ..reads() }]).await;
    assert!(ends[0].is("done", "Yazdım.") && ends[1].kind == "failed" && ends[1].over == Duration::from_millis(4_500), "{ends:#?}");
    // and the one that has the screen
    let stage = at_the_clock();
    let ends = stage.all(&[Ask { agrees: None, comes: Some((seconds(6), Comes::Nobody)), ..writes() }, Ask { begins: seconds(1), ..reads() }]).await;
    assert!(ends[0].kind == "failed" && ends[0].over < seconds(7) && ends[1].is("answer", "İkisi de orada."), "{ends:#?}");
    stage.nobody_pressed_on_a_page_of_somebody_else();
}

#[tokio::test(start_paused = true)]
async fn one_that_breaks_off_leaves_the_screen_to_the_others() {
    let stage = at_the_clock();
    let breaks = Ask { breaks: true, ..ask("break", "Alarmlarıma bak", &[&["open \"Saat\"", "tap \"06:41\"", "look"]]) };
    let ends = stage.all(&[breaks, Ask { begins: seconds(1), ..writes() }, Ask { begins: seconds(1), ..searches() }]).await;
    assert_eq!(ends[0].kind, "broke off");
    assert!(ends[1].is("done", "Yazdım.") && ends[2].is("answer", FOUND), "{ends:#?}");
    assert_eq!((stage.order(), stage.world.count(SENT)), (vec!["break".to_owned(), "write".to_owned()], 1));
    assert!(!stage.turns.is_taken());
    // one that breaks off after it has sent something leaves that in the book, for whoever asks for the same
    let stage = at_the_clock();
    let breaks = Ask { breaks: true, says: &writes_and_thinks().says[..1], ..writes_and_thinks() };
    let ends = stage.all(&[breaks, Ask { begins: seconds(1), ..searches() }, Ask { begins: seconds(20), ..writes() }]).await;
    assert!(ends[0].kind == "broke off" && ends[1].is("answer", FOUND) && ends[2].is("failed", "Bunu yapmış olabilirim, bir daha yapmadım"), "{ends:#?}");
    assert_eq!(stage.world.count(SENT), 1);
}

// A job

const NEEDS: &[(&str, Lines)] = &[("Siparişimi tamamla", &["look", "done \"Siparişin tamam.\""])];

fn pays(need: &'static [Lines]) -> Ask {
    Ask { parts: NEEDS, ..ask("pay", "Siparişimi tamamla", need) }
}

/// A code runs out and a payment sheet closes when something else is opened, so whoever waits already leaves that page to him for three minutes.
#[tokio::test(start_paused = true)]
async fn a_page_that_waits_for_a_payment_is_kept_for_him() {
    const PAYMENT: &[Lines] = &[&["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "need payment \"Öde\""]];
    const LOGIN: &[Lines] = &[&["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "need login \"Giriş yap\""]];
    let waits = Ask { begins: seconds(1), ..writes() };
    // a place has become free, and what the app begins then he has said before he was at that page
    let was_in_line = Ask { begins: seconds(60), waited: seconds(59), ..ask("look", "Sabahki alarmıma bir bak", &[&["open \"Saat\"", "tap \"06:41\"", "done \"Yedide.\""]]) };
    for (need, kept) in [(PAYMENT, 180_u64), (LOGIN, 0)] {
        let stage = at_the_clock();
        let ends = stage.all(&[pays(need), waits.clone(), was_in_line.clone()]).await;
        assert!(ends[0].kind == "rests" && ends[1].is("done", "Yazdım.") && ends[2].is("done", "Yedide."), "{ends:#?}");
        let got_it = ends[1].told("opening").into_iter().next_back().expect("it was opened");
        // the time of the card is that of the clock on the wall, which stands still in a test
        let after = got_it.saturating_sub(ends[0].over).as_secs();
        assert!((kept.saturating_sub(8)..kept + 2).contains(&after), "{after} s");
        assert_eq!(stage.order(), ["pay", "write", "look"]);
    }
}

/// He has answered before the time is over, and his job goes on where he was. Whoever waits goes on waiting for as long as that takes, and no longer.
#[tokio::test(start_paused = true)]
async fn whoever_has_answered_his_card_gets_the_page_that_was_kept() {
    const PAYMENT: &[Lines] = &[&["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "need payment \"Öde\""]];
    let card = at_the_clock().all(&[pays(PAYMENT)]).await[0].card().expect("a card");
    let stage = at_the_clock();
    let answers = Ask { begins: seconds(60), answer: Some((card.id(), true)), ..pays(PAYMENT) };
    let ends = stage.all(&[pays(PAYMENT), Ask { begins: seconds(1), ..writes() }, answers]).await;
    assert!(ends[0].kind == "rests" && ends[1].is("done", "Yazdım.") && ends[2].is("done", "Siparişin tamam."), "{ends:#?}");
    assert!(ends[2].told("waiting").is_empty() && ends[2].asked[0].contains("Sepet"), "{}", ends[2].asked[0]);
    let got_it = ends[1].told("opening").into_iter().next_back().expect("it was opened");
    assert!(got_it >= ends[2].over && got_it < ends[2].over + ALMOST, "{got_it:?} {:?}", ends[2].over);
    stage.nobody_pressed_on_a_page_of_somebody_else();
}

/// Each part opens an app of its own, and the last one does something for good.
const PARTS: &[Lines] = &[&["part 1 \"alışveriş notunu oku\" in \"Notlar\"", "part 2 \"Ali'nin son mesajını oku\" in \"WhatsApp\" after 1", "part 3 \"06:41 alarmını kur\" in \"Saat\" after 2"]];
const ALL_PARTS: &[(&str, Lines)] = &[
    ("alışveriş notunu oku", &["open \"Notlar\"", "read down 5", "done \"Notu okudum.\""]),
    ("Ali'nin son mesajını oku", &["open \"WhatsApp\"", "tap \"Ali\"", "look", "done \"Mesajı okudum.\""]),
    ("06:41 alarmını kur", &["alarm \"2099-01-05 06:41\"", "done \"Alarmı kurdum.\""]),
];

fn has_parts() -> Ask {
    Ask { parts: ALL_PARTS, ..ask("job", "Notuma ve Ali'nin mesajına bakıp altı kırk bire alarm kur", PARTS) }
}

#[tokio::test(start_paused = true)]
async fn between_two_parts_of_a_job_the_screen_is_free() {
    let stage = at_the_clock();
    let looks = ask("look", "Sabahki alarmıma bir bak", &[&["open \"Saat\"", "tap \"06:41\"", "done \"Yedide.\""]]);
    // it comes while the first part is at it
    let ends = stage.all(&[has_parts(), Ask { begins: seconds(4), ..looks }]).await;
    assert!(ends[0].is("done", "Alarmı kurdum.") && ends[1].is("done", "Yedide."), "{ends:#?}");
    assert_eq!(stage.order(), ["job", "look", "job"], "{:#?}", stage.did);
    assert_eq!(ends[1].told("waiting").len(), 1, "{:#?}", ends[1]);
    // it has it as soon as that part is done, and not only where the next one has thought and opens something
    let got_it = ends[1].told("opening").into_iter().next_back().expect("it was opened");
    assert!(got_it + seconds(2) < ends[0].told("opening")[1], "{got_it:?} {:?}", ends[0].told("opening"));
    stage.nobody_pressed_on_a_page_of_somebody_else();
}

// The book

/// Has sent it, and thinks about what it says for a while.
fn writes_and_thinks() -> Ask {
    ask("first", WORDS, &[&["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "look"], &["done \"Yazdım.\""]])
}

const WORDS: &str = "WhatsApp'tan Ali'ye geliyorum yaz";
const ELSEWHERE: &str = "Aynısını başka bir sohbette de istedin. Orada yaptım ya da yapıyorum, burada bir daha yapmadım: \"Geliyorum\" (Ali, net.whatsapp.WhatsApp).";

#[tokio::test(start_paused = true)]
async fn the_same_words_do_it_once_and_the_other_one_says_so() {
    for late in [0, 500, 3_200] {
        let stage = at_the_clock();
        let ends = stage.all(&[writes_and_thinks(), Ask { begins: Duration::from_millis(late), ..writes() }]).await;
        assert!(ends[0].is("done", "Yazdım."), "{late} ms: {ends:#?}");
        assert_eq!((ends[1].kind.as_str(), ends[1].text.as_str(), ends[1].asked.len()), ("failed", ELSEWHERE, 1), "{late} ms, without a further thought");
        assert!(ends[1].questions().is_empty(), "nobody asks him about what is not done");
        assert_eq!(stage.world.count(SENT), 1);
        stage.nobody_pressed_on_a_page_of_somebody_else();
    }
}

/// In a talk that goes on the same words say nothing by themselves: here he says yes in two chats, and it is about somebody else in each of them.
#[tokio::test(start_paused = true)]
async fn the_same_yes_in_two_talks_is_about_two_things() {
    const YES: &str = "Evet, böyle gönder";
    const TO_ALI: &[Lines] = &[&["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""]];
    const TO_AYSE: &[Lines] = &[&["open \"WhatsApp\"", "tap \"Ayşe\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""]];
    let talk = |id: &'static str, says: &'static [Lines], before: &'static [(&'static str, &'static str)]| Ask { before, ..ask(id, YES, says) };
    let ali = || talk("ali", TO_ALI, &[("Ali'ye geliyorum yaz", "Ali'ye \"Geliyorum\" yazayım mı?")]);
    let stage = at_the_clock();
    let ends = stage.all(&[ali(), talk("ayse", TO_AYSE, &[("Ayşe'ye geliyorum yaz", "Ayşe'ye \"Geliyorum\" yazayım mı?")])]).await;
    assert!(ends.iter().all(|end| end.is("done", "Yazdım.")), "{ends:#?}");
    assert_eq!((stage.world.count(SENT), stage.world.count("mesaj: Ayşe: Geliyorum")), (1, 1));
    // and if it is about the same person after all, it is done once
    let stage = at_the_clock();
    let ends = stage.all(&[ali(), Ask { id: "again", ..ali() }]).await;
    assert!(ends[0].is("done", "Yazdım.") && ends[1].text == ELSEWHERE, "{ends:#?}");
    assert_eq!(stage.world.count(SENT), 1);
}

/// It was done before he asked for it here, and the one that did it is still at it.
#[tokio::test(start_paused = true)]
async fn what_was_done_in_another_chat_he_is_asked_about_and_his_yes_counts() {
    let at = {
        let stage = at_the_clock();
        stage.all(&[writes_and_thinks()]).await[0].over.saturating_sub(seconds(1))
    };
    for wants_it_again in [false, true] {
        let stage = at_the_clock();
        let ends = stage.all(&[writes_and_thinks(), Ask { begins: at, wants_it_again, ..writes() }]).await;
        assert!(ends[0].is("done", "Yazdım."), "{ends:#?}");
        assert_eq!(ends[1].questions()[0], "Bunu daha önce yapmış olabilirim. Yine de yapayım mı?");
        let (kind, text) = if wants_it_again { ("done", "Yazdım.") } else { ("failed", "Bunu yapmış olabilirim, bir daha yapmadım: \"Geliyorum\"") };
        assert!(ends[1].is(kind, text), "{:#?}", ends[1]);
        assert_eq!(stage.world.count(SENT), 1 + usize::from(wants_it_again));
    }
}

/// He agrees to something in one chat while what he has agreed to in another one is done and still looked at there. The same yes says nothing about that, and he is not asked about it here.
#[tokio::test(start_paused = true)]
async fn a_yes_in_a_talk_asks_nothing_about_another_one() {
    const YES: &str = "Evet, böyle gönder";
    const TO_AYSE: &[Lines] = &[&["open \"WhatsApp\"", "tap \"Ayşe\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""]];
    let ali = || Ask { words: YES, before: &[("Ali'ye geliyorum yaz", "Ali'ye \"Geliyorum\" yazayım mı?")], ..writes_and_thinks() };
    let at = at_the_clock().all(&[ali()]).await[0].over.saturating_sub(seconds(1));
    let stage = at_the_clock();
    let ayse = Ask { begins: at, before: &[("Ayşe'ye geliyorum yaz", "Ayşe'ye \"Geliyorum\" yazayım mı?")], ..ask("ayse", YES, TO_AYSE) };
    let ends = stage.all(&[ali(), ayse]).await;
    assert!(ends[1].questions() == ["Göndereyim mi?"] && ends.iter().all(|end| end.is("done", "Yazdım.")), "{ends:#?}");
    assert_eq!((stage.world.count(SENT), stage.world.count("mesaj: Ayşe: Geliyorum")), (1, 1));
}

/// A whole sentence says by itself what it is about, also in a chat in which something else was said before. It is done already, so he is asked as everywhere.
#[tokio::test(start_paused = true)]
async fn the_same_sentence_is_asked_about_in_a_talk_as_well() {
    let at = at_the_clock().all(&[writes_and_thinks()]).await[0].over.saturating_sub(seconds(1));
    let stage = at_the_clock();
    let ends = stage.all(&[writes_and_thinks(), Ask { begins: at, before: &[("Hava nasıl", "Yağmurlu.")], ..writes() }]).await;
    assert_eq!((ends[1].questions()[0], stage.world.count(SENT)), ("Bunu daha önce yapmış olabilirim. Yine de yapayım mı?", 1), "{ends:#?}");
}

fn sets(id: &'static str, words: &'static str) -> Ask {
    ask(id, words, &[&["alarm \"2099-01-05 06:41\"", "done \"Kuruldu.\""]])
}

#[tokio::test(start_paused = true)]
async fn the_same_order_is_done_once_and_both_say_that_it_is_done() {
    for words in ["Altı kırk bire alarm kur", "Yarın altı kırk birde uyandır beni"] {
        let stage = at_the_clock();
        let ends = stage.all(&[sets("one", "Altı kırk bire alarm kur"), sets("two", words)]).await;
        assert!(ends.iter().all(|end| end.is("done", "Kuruldu.")), "{ends:#?}");
        assert_eq!(stage.world.count("alarm: 06:41"), 1);
    }
}

/// Two things in one sentence, said twice: whoever does the second one first does not take the other one for done because of the first.
#[tokio::test(start_paused = true)]
async fn what_both_have_ordered_holds_up_neither_of_them() {
    const SAYS: &[Lines] = &[&["alarm \"2099-01-05 06:41\"", "remind \"süt\"", "done \"İkisi de tamam.\""]];
    for late in [0, 20, 40, 60, 100] {
        let stage = at_the_clock();
        let two = |id: &'static str| ask(id, "Alarm kur ve süt almayı anımsat", SAYS);
        let ends = stage.all(&[two("one"), Ask { begins: Duration::from_millis(late), ..two("two") }]).await;
        assert!(ends.iter().all(|end| end.kind == "done"), "{late} ms: {ends:#?}");
        assert_eq!((stage.world.count("alarm: 06:41"), stage.world.count("anımsatıcı: süt")), (1, 1), "{late} ms");
    }
}

/// Both are ended together wherever iOS ends the app, and both are asked for again when it is opened. Or the phone does something and its answer gets lost. Nothing is done twice, and nobody says
/// that something is done which is not.
#[tokio::test(start_paused = true)]
async fn whatever_goes_wrong_when_nothing_of_two_is_done_twice() {
    let alarm = |id: &'static str| sets(id, if id == "alarm" { "Altı kırk bire alarm kur" } else { "Yarın altı kırk birde uyandır beni" });
    let pairs: [(&str, [Ask; 2]); 4] = [("the same words", [writes_and_thinks(), writes()]), ("the same order", [alarm("alarm"), alarm("other")]), ("two things", [writes(), alarm("alarm")]), ("a job", [has_parts(), alarm("alarm")])];
    for (name, pair) in pairs {
        let calm = Stage::begun(ready(), &Bytes::default(), Fate::new(&[]));
        calm.all(&pair).await;
        let moments = calm.fate.moments().len();
        assert!(moments >= 8, "{name}: {moments}");
        for fault in (0..moments).flat_map(|at| [Fault::Kill(at), Fault::Lose(at)]) {
            let (world, bytes, fate) = (ready(), Bytes::default(), Fate::new(&[fault]));
            let stage = Stage::begun(world.clone(), &bytes, fate.clone());
            tokio::select! {
                biased;
                () = fate.death() => {}
                _ = stage.all(&pair) => {}
            }
            let mut ended = std::mem::take(&mut *stage.ended.lock().expect("the list"));
            drop(stage);
            // the app is opened again, and asks once more for what it has not heard the end of
            let again: Vec<Ask> = pair.iter().filter(|ask| !ended.iter().any(|(id, ..)| *id == ask.id)).cloned().collect();
            let stage = Stage::begun(world.clone(), &bytes, Fate::new(&[]));
            stage.all(&again).await;
            ended.extend(std::mem::take(&mut *stage.ended.lock().expect("the list")));
            let (sent, alarms) = (world.count(SENT), world.count("alarm: 06:41"));
            assert!(sent <= 1 && alarms <= 1, "{name}, {fault:?}: {sent} {alarms} {ended:#?}");
            for (id, kind, text) in &ended {
                let is_done = if ["first", "write"].contains(id) { sent == 1 } else { alarms == 1 };
                // whoever thinks here says so in any case once he was told of an answer that got lost
                assert!(kind != "done" || is_done || matches!(fault, Fault::Lose(_)), "{name}, {fault:?}: {id} says {text:?}");
                assert!(["done", "failed"].contains(&kind.as_str()), "{name}, {fault:?}: {id} {kind} {text:?}");
            }
            assert_eq!(ended.len(), 2, "{name}, {fault:?}: {ended:#?}");
        }
    }
}
