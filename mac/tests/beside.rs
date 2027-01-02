//! Several requests at once with a Mac (`serve::beside`). The loop of the service is played here, with the phone of the other tests in its hands and the agent for what it does itself. The requests
//! beside, the door to them, the line for the screen and the book are the real ones. The app answers by itself, and its line can break.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use freefall::afar::AsksLock;
use freefall::agent::{Agent, Errand, Event, Start, Task};
use freefall::brain::BrainError;
use freefall::bridge::{BridgeOp, BridgeReply, Takes};
use freefall::companion::{FromApp, Sorts, ToApp};
use freefall::consent::{Consent, Inquiry};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::{Limits, Mode};
use freefall::core::layout::Layout;
use freefall::core::narrate::Doing;
use freefall::core::numbers::Numbers;
use freefall::core::order::Receipt;
use freefall::core::schedule::When;
use freefall::here::desk::{Desk, Page};
use freefall::jobs::{self, Book, Runner};
use freefall::ports::{Device, Mind};
use freefall::seal::Seal;
use freefall::serve::beside::{Asked, AtHand, Beside, Course, MOST, Stock, Thinking, Wanted, Work, known, lend, next_wanted};
use freefall::store::{Layouts, Passing, Plans};
use freefall::web::{Found, Question, Web};
use phone::{Fate, SimulatedPhone, World};
use serde_json::Value;
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

type Lines = &'static [&'static str];

const fn seconds(count: u64) -> Duration {
    Duration::from_secs(count)
}

fn apps() -> Vec<App> {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    vec![app("com.apple.mobilesafari", "Safari"), app("net.whatsapp.WhatsApp", "WhatsApp"), app("com.apple.mobiletimer", "Saat"), app("com.apple.mobilenotes", "Notlar")]
}

/// What he asks for, and what whoever thinks says to each question about it, one after the other.
#[derive(Debug, Clone, Copy)]
struct Ask {
    id: &'static str,
    words: &'static str,
    says: &'static [Lines],
}

/// Looks it up and needs no screen.
const SEARCHES: Ask = Ask { id: "search", words: "Sonraki maçı araştır", says: &[&["web \"=\""]] };
/// Goes through two apps, with a thought on each page.
const READS: Ask = Ask { id: "read", words: "Sabahki alarmıma ve notlarıma bak", says: &[&["open \"Saat\"", "tap \"06:41\"", "look"], &["open \"Notlar\"", "read down 5"], &["answer \"İkisi de orada.\""]] };
const WRITES: Ask = Ask { id: "write", words: "WhatsApp'tan Ali'ye geliyorum yaz", says: &[&["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""]] };
const SENT: &str = "mesaj: Ali: Geliyorum";
const PLANS: Ask = Ask { id: "plan", words: "Her sabah sekizde havayı söyle", says: &[&["schedule \"daily 08:00\" \"hava durumunu söyle\"", "done \"Planladım.\""], &["done \"Peki, planlamadım.\""]] };
const WAKES: Ask = Ask { id: "wake", words: "Altı kırk bire alarm kur", says: &[&["alarm \"2099-01-05 06:41\"", "done \"Kuruldu.\""]] };

const THINKS: Duration = seconds(3);
const SEARCH: Duration = seconds(11);
const FOUND: &str = "Maç cumartesi 20.00'de.";
const ALMOST: Duration = Duration::from_millis(150);

/// Everybody who thinks here, and what each of them was asked and when.
#[derive(Clone)]
struct Minds {
    asks: Vec<Ask>,
    asked: Arc<Mutex<Vec<(Duration, String, String)>>>,
    start: Instant,
}

struct Thinks {
    ask: Ask,
    turn: usize,
    coming: VecDeque<&'static str>,
    minds: Minds,
}

impl Mind for Thinks {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.minds.asked.lock().expect("the list").push((self.minds.start.elapsed(), self.ask.id.into(), message.to_owned()));
        tokio::time::sleep(THINKS).await;
        let says = self.ask.says;
        // shown the page once more after the last line, it says that line again
        self.coming = says.get(self.turn).copied().unwrap_or_else(|| says.last().map_or(&[], |lines| &lines[lines.len() - 1..])).iter().copied().collect();
        self.turn += 1;
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        Ok(self.coming.pop_front().map(str::to_owned))
    }
}

impl Minds {
    fn mind(&self, id: &str) -> Thinks {
        let ask = *self.asks.iter().find(|ask| ask.id == id).expect("somebody has asked for it");
        Thinks { ask, turn: 0, coming: VecDeque::new(), minds: self.clone() }
    }

    /// What a request beside takes along.
    fn for_one_beside(&self, id: &str) -> (Stock, Thinking<Thinks>) {
        let mut mind = Some(self.mind(id));
        let (web, mut questions) = mpsc::unbounded_channel::<Question>();
        tokio::task::spawn_local(async move {
            while let Some(question) = questions.recv().await {
                tokio::time::sleep(SEARCH).await;
                drop(question.reply.send(Ok(Found { text: FOUND.into(), sources: Vec::new() })));
            }
        });
        let stock = Stock { mode: Mode::Ask, catalog: Catalog::new(apps()), habits: Vec::new(), facts: Vec::new(), ways: Vec::new(), atlas: Atlas::default(), forgotten: 0 };
        (stock, Thinking { mind: Box::new(move || mind.take()), judge: None, listener: None, web: Some(web as Web) })
    }

    fn times(&self, id: &str) -> Vec<Duration> {
        self.asked.lock().expect("the list").iter().filter(|(_, about, _)| about == id).map(|(at, ..)| *at).collect()
    }

    fn heard(&self, id: &str) -> Vec<String> {
        self.asked.lock().expect("the list").iter().filter(|(_, about, _)| about == id).map(|(.., message)| message.clone()).collect()
    }
}

/// The app on the phone, with all that it has heard of each request.
#[derive(Clone)]
struct PhoneApp {
    heard: Arc<Mutex<Vec<(Duration, String, Value)>>>,
    /// Whether its line to the Mac is there.
    is_there: Arc<AtomicBool>,
    /// What he says to a question after two seconds. Nothing if he is to be asked in vain.
    agrees: Option<bool>,
    sorts: Sorts,
    service: mpsc::UnboundedSender<FromApp>,
    world: World,
    start: Instant,
}

impl PhoneApp {
    fn says(&self, message: FromApp) {
        if self.is_there.load(Ordering::SeqCst)
            && let Some(message) = (self.sorts)(message)
        {
            drop(self.service.send(message));
        }
    }

    async fn listens(&self, mut told: mpsc::UnboundedReceiver<(String, ToApp)>) {
        while let Some((id, message)) = told.recv().await {
            self.heard.lock().expect("the list").push((self.start.elapsed(), id.clone(), serde_json::to_value(&message).expect("written")));
            let app = self.clone();
            match message {
                ToApp::Ask { inquiry } => if let Some(is_given) = self.agrees {
                    tokio::task::spawn_local(async move {
                        tokio::time::sleep(seconds(2)).await;
                        app.says(answer(&id, &inquiry, is_given));
                    });
                },
                ToApp::Order { id: number, order } => {
                    tokio::task::spawn_local(async move {
                        let said = app.world.carry_out(&Fate::new(&[]), &number, &order).await.expect("the app is there");
                        app.says(FromApp::Did { id: number, receipt: Receipt { is_done: said.is_ok(), text: "Kuruldu.".into(), prior_unknown: false } });
                    });
                }
                _ => {}
            }
        }
    }

    fn about(&self, id: &str) -> Vec<(Duration, Value)> {
        self.heard.lock().expect("the list").iter().filter(|(_, about, _)| about == id).map(|(at, _, line)| (*at, line.clone())).collect()
    }

    fn kinds(&self, id: &str) -> Vec<String> {
        self.about(id).iter().map(|(_, line)| line["type"].as_str().unwrap_or_default().to_owned()).collect()
    }

    fn times(&self, id: &str, doing: &str) -> Vec<Duration> {
        self.about(id).into_iter().filter(|(_, line)| line["doing"] == doing).map(|(at, _)| at).collect()
    }

    /// When it was over, and what he heard then.
    fn end(&self, id: &str) -> (Duration, String, String) {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let last = self.about(id).into_iter().rfind(|(_, line)| ["done", "answer", "failed"].contains(&text(&line["type"]).as_str()));
        last.map(|(at, line)| (at, text(&line["type"]), text(&line["text"]))).unwrap_or_default()
    }

    fn is(&self, id: &str, kind: &str, part: &str) -> bool {
        let (_, ended, text) = self.end(id);
        ended == kind && text.contains(part)
    }

    /// The question that it was asked last for this request.
    fn question(&self, id: &str) -> Inquiry {
        self.about(id).into_iter().rev().find(|(_, line)| line["type"] == "ask").and_then(|(_, line)| serde_json::from_value(line).ok()).expect("a question")
    }
}

fn answer(id: &str, inquiry: &Inquiry, is_given: bool) -> FromApp {
    FromApp::Consent { about: inquiry.id(), is_given, words: None, id: Some(id.to_owned()) }
}

/// What happens from outside.
#[derive(Clone)]
enum Comes {
    Ask(Ask),
    /// The app says this, whatever it has heard until then.
    Says(Arc<dyn Fn(&PhoneApp) -> FromApp>),
    /// The line of the app goes, or is back.
    Line(bool),
    /// The same with the phone.
    Phone(bool),
    /// He puts the phone away.
    Lock,
}

fn says(what: impl Fn(&PhoneApp) -> FromApp + 'static) -> Comes {
    Comes::Says(Arc::new(what))
}

fn stop(id: &'static str) -> Comes {
    says(move |_| FromApp::Stop { id: id.into() })
}

/// The service, as far as others are done beside what it is at.
struct Mac {
    minds: Minds,
    world: World,
    hands: SimulatedPhone,
    has_phone: Arc<AtomicBool>,
    is_locked: Arc<AtomicBool>,
    beside: Beside,
    book: Page,
    plans: Plans,
    layouts: Layouts,
    folder: PathBuf,
    /// Who had something done at the screen, one after the other.
    order: Arc<Mutex<Vec<String>>>,
    /// What the app has said that is about nothing at hand.
    other: Vec<FromApp>,
    tell: mpsc::UnboundedSender<(String, ToApp)>,
}

impl Mac {
    /// As `Service::attend`.
    async fn attends(&mut self, incoming: &mut mpsc::UnboundedReceiver<FromApp>) {
        loop {
            while let Some(over) = self.beside.ended.pop_front() {
                self.book.look_again();
                self.beside.is_seen_out(&over.asked.id);
                self.plans.look_again().expect("read");
                self.other.extend(over.left);
            }
            if let Some(asked) = self.beside.comes_up() {
                self.takes(asked, incoming).await;
                continue;
            }
            tokio::select! {
                biased;
                Some(over) = self.beside.overs.recv() => self.beside.ended.push_back(over),
                Some(message) = incoming.recv() => match Asked::of(&message) {
                    Some(asked) => self.takes(asked, incoming).await,
                    None => self.hears(message),
                },
                Some(wanted) = next_wanted(&mut self.beside.postponed, &mut self.beside.wants), if self.has_phone.load(Ordering::SeqCst) => if self.beside.is_awaited(&wanted) {
                    self.lends_a_hand(wanted).await;
                },
                () = tokio::time::sleep(seconds(1)) => {}
            }
        }
    }

    fn asks_lock(&self) -> AsksLock {
        let is_locked = self.is_locked.clone();
        Box::new(move || Box::pin(std::future::ready(Ok(is_locked.load(Ordering::SeqCst)))))
    }

    /// As `Service::lend_a_hand`, with a phone that nobody opens.
    async fn lends_a_hand(&mut self, wanted: Wanted) {
        if wanted.op.takes() == Takes::TheScreen {
            self.order.lock().expect("the list").push(wanted.lane.clone());
        }
        let reply = if wanted.op == BridgeOp::IsLocked {
            BridgeReply::Bool { value: self.is_locked.load(Ordering::SeqCst) }
        } else {
            let asks_lock = self.asks_lock();
            let work = lend(&mut self.hands, wanted.op.clone());
            tokio::pin!(work);
            loop {
                tokio::select! {
                    biased;
                    reply = &mut work => break reply,
                    Some(other) = self.beside.wants.recv() => match other.op {
                        BridgeOp::IsLocked => self.beside.hears_of_the_lock(other, &asks_lock),
                        _ => self.beside.puts_off(other, &apps()),
                    },
                }
            }
        };
        self.beside.answers(&wanted, reply);
    }

    fn hears(&mut self, message: FromApp) {
        if let FromApp::Stop { id } = &message {
            self.beside.drops(id);
        }
        self.other.push(message);
    }

    async fn takes(&mut self, asked: Asked, incoming: &mut mpsc::UnboundedReceiver<FromApp>) {
        match self.beside.course_of(&asked, false) {
            Course::AtHand(at_hand) => self.does_itself(asked, at_hand, incoming).await,
            Course::Beside => {
                let (stock, thinking) = self.minds.for_one_beside(&asked.id);
                self.beside.begin(asked, stock, thinking);
            }
            Course::Later => self.beside.lines_up(asked, false),
        }
    }

    /// As `Service::have_it_done`.
    async fn does_itself(&mut self, asked: Asked, at_hand: AtHand, incoming: &mut mpsc::UnboundedReceiver<FromApp>) {
        self.book.turns_to(&asked.id);
        let (mut mind, catalog, order, asks_lock) = (self.minds.mind(&asked.id), Catalog::new(apps()), self.order.clone(), self.asks_lock());
        let (hands, mut orders) = mpsc::unbounded_channel();
        let (_stop, stopped) = watch::channel(false);
        let (mut numbers, mut told, atlas) = (Numbers::default(), Told::new(), Atlas::default());
        let notify = |event| if matches!(event, Event::Starting { doing: Doing::Opening, .. }) { order.lock().expect("the list").push(asked.id.clone()) };
        let report = {
            let task = Task {
                request: &asked.text, words: &asked.text, plans: &mut self.plans, layouts: &mut self.layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &atlas, numbers: &mut numbers, told: &mut told,
                his: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None }, consent: Consent { mode: Mode::Full, judge: None, owner: None },
                book: Book::new(&mut self.book, &asked.id, &asked.text, None), hands: Some(hands), web: None, vault: &[], stopped,
            };
            let mut work = Box::pin(Agent::run(&mut self.hands, &mut mind, &catalog, task, Start::Blank, &notify));
            loop {
                while let Some(asked) = self.beside.comes_up_beside() {
                    let (stock, thinking) = self.minds.for_one_beside(&asked.id);
                    self.beside.begin(asked, stock, thinking);
                }
                tokio::select! {
                    biased;
                    Some(message) = incoming.recv() => match Asked::of(&message) {
                        Some(asked) => self.beside.lines_up(asked, false),
                        None => {
                            if let FromApp::Stop { id } = &message {
                                self.beside.drops(id);
                            }
                            self.other.push(message);
                        }
                    },
                    report = &mut work => break report,
                    Some(wanted) = self.beside.wants.recv() => match wanted.op {
                        BridgeOp::IsLocked => self.beside.hears_of_the_lock(wanted, &asks_lock),
                        _ => self.beside.answers(&wanted, known(&wanted.op, &apps())),
                    },
                    Some(over) = self.beside.overs.recv() => self.beside.ended.push_back(over),
                    Some(Errand { id, order, reply }) = orders.recv() => {
                        let said = self.world.carry_out(&Fate::new(&[]), &id, &order).await.expect("the app is there");
                        drop(reply.send(said.map(|_| "Kuruldu.".into())));
                    }
                }
            }
        };
        self.book.turns_away();
        drop(at_hand);
        let last = match report.expect("the phone is there").outcome {
            freefall::agent::Outcome::Done(text) => ToApp::Done { text },
            freefall::agent::Outcome::Answer(text) => ToApp::Answer { text },
            other => ToApp::Failed { text: format!("{other:?}") },
        };
        jobs::end(&mut self.book, &asked.id, "", true).expect("written");
        drop(self.tell.send((asked.id, last)));
    }
}

/// What is left at the end.
struct Day {
    mac: Mac,
    app: PhoneApp,
}

impl Day {
    /// Who had something done at the screen, whoever did several things one after the other once.
    fn order(&self) -> Vec<String> {
        let mut order = self.mac.order.lock().expect("the list").clone();
        order.dedup();
        order
    }
}

/// From the first request until two minutes after the last thing that happens.
async fn day(agrees: Option<bool>, at_once: usize, script: &[(Duration, Comes)]) -> Day {
    let world = World::new();
    world.open(&["com.apple.mobiletimer"]);
    let (start, folder, seal) = (Instant::now(), phone::nowhere(), Seal::new(&[7; 32]));
    let desk = Arc::new(Desk::default());
    desk.turn().lay_out(Passing::default());
    // where the service is in real life each has a thread. That would not go by the clock of a test
    let on_the_spot = |work: Work| {
        tokio::task::spawn_local(work());
        true
    };
    let mut beside = Beside::new(&desk, (folder.clone(), seal.clone()), on_the_spot);
    let ((tell, told), (service, mut incoming), is_there) = (mpsc::unbounded_channel(), mpsc::unbounded_channel(), Arc::new(AtomicBool::new(true)));
    let (say, hears) = (tell.clone(), is_there.clone());
    let kinds = ["alarm", "remind", "event"].map(str::to_owned).to_vec();
    beside.is_heard_by(move |id, message| hears.load(Ordering::SeqCst) && say.send((id.to_owned(), message)).is_ok(), kinds, Some(at_once));
    let asks = script.iter().filter_map(|(_, comes)| if let Comes::Ask(ask) = comes { Some(*ask) } else { None }).collect();
    let app = PhoneApp { heard: Arc::default(), is_there, agrees, sorts: beside.sorts(), service, world: world.clone(), start };
    let mut mac = Mac {
        minds: Minds { asks, asked: Arc::default(), start }, hands: world.phone(&Fate::new(&[])), world, has_phone: Arc::new(AtomicBool::new(true)), is_locked: Arc::default(), beside, book: desk.page_of_the_service().expect("it is open"),
        plans: Plans::load_from(&folder, &seal).expect("none").beside_others(&desk), layouts: Layouts::load_from(&folder, &seal).expect("none").beside_others(&desk), folder, order: Arc::default(), other: Vec::new(), tell,
    };
    let (has_phone, is_locked) = (mac.has_phone.clone(), mac.is_locked.clone());
    let happens = async {
        for (at, comes) in script {
            tokio::time::sleep(at.saturating_sub(start.elapsed())).await;
            match comes {
                Comes::Ask(ask) => app.says(FromApp::Task { chat: Some(ask.id.into()), before: Vec::new(), id: ask.id.into(), text: ask.words.into(), is_called: true, by_phrase: false, waited_ms: 0, attachment: None }),
                Comes::Says(what) => app.says(what(&app)),
                Comes::Line(is_there) => app.is_there.store(*is_there, Ordering::SeqCst),
                Comes::Phone(is_there) => has_phone.store(*is_there, Ordering::SeqCst),
                Comes::Lock => is_locked.store(true, Ordering::SeqCst),
            }
        }
        tokio::time::sleep(seconds(120)).await;
    };
    tokio::task::LocalSet::new()
        .run_until(async {
            tokio::select! {
                () = mac.attends(&mut incoming) => unreachable!("it goes on for ever"),
                () = app.listens(told) => unreachable!("the service can always tell it something"),
                () = happens => {}
            }
        })
        .await;
    Day { mac, app }
}

#[tokio::test(start_paused = true)]
async fn all_three_go_on_at_once_and_the_first_one_notices_nothing() {
    let alone = day(None, MOST, &[(Duration::ZERO, Comes::Ask(READS))]).await.app.end("read").0;
    let Day { mac, app } = day(Some(true), MOST, &[(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(WRITES)), (Duration::from_millis(1_500), Comes::Ask(SEARCHES))]).await;
    assert!(app.is("read", "answer", "İkisi de orada.") && app.is("write", "done", "Yazdım.") && app.is("search", "answer", FOUND), "{:#?}", app.heard);
    assert!(alone > seconds(9) && app.end("read").0 == alone, "{alone:?} {:?}", app.end("read"));
    // the others think meanwhile, without a page, and the one that needs none is done as if it were alone
    assert!(mac.minds.times("write")[0] < seconds(1) + ALMOST && mac.minds.times("search")[0] < Duration::from_millis(1_500) + ALMOST, "{:?}", mac.minds.asked);
    assert!(app.end("search").0 < Duration::from_millis(1_500) + THINKS + SEARCH + ALMOST);
    // he reads that the other one waits, and it has the screen as soon as the first one is over
    let (waits, opens) = (app.times("write", "waiting"), app.times("write", "opening"));
    assert_eq!(waits.len(), 1, "{:#?}", app.about("write"));
    assert!(waits[0] < alone && opens.last().is_some_and(|at| (alone..alone + ALMOST).contains(at)), "{alone:?} {opens:?}");
    assert_eq!((Day { mac, app: app.clone() }.order(), app.world.count(SENT)), (vec!["read".to_owned(), "write".to_owned()], 1));
}

/// Two requests ask the same in the same words, and the app says which of them he means.
#[tokio::test(start_paused = true)]
async fn a_yes_and_a_no_reach_the_one_that_has_asked() {
    let other = Ask { id: "other", ..PLANS };
    let yes = says(|app| answer("plan", &app.question("plan"), true));
    let no = says(|app| answer("other", &app.question("other"), false));
    let script = [(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(Ask { words: "Sabahları sekizde havayı söyle bana", ..other })), (seconds(1), Comes::Ask(PLANS)), (seconds(6), yes), (seconds(6), no)];
    let Day { mac, app } = day(None, MOST, &script).await;
    assert_eq!(app.question("plan").id(), app.question("other").id());
    assert!(app.is("plan", "done", "Planladım.") && app.is("other", "done", "Peki, planlamadım.") && app.is("read", "answer", ""), "{:#?}", app.heard);
    assert_eq!(mac.plans.all().len(), 1);
    assert!(mac.other.is_empty(), "{:?}", mac.other);
}

#[tokio::test(start_paused = true)]
async fn what_he_adds_and_his_stop_reach_the_one_he_means() {
    let waits = Ask { id: "wait", words: "Notlarıma bir bak", says: &[&["open \"Notlar\"", "read down 5"], &["web \"maç\""]] };
    let adds = says(|_| FromApp::Say { id: "wait".into(), text: "boş ver, onun yerine maçı söyle".into() });
    let Day { mac, app } = day(None, MOST, &[(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(WRITES)), (seconds(1), Comes::Ask(waits)), (seconds(5), adds), (seconds(6), stop("write"))]).await;
    assert!(app.is("wait", "answer", FOUND) && mac.minds.heard("wait")[1].contains("<said>boş ver, onun yerine maçı söyle</said>"), "{:#?}", app.about("wait"));
    assert!(app.is("write", "failed", "Durdurdum.") && app.end("write").0 == seconds(6), "{:?}", app.end("write"));
    assert!(app.is("read", "answer", "İkisi de orada.") && app.world.count(SENT) == 0);
}

/// Our app does one number once, and what it says of that counts for both.
#[tokio::test(start_paused = true)]
async fn each_hears_what_came_of_its_order_and_the_same_one_is_done_once() {
    let other = Ask { id: "other", words: "Yarın altı kırk birde uyandır beni", ..WAKES };
    let third = Ask { id: "third", words: "Yediye de kur", says: &[&["alarm \"2099-01-05 07:00\"", "done \"Kuruldu.\""]] };
    // the service does one of them itself, and then none
    for asks in [vec![WAKES, other, third], vec![READS, WAKES, other, third]] {
        let script: Vec<(Duration, Comes)> = asks.into_iter().map(|ask| (Duration::ZERO, Comes::Ask(ask))).collect();
        let Day { mac, app } = day(None, 4, &script).await;
        assert!(["wake", "other", "third"].iter().all(|id| app.is(id, "done", "Kuruldu.")), "{:#?}", app.heard);
        // whoever does not hear what came of it waits for ten seconds and has to ask once more
        assert!(["wake", "other", "third"].iter().all(|id| app.end(id).0 < THINKS + ALMOST && mac.minds.times(id).len() == 1), "{:?}", mac.minds.asked);
        assert_eq!((app.world.count("alarm: 06:41"), app.world.count("alarm: 07:00")), (1, 1));
    }
}

#[tokio::test(start_paused = true)]
async fn the_same_words_do_it_once_whoever_is_at_it() {
    let again = Ask { id: "again", ..WRITES };
    // the one that the service does itself has written it down when the other one comes to it, and the other way round
    for script in [vec![(Duration::ZERO, Comes::Ask(WRITES)), (seconds(1), Comes::Ask(again))], vec![(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(WRITES)), (seconds(1), Comes::Ask(again))]] {
        let app = day(Some(true), MOST, &script).await.app;
        assert!(app.is("write", "done", "Yazdım.") && app.is("again", "failed", "burada bir daha yapmadım"), "{:#?}", app.heard);
        assert_eq!(app.world.count(SENT), 1);
    }
    // what comes while a request of the same words is open goes beside it, also if the screen is free: only there he is asked about it
    let twice = Ask { id: "twice", ..SEARCHES };
    let Day { mac, app } = day(None, MOST, &[(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(SEARCHES)), (seconds(13), Comes::Ask(twice))]).await;
    assert!(app.end("read").0 < seconds(13) && app.end("search").0 > seconds(13) && app.is("twice", "answer", FOUND), "{:#?}", app.heard);
    assert!(mac.beside.is_empty());
}

/// He has answered nothing when his line breaks, and asks for both once more when it is back.
#[tokio::test(start_paused = true)]
async fn an_app_that_comes_back_hears_the_question_again_and_what_has_come_of_the_rest() {
    let script = [
        (Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(PLANS)), (seconds(1), Comes::Ask(SEARCHES)), (seconds(6), Comes::Line(false)), (seconds(20), Comes::Line(true)),
        (seconds(21), Comes::Ask(PLANS)), (seconds(21), Comes::Ask(SEARCHES)), (seconds(23), says(|app| answer("plan", &app.question("plan"), true))),
    ];
    let Day { mac, app } = day(None, MOST, &script).await;
    let after = |id: &str| app.about(id).into_iter().filter(|(at, _)| *at >= seconds(21)).map(|(_, line)| line["type"].as_str().unwrap_or_default().to_owned()).collect::<Vec<_>>();
    // what it was at, the question, and after his yes how it goes on
    assert_eq!(after("plan"), ["working", "ask", "working", "done"], "{:#?}", app.about("plan"));
    assert!(app.is("plan", "done", "Planladım.") && mac.plans.all().len() == 1);
    // that one was over while nobody could be told, and is not done a second time
    assert_eq!((after("search"), app.end("search").0, mac.minds.times("search").len()), (vec!["answer".to_owned()], seconds(21), 1));
}

/// An order that cannot be sent is told to nobody later, and whoever gave it hears so at once.
#[tokio::test(start_paused = true)]
async fn an_order_finds_no_app_or_one_that_does_not_know_it() {
    let fails = |id| Ask { id, words: if id == "wake" { "Alarm kur" } else { "Sayaç kur" }, says: if id == "wake" { &[&["alarm \"2099-01-05 06:41\"", "done \"Kuruldu.\""], &["fail \"Kuramadım.\""]] } else { &[&["timer 600", "done \"Kuruldu.\""], &["fail \"Kuramadım.\""]] } };
    let script = [(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(fails("wake"))), (seconds(1), Comes::Ask(fails("timer"))), (seconds(2), Comes::Line(false)), (seconds(20), Comes::Line(true)), (seconds(21), Comes::Ask(fails("wake"))), (seconds(21), Comes::Ask(fails("timer")))];
    let Day { mac, app } = day(None, MOST, &script).await;
    for id in ["wake", "timer"] {
        assert!(app.is(id, "failed", "Kuramadım.") && mac.minds.times(id)[1] < seconds(4) + ALMOST, "{:?} {:#?}", mac.minds.times(id), app.about(id));
    }
    assert_eq!(app.world.count("alarm: 06:41"), 0);
}

#[tokio::test(start_paused = true)]
async fn a_fourth_one_is_begun_when_there_is_room() {
    let (fourth, fifth) = (Ask { id: "fourth", words: "Dördüncüsü", ..SEARCHES }, Ask { id: "fifth", words: "Beşincisi", ..SEARCHES });
    let script = [(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(SEARCHES)), (seconds(1), Comes::Ask(WRITES)), (seconds(2), Comes::Ask(fourth)), (seconds(2), Comes::Ask(fifth)), (seconds(3), stop("fifth"))];
    let Day { mac, app } = day(Some(true), MOST, &script).await;
    let (_, line) = &app.about("fourth")[0];
    assert_eq!((line["text"].as_str(), line["doing"].as_str()), (Some("Sıraya aldım, birazdan başlıyorum"), Some("waiting")));
    let free = app.end("read").0;
    assert!(free < app.end("search").0 && mac.minds.times("fourth")[0] >= free && mac.minds.times("fourth")[0] < free + ALMOST, "{free:?} {:?}", mac.minds.times("fourth"));
    assert!(app.is("fourth", "answer", FOUND) && app.is("search", "answer", FOUND) && app.is("write", "done", "Yazdım."));
    assert!(mac.minds.times("fifth").is_empty(), "he does not want that one any more");
}

/// It is not at the screen that he wants something there. But the service has its hands full.
#[tokio::test(start_paused = true)]
async fn what_needs_no_screen_waits_for_the_service_and_for_nobody_else() {
    let quiet = Ask { id: "quiet", words: "Sesi kıs", says: &[] };
    let Day { mac, app } = day(Some(true), MOST, &[(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(WRITES)), (seconds(8), Comes::Ask(quiet))]).await;
    let (ended, free) = (app.end("quiet").0, app.end("read").0);
    assert!(app.is("quiet", "done", "Sesi kıstım.") && mac.minds.times("quiet").is_empty() && app.times("quiet", "waiting").len() == 1, "{:#?}", app.about("quiet"));
    // the one that has waited for the screen longer has that now, and this one needs no more than the hands
    assert!((free..free + ALMOST).contains(&ended) && app.end("write").0 > ended, "{ended:?} {free:?}");
    // the one that has the screen after that is a request beside, and is at it while this is done
    let app = day(None, MOST, &[(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(WRITES)), (seconds(14), Comes::Ask(quiet))]).await.app;
    assert!(app.end("quiet").0 < seconds(14) + ALMOST && app.end("write").0 > seconds(20), "{:?} {:?}", app.end("quiet"), app.end("write"));
}

/// Inside the app nobody has these. The phone in the hands of the service has.
#[tokio::test(start_paused = true)]
async fn what_only_a_mac_can_do_is_done_beside_as_well() {
    let battery = Ask { id: "battery", words: "Pil göstergesini oku", says: &[&["hack battery"], &["answer \"Yüzde seksen.\""]] };
    let Day { mac, app } = day(None, MOST, &[(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(battery))]).await;
    assert!(app.is("battery", "answer", "Yüzde seksen.") && mac.minds.heard("battery")[1].contains("80"), "{:#?}", mac.minds.heard("battery"));
}

/// The service is at something that began on an open phone, and that says nothing about the phone now.
#[tokio::test(start_paused = true)]
async fn nothing_is_begun_beside_on_a_phone_that_he_has_locked_since() {
    let Day { mac, app } = day(None, MOST, &[(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Lock), (seconds(2), Comes::Ask(SEARCHES))]).await;
    assert!(app.is("search", "failed", "Telefon kilitli.") && mac.minds.times("search").is_empty() && app.end("search").0 < seconds(2) + ALMOST, "{:#?}", app.about("search"));
}

/// Only he can go on, and from then on it is a job of the service like any other.
#[tokio::test(start_paused = true)]
async fn a_job_that_waits_for_him_is_left_to_the_service() {
    let pays = Ask { id: "pay", words: "Siparişimi tamamla", says: &[&["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "need payment \"Öde\""]] };
    let Day { mut mac, app } = day(None, MOST, &[(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(pays))]).await;
    // he sees its card, and the app hears neither an end nor that it rests
    let (kinds, last) = (app.kinds("pay"), app.about("pay").pop().expect("a line").1);
    assert!(!kinds.contains(&"rests".to_owned()) && last["type"] == "job" && last["job"]["need"]["yes"].is_string(), "{kinds:?} {last}");
    assert!(mac.beside.is_empty());
    let (mut runner, now) = (Runner::default(), freefall::clock::now());
    runner.turns_to("pay");
    assert_eq!(runner.goes_on_with(&mac.book, "", true, now).as_deref(), Some("pay"));
    // the page of a payment stays there for him, for nothing else that was begun before
    assert!(mac.beside.is_free_for("pay") && !mac.beside.is_free_for(""));
    // he has pressed the key of the card
    let about = serde_json::from_value::<Inquiry>(last["job"]["need"].clone()).expect("a card").id();
    assert!(jobs::answer(&mut mac.book, "pay", &about, true, now).expect("written"));
    assert!(mac.beside.sits_down("pay").is_some());
    // and the app, if it asks for it once more, is told by the service
    app.says(FromApp::Task { chat: None, before: Vec::new(), id: "pay".into(), text: pays.words.into(), is_called: true, by_phrase: false, waited_ms: 0, attachment: None });
    assert_eq!(app.kinds("pay"), kinds);
}

/// There is only one mind for a request here, and a job needs one more for its first part. The service takes that up later, so he may not read that it has failed.
#[tokio::test(start_paused = true)]
async fn a_job_for_which_nobody_can_be_asked_is_not_over() {
    let job = Ask { id: "job", words: "Notuma bak, sonra alarm kur", says: &[&["part 1 \"notu oku\" in \"Notlar\"", "part 2 \"06:41 alarmını kur\" in \"Saat\" after 1"]] };
    let Day { mac, app } = day(None, MOST, &[(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(job))]).await;
    assert!(mac.beside.is_empty() && app.about("job").last().is_some_and(|(_, line)| line["type"] == "job" && line["job"]["need"].is_null()), "{:#?}", app.about("job"));
    assert_eq!(app.end("job").1, "");
    assert_eq!(Runner::default().goes_on_with(&mac.book, "", true, freefall::clock::now()).as_deref(), Some("job"));
}

/// Whoever wants something of it then comes to an honest end, and nothing of that is done when it is back.
#[tokio::test(start_paused = true)]
async fn a_phone_that_goes_away_leaves_nobody_hanging() {
    let Day { mac, app } = day(Some(true), MOST, &[(Duration::ZERO, Comes::Ask(READS)), (seconds(1), Comes::Ask(WRITES)), (seconds(2), Comes::Ask(SEARCHES)), (seconds(10), Comes::Phone(false)), (seconds(60), Comes::Phone(true))]).await;
    let free = app.end("read").0;
    assert!(free > seconds(10) && app.is("search", "answer", FOUND), "{:#?}", app.heard);
    assert!(app.is("write", "failed", "bilmiyorum") && app.end("write").0 <= free + seconds(21), "{free:?} {:?}", app.end("write"));
    assert_eq!((mac.order.lock().expect("the list").iter().filter(|who| *who == "write").count(), app.world.count(SENT)), (0, 0));
}

/// The service and a request beside each have the plans in memory, and neither writes an old state of them over what the other has added.
#[tokio::test(start_paused = true)]
async fn nobody_loses_a_plan_of_the_other() {
    let at = |hour| When::Weekly { days: vec![1], at: jiff::civil::time(hour, 0, 0, 0) };
    let own = Ask { id: "own", words: "Her akşam dokuzda notlarımı oku", says: &[&["open \"Notlar\"", "look"], &["schedule \"daily 21:00\" \"notları oku\"", "done \"Planladım.\""]] };
    let Day { mut mac, app } = day(Some(true), MOST, &[(Duration::ZERO, Comes::Ask(own)), (Duration::ZERO, Comes::Ask(PLANS))]).await;
    assert!(app.is("own", "done", "") && app.is("plan", "done", "Planladım."), "{:#?}", app.heard);
    assert_eq!(mac.plans.all().len(), 2);
    mac.plans.add(at(7), "üçüncüsü", "üçüncüsü", freefall::clock::now()).expect("written");
    assert_eq!(Plans::load_from(&mac.folder, &Seal::new(&[7; 32])).expect("read").all().len(), 3);
    std::fs::remove_dir_all(&mac.folder).expect("clean up");
}

/// The second change is made while he already asks for the last one back. That is this one then, and not the one that stood there when he asked.
#[tokio::test(start_paused = true)]
async fn the_home_screen_goes_back_by_one_change() {
    let sorts = |id, lines| Ask { id, words: if id == "one" { "Sohbetleri bir klasöre koy" } else { "Filmleri bir klasöre koy" }, says: lines };
    let one = sorts("one", &[&["icons \"Sohbet\" (\"WhatsApp\" \"Mesajlar\")", "done \"Koydum.\""]]);
    let two = sorts("two", &[&["icons \"Film\" (\"Netflix\" \"YouTube\")", "done \"Koydum.\""]]);
    let back = Ask { id: "back", words: "Ana ekranı geri al", says: &[&["icons back", "done \"Geri aldım.\""]] };
    let lies = async |mac: &mut Mac| {
        let (layout, installed) = mac.hands.home_screen().await.expect("it is there");
        Layout::read(&layout).expect("a home screen").described(&installed)
    };
    let mut once = day(None, MOST, &[(Duration::ZERO, Comes::Ask(one))]).await.mac;
    let Day { mut mac, app } = day(None, MOST, &[(Duration::ZERO, Comes::Ask(one)), (seconds(20), Comes::Ask(two)), (seconds(21), Comes::Ask(back))]).await;
    assert!(app.end("two").0 > seconds(21) && app.is("back", "done", "Geri aldım."), "{:#?}", app.heard);
    assert_eq!(lies(&mut mac).await, lies(&mut once).await);
    // and the first change can still be undone
    assert!(mac.layouts.look_again().is_ok() && mac.layouts.last().is_some());
}

/// He is at a payment, and a place has become free by that. What the app begins then he has said before, so it is no sign that he has gone away from there.
#[test]
fn what_has_stood_in_the_line_of_the_app_does_not_take_his_page() {
    let desk = Arc::new(Desk::default());
    desk.turn().lay_out(Passing::default());
    let mut beside = Beside::new(&desk, (phone::nowhere(), Seal::new(&[7; 32])), |_| unreachable!("nothing is begun"));
    beside.is_heard_by(|_, _| true, Vec::new(), Some(MOST));
    let asks = |waited_ms| Asked::of(&FromApp::Task { chat: None, before: Vec::new(), id: "next".into(), text: "Notlarıma bak".into(), is_called: true, by_phrase: false, waited_ms, attachment: None }).expect("a request");
    beside.sits_down("pay").expect("the screen is free").keeps_the_page("pay", seconds(180));
    assert!(matches!(beside.course_of(&asks(60_000), false), Course::Beside) && !beside.is_free_for(""));
    assert!(matches!(beside.course_of(&asks(0), false), Course::AtHand(_)) && beside.is_free_for(""));
}

/// For an app from before one is done after the other: the service ends the one at hand for the next (`Service::have_it_done`), and begins none beside it.
#[test]
fn an_app_from_before_has_nothing_done_beside() {
    let desk = Arc::new(Desk::default());
    desk.turn().lay_out(Passing::default());
    let mut beside = Beside::new(&desk, (phone::nowhere(), Seal::new(&[7; 32])), |_| unreachable!("nothing is begun"));
    let asked = Asked { id: "1".into(), text: "Notlarıma bak".into(), is_called: true, by_phrase: false, chat: None, before: Vec::new(), said: Instant::now(), attachment: None };
    beside.is_heard_by(|_, _| true, Vec::new(), None);
    assert!(!beside.goes_on_beside());
    let Course::AtHand(at_hand) = beside.course_of(&asked, false) else { panic!("the screen is free") };
    assert!(matches!(beside.course_of(&Asked { id: "2".into(), ..asked.clone() }, false), Course::Later));
    beside.is_heard_by(|_, _| true, Vec::new(), Some(MOST));
    assert!(beside.goes_on_beside() && matches!(beside.course_of(&Asked { id: "2".into(), ..asked.clone() }, false), Course::Beside));
    // what only the service can do waits for it
    assert!(matches!(beside.course_of(&Asked { id: "2".into(), ..asked.clone() }, true), Course::Later));
    drop(at_hand);
    assert!(matches!(beside.course_of(&asked, true), Course::AtHand(_)));
}
