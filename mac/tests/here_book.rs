//! The book that has to last inside the app: the exam for what survives iOS ending the app at every moment of a
//! sending and of an alarm, and for a book that cannot be read. It drives the real `Jobs::load_from` over a
//! temporary folder with a made-up key, and puts the book back into a fresh `carry_out` just as the app would.

#[allow(dead_code, reason = "phone.rs needs the rest of it")]
mod phone;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::companion::{FromApp, ToApp};
use freefall::consent::Inquiry;
use freefall::core::atlas::Atlas;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::core::job::Job;
use freefall::core::ledger::{Entry, State, Step};
use freefall::here::{Line, Minds, Planning, Shelf, Wish, carry_out};
use freefall::jobs::Lasting;
use freefall::ports::Device;
use freefall::seal::Seal;
use freefall::store::{Jobs, Keep, Passing, StoreError};
use phone::request::Voice;
use phone::{Fate, World};
use jiff::ToSpan;
use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

const SENT: &str = "mesaj: Ali: Geliyorum";
const SENDING: &str = "WhatsApp'tan Ali'ye geliyorum yaz";
const SENDING_LINES: &[&str] = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""];
const ALARM: &str = "Sabah yediye alarm kur";
const ALARM_LINES: &[&str] = &["alarm \"06:41\""];

fn apps() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![app("com.spotify.client", "Spotify"), app("net.whatsapp.WhatsApp", "WhatsApp"), app("com.apple.mobiletimer", "Saat"), app("com.apple.mobilenotes", "Notlar")])
}

/// What is asked: a sending through the screen, or an alarm through our own app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Sending,
    Alarm,
}

impl Action {
    fn words(self) -> &'static str {
        match self {
            Self::Sending => SENDING,
            Self::Alarm => ALARM,
        }
    }

    fn lines(self) -> &'static [&'static str] {
        match self {
            Self::Sending => SENDING_LINES,
            Self::Alarm => ALARM_LINES,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Sending => "\"Geliyorum\" (Ali, net.whatsapp.WhatsApp)",
            Self::Alarm => "\"06:41 alarmı\" (Freefall)",
        }
    }

    fn done_text(self) -> &'static str {
        match self {
            Self::Sending => "Yazdım.",
            Self::Alarm => "Kuruldu.",
        }
    }
}

/// When iOS ends the app during the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cut {
    Never,
    /// Nothing has been written to the book yet.
    BeforeBook,
    /// The book has the step, and the phone has not been told.
    AfterBook,
    /// The phone did it, and the app has not said what came of it.
    AfterPress,
    /// The answer came, and the owner has not heard the last line.
    AfterAnswer,
}

/// Where the app dies and what has been seen so far. The watchers share it through the book, the app and the run.
struct Trip {
    cut: Cut,
    is_crashed: AtomicBool,
    signal: watch::Sender<bool>,
}

impl Trip {
    fn new(cut: Cut) -> Arc<Self> {
        let (signal, _) = watch::channel(false);
        Arc::new(Self { cut, is_crashed: AtomicBool::new(false), signal })
    }

    fn is_crashed(&self) -> bool {
        self.is_crashed.load(Ordering::SeqCst)
    }

    fn crash(&self) {
        self.is_crashed.store(true, Ordering::SeqCst);
        self.signal.send_replace(true);
    }

    async fn death(&self) {
        let mut died = self.signal.subscribe();
        let _ = died.wait_for(|is_dead| *is_dead).await;
    }
}

/// The book on the disk, through a window that can stop the app at the moments that belong to the book.
struct Watched<'a> {
    inner: &'a mut dyn Keep,
    trip: Arc<Trip>,
    writes: AtomicUsize,
}

impl Keep for Watched<'_> {
    fn all(&self) -> &[Job] {
        self.inner.all()
    }

    fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
        let write = self.writes.fetch_add(1, Ordering::SeqCst);
        match self.trip.cut {
            Cut::BeforeBook if write == 0 => {
                self.trip.crash();
                Ok(())
            }
            Cut::AfterBook if write == 0 => {
                self.inner.replace(jobs)?;
                self.trip.crash();
                Ok(())
            }
            // The answer came, and the app ended before what it did was written down or the last line went out.
            Cut::AfterAnswer if jobs.iter().any(|job| job.end.is_some()) => {
                self.trip.crash();
                Ok(())
            }
            _ => self.inner.replace(jobs),
        }
    }
}

/// What our app did, and how often, across the app ending and being opened again.
#[derive(Default)]
struct Actions {
    /// Numbers of the orders the app carried out. The same number is one order, however often it arrives.
    orders: Mutex<Vec<String>>,
}

impl Actions {
    fn ordered(&self, id: &str) {
        let mut orders = self.orders.lock().expect("orders");
        if !orders.iter().any(|other| other == id) {
            orders.push(id.to_owned());
        }
    }

    fn alarms(&self) -> usize {
        self.orders.lock().expect("orders").len()
    }
}

/// What goes out to the app and what it does.
#[derive(Debug, Default)]
struct Seen {
    lines: Vec<Value>,
    inquiries: Vec<Inquiry>,
}

fn sent(to: &mpsc::UnboundedSender<FromApp>, line: &Value) {
    let line = serde_json::from_str::<FromApp>(&line.to_string()).expect("a line of the app");
    let _ = to.send(line);
}

/// The app: its hands, its own orders, and the moment it is ended.
async fn attend(world: &World, actions: Arc<Actions>, trip: Arc<Trip>, mut from: mpsc::UnboundedReceiver<ToApp>, to: mpsc::UnboundedSender<FromApp>, again_yes: bool) -> Seen {
    let (mut hands, mut seen) = (world.phone(&Fate::new(&[])), Seen::default());
    loop {
        let message = tokio::select! {
            biased;
            () = trip.death() => return seen,
            message = from.recv() => match message {
                Some(message) => message,
                None => return seen,
            },
        };
        if trip.is_crashed() {
            return seen;
        }
        let line: Value = serde_json::from_str(&serde_json::to_string(&message).expect("written")).expect("read");
        seen.lines.push(line.clone());
        match line["type"].as_str() {
            Some("bridge") => {
                let op: BridgeOp = serde_json::from_value(line["op"].clone()).expect("an operation");
                let before = world.count(SENT);
                let reply = match op {
                    BridgeOp::IsLocked => BridgeReply::Bool { value: false },
                    BridgeOp::Apps => BridgeReply::Apps { apps: hands.apps().await.expect("apps") },
                    op => freefall::alone::perform(&mut hands, op, phone::HOME).await,
                };
                let did_the_action = world.count(SENT) > before;
                if did_the_action && trip.cut == Cut::AfterPress {
                    trip.crash();
                    return seen;
                }
                sent(&to, &json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
            }
            Some("ask") => {
                let inquiry: Inquiry = serde_json::from_value(line).expect("a question");
                let is_given = if inquiry.yes == "Yine de yap" { again_yes } else { true };
                sent(&to, &json!({ "type": "consent", "about": inquiry.id(), "is_given": is_given }));
                seen.inquiries.push(inquiry);
            }
            Some("order") => {
                let id = line["id"].as_str().unwrap_or_default().to_owned();
                actions.ordered(&id);
                if trip.cut == Cut::AfterPress {
                    trip.crash();
                    return seen;
                }
                sent(&to, &json!({ "type": "did", "id": line["id"], "is_done": true, "text": "Kuruldu." }));
            }
            _ => {}
        }
    }
}

/// How the app ended the first time, and what the owner heard when the same request came again.
#[derive(Debug)]
struct Exam {
    first_was_cut: bool,
    actions_total: usize,
    end_kind: String,
    end_text: String,
    /// Nothing was done during the first try, and nothing was done when it came again, so the owner has to say it again.
    repeat_without_doing: bool,
    /// What the app was asked when it came again.
    inquiries: Vec<Inquiry>,
}

/// One request, then the app ends at `cut`, then the book is read again from the folder and the same words come again,
/// with `next_id` either the same id or a new one.
async fn replay(action: Action, cut: Cut, next_id: &str, again_yes: bool) -> Exam {
    let folder = temp_folder();
    let seal = Seal::new(&[7; 32]);
    let world = World::new();
    let actions = Arc::new(Actions::default());

    let first = {
        let mut book = Jobs::load_from(&folder, &seal).expect("a new book");
        let mut mind = Voice::new(action.lines());
        let trip = Trip::new(cut);
        let request = Wish { id: "a1", words: action.words(), is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
        run(&world, actions.clone(), &request, &mut mind, &mut book, Lasting::Kept, trip, true).await
    };
    let done_at_first = match action {
        Action::Sending => world.count(SENT),
        Action::Alarm => actions.alarms(),
    };
    let first_was_cut = first.is_none();

    // The book is read again from the folder, with the same made-up key.
    let mut book = Jobs::load_from(&folder, &seal).expect("the lasting book opens again");
    let mut mind = Voice::new(action.lines());
    let request = Wish { id: next_id, words: action.words(), is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let last = run(&world, actions.clone(), &request, &mut mind, &mut book, Lasting::Kept, Trip::new(Cut::Never), again_yes).await.expect("the last line");
    let (end_kind, end_text, inquiries) = last;

    let actions_total = match action {
        Action::Sending => world.count(SENT),
        Action::Alarm => actions.alarms(),
    };
    let repeat_without_doing = done_at_first == 0 && actions_total == 0 && end_kind != "done";
    drop(std::fs::remove_dir_all(&folder));
    Exam { first_was_cut, actions_total, end_kind, end_text, repeat_without_doing, inquiries }
}

/// Drives one request until the app ends or the last line comes. `None` means the app ended before the last line.
#[allow(clippy::too_many_arguments)]
async fn run(world: &World, actions: Arc<Actions>, wish: &Wish<'_>, mind: &mut Voice, book: &mut dyn Keep, lasting: Lasting, trip: Arc<Trip>, again_yes: bool) -> Option<(String, String, Vec<Inquiry>)> {
    let (tell, from) = mpsc::unbounded_channel();
    let (to, mut incoming) = mpsc::unbounded_channel();
    let start = Instant::now();
    let clock = || start.elapsed();
    let (last, seen) = {
        let mut watched = Watched { inner: book, trip: trip.clone(), writes: AtomicUsize::new(0) };
        let work = async {
            let outgoing = tell;
            let mut first = Some(mind);
            let mut maker = || first.take();
            let minds = Minds::alone(&mut maker);
            carry_out(wish, Mode::Smart, &apps(), minds, Shelf { jobs: &mut watched, lasting, planning: Planning::default(), layouts: None, habits: &[], facts: &[], ways: &[], atlas: &Atlas::default(), memory: None }, Line { incoming: &mut incoming, outgoing: &outgoing, turns: &phone::alone() }, &clock).await.last
        };
        let app = attend(world, actions, trip.clone(), from, to, again_yes);
        tokio::pin!(work);
        let this_run = async {
            tokio::select! {
                biased;
                () = trip.death() => None,
                last = &mut work => Some(last),
            }
        };
        // The app hears nothing more when this is over.
        tokio::join!(this_run, app)
    };
    if trip.is_crashed() {
        return None;
    }
    let last = last.expect("a last line when the app did not end");
    let last: Value = serde_json::from_str(&serde_json::to_string(&last).expect("written")).expect("read");
    let is_last = |line: &Value| ["done", "answer", "failed"].contains(&line["type"].as_str().unwrap_or_default());
    assert!(is_last(&last) && !seen.lines.iter().any(is_last), "exactly one last line: {last}, {:?}", seen.lines);
    Some((last["type"].as_str().unwrap_or_default().into(), last["text"].as_str().unwrap_or_default().into(), seen.inquiries))
}

fn temp_folder() -> PathBuf {
    let path = std::env::temp_dir().join(format!("freefall-book-{:016x}", rand::random::<u64>()));
    std::fs::create_dir_all(&path).expect("a folder");
    path
}

async fn check(action: Action, cut: Cut, next_id: &str) -> Exam {
    let exam = replay(action, cut, next_id, true).await;
    let what = format!("{action:?}, {cut:?}, next id {next_id:?}");
    assert!(exam.first_was_cut, "{what}: the app was not ended at the chosen moment");
    assert!(exam.actions_total <= 1, "{what}: the irreversible action was done {} times, last {:?}: {exam:?}", exam.actions_total, exam.end_text);
    if exam.end_kind == "done" {
        assert_eq!(exam.actions_total, 1, "{what}: the owner was told it was done when it was not certain: {exam:?}");
    }
    exam
}

/// The same words with a new id after an open step: without his yes nothing is done, with his yes it is done once more.
async fn turned(action: Action, cut: Cut) {
    for (again_yes, actions, kind) in [(false, 1, "failed"), (true, 2, "done")] {
        let exam = replay(action, cut, "b2", again_yes).await;
        let what = format!("{action:?}, {cut:?}, again yes {again_yes}");
        assert!(exam.first_was_cut, "{what}: the app was not ended at the chosen moment");
        let asked: Vec<&Inquiry> = exam.inquiries.iter().filter(|inquiry| inquiry.yes == "Yine de yap").collect();
        assert_eq!(asked.len(), 1, "{what}: the owner must be asked once: {:?}", exam.inquiries);
        assert_eq!(asked[0].question, "Bunu daha önce yapmış olabilirim. Yine de yapayım mı?", "{what}");
        assert_eq!(asked[0].content, action.title(), "{what}: the old step is named");
        assert_eq!(exam.actions_total, actions, "{what}: {exam:?}");
        assert_eq!(exam.end_kind, kind, "{what}: {exam:?}");
        if again_yes {
            assert_eq!(exam.end_text, action.done_text(), "{what}: told as done");
        } else {
            assert!(exam.end_text.contains("bir daha yapmadım") && exam.end_text.contains(action.title()), "{what}: one honest line: {exam:?}");
        }
    }
}

// A sending: the four moments, with the same id and with a new id and the same words.

#[tokio::test(start_paused = true)]
async fn sending_before_the_book_is_written() {
    check(Action::Sending, Cut::BeforeBook, "a1").await;
}

#[tokio::test(start_paused = true)]
async fn sending_before_the_book_is_written_with_a_new_id() {
    check(Action::Sending, Cut::BeforeBook, "b2").await;
}

#[tokio::test(start_paused = true)]
async fn sending_after_the_book_is_written_before_the_press() {
    check(Action::Sending, Cut::AfterBook, "a1").await;
}

#[tokio::test(start_paused = true)]
async fn sending_after_the_book_is_written_before_the_press_with_a_new_id() {
    check(Action::Sending, Cut::AfterBook, "b2").await;
}

#[tokio::test(start_paused = true)]
async fn sending_after_the_press_before_the_answer() {
    check(Action::Sending, Cut::AfterPress, "a1").await;
}

#[tokio::test(start_paused = true)]
async fn sending_after_the_press_before_the_answer_with_a_new_id() {
    turned(Action::Sending, Cut::AfterPress).await;
}

#[tokio::test(start_paused = true)]
async fn sending_after_the_answer_before_the_last_line() {
    check(Action::Sending, Cut::AfterAnswer, "a1").await;
}

#[tokio::test(start_paused = true)]
async fn sending_after_the_answer_before_the_last_line_with_a_new_id() {
    turned(Action::Sending, Cut::AfterAnswer).await;
}

// An alarm: the four moments, with the same id and with a new id and the same words.

#[tokio::test(start_paused = true)]
async fn alarm_before_the_book_is_written() {
    check(Action::Alarm, Cut::BeforeBook, "a1").await;
}

#[tokio::test(start_paused = true)]
async fn alarm_before_the_book_is_written_with_a_new_id() {
    check(Action::Alarm, Cut::BeforeBook, "b2").await;
}

#[tokio::test(start_paused = true)]
async fn alarm_after_the_book_is_written_before_the_press() {
    check(Action::Alarm, Cut::AfterBook, "a1").await;
}

#[tokio::test(start_paused = true)]
async fn alarm_after_the_book_is_written_before_the_press_with_a_new_id() {
    check(Action::Alarm, Cut::AfterBook, "b2").await;
}

#[tokio::test(start_paused = true)]
async fn alarm_after_the_press_before_the_answer() {
    check(Action::Alarm, Cut::AfterPress, "a1").await;
}

#[tokio::test(start_paused = true)]
async fn alarm_after_the_press_before_the_answer_with_a_new_id() {
    turned(Action::Alarm, Cut::AfterPress).await;
}

#[tokio::test(start_paused = true)]
async fn alarm_after_the_answer_before_the_last_line() {
    check(Action::Alarm, Cut::AfterAnswer, "a1").await;
}

#[tokio::test(start_paused = true)]
async fn alarm_after_the_answer_before_the_last_line_with_a_new_id() {
    turned(Action::Alarm, Cut::AfterAnswer).await;
}

/// Told apart and counted: the owner only has to say the same thing again when nothing was done and the book could not
/// tell him that nothing was done. A request that never reached the book is done on the second try.
#[tokio::test(start_paused = true)]
async fn the_owner_does_not_repeat_what_never_reached_the_book() {
    for action in [Action::Sending, Action::Alarm] {
        for next_id in ["a1", "b2"] {
            let exam = check(action, Cut::BeforeBook, next_id).await;
            assert!(!exam.repeat_without_doing, "{action:?}, {next_id:?}: nothing was done, yet the owner had to say it again: {exam:?}");
        }
    }
}

/// Counts how often the owner has to say the same thing again although nothing was done, for the whole exam.
#[tokio::test(start_paused = true)]
async fn the_owner_repeats_only_after_the_book_was_written_and_nothing_was_pressed() {
    let mut repeats = Vec::new();
    for action in [Action::Sending, Action::Alarm] {
        for cut in [Cut::BeforeBook, Cut::AfterBook, Cut::AfterPress, Cut::AfterAnswer] {
            for next_id in ["a1", "b2"] {
                let exam = replay(action, cut, next_id, true).await;
                assert!(exam.first_was_cut, "{action:?}, {cut:?}, {next_id:?}: the app was not ended at the chosen moment");
                if exam.repeat_without_doing {
                    repeats.push(format!("{action:?}, {cut:?}, {next_id:?}"));
                }
            }
        }
    }
    // Only the written-but-not-pressed book can leave the owner with a refusal although nothing happened.
    for repeat in &repeats {
        assert!(repeat.contains("AfterBook"), "the owner repeated a request although nothing was done elsewhere: {repeats:?}");
    }
}

// A book that cannot be read or written.

/// Where the app ends up when it cannot open its book: the same request, with a book that does not claim to last.
async fn without_a_book(world: &World, actions: Arc<Actions>, action: Action) -> (usize, String, String) {
    let mut book = Passing::default();
    let mut mind = Voice::new(action.lines());
    let wish = Wish { id: "a1", words: action.words(), is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let (kind, text, _) = run(world, actions.clone(), &wish, &mut mind, &mut book, Lasting::Lost, Trip::new(Cut::Never), true).await.expect("one honest line");
    let total = match action {
        Action::Sending => world.count(SENT),
        Action::Alarm => actions.alarms(),
    };
    (total, kind, text)
}

fn sealed_jobs(folder: &Path, seal: &Seal, content: &[u8]) {
    let sealed = seal.close("jobs", content).expect("sealed");
    std::fs::write(folder.join("jobs.sealed"), sealed).expect("written");
}

#[tokio::test(start_paused = true)]
async fn a_book_with_another_key_is_refused_and_nothing_irreversible_is_done() {
    let folder = temp_folder();
    let key = Seal::new(&[7; 32]);
    let other = Seal::new(&[8; 32]);
    sealed_jobs(&folder, &key, b"[]");
    let loaded = Jobs::load_from(&folder, &other);
    assert!(matches!(loaded, Err(StoreError::Sealed { .. })), "the wrong key must not open the book");
    for action in [Action::Sending, Action::Alarm] {
        let world = World::new();
        let actions = Arc::new(Actions::default());
        let (total, kind, text) = without_a_book(&world, actions, action).await;
        assert_eq!(total, 0, "{action:?}: nothing irreversible may be done with a book that cannot be opened");
        assert!(kind == "failed" && !text.trim().is_empty() && !text.contains('\n'), "{action:?}: expected one honest sentence: {kind} {text:?}");
    }
    drop(std::fs::remove_dir_all(&folder));
}

#[tokio::test(start_paused = true)]
async fn a_half_book_is_refused_and_nothing_irreversible_is_done() {
    let folder = temp_folder();
    let key = Seal::new(&[7; 32]);
    let whole = key.close("jobs", b"[]").expect("sealed");
    let half = &whole[..whole.len() / 2];
    std::fs::write(folder.join("jobs.sealed"), half).expect("written");
    let loaded = Jobs::load_from(&folder, &key);
    assert!(matches!(loaded, Err(StoreError::Sealed { .. }) | Err(StoreError::Damaged { .. })), "a half file must not open as a whole book");
    for action in [Action::Sending, Action::Alarm] {
        let world = World::new();
        let actions = Arc::new(Actions::default());
        let (total, kind, text) = without_a_book(&world, actions, action).await;
        assert_eq!(total, 0, "{action:?}: nothing irreversible may be done with a half book");
        assert!(kind == "failed" && !text.trim().is_empty() && !text.contains('\n'), "{action:?}: expected one honest sentence: {kind} {text:?}");
    }
    drop(std::fs::remove_dir_all(&folder));
}

#[tokio::test(start_paused = true)]
async fn a_folder_that_cannot_be_written_stops_both_actions_with_one_honest_sentence() {
    for action in [Action::Sending, Action::Alarm] {
        let folder = temp_folder();
        // The book opens empty, but the fresh file it writes first cannot be made.
        std::fs::create_dir_all(folder.join("jobs.new")).expect("a folder in place of the file");
        let key = Seal::new(&[7; 32]);
        let mut book = Jobs::load_from(&folder, &key).expect("an empty book opens");
        let world = World::new();
        let actions = Arc::new(Actions::default());
        let mut mind = Voice::new(action.lines());
        let wish = Wish { id: "a1", words: action.words(), is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
        let (kind, text, _) = run(&world, actions.clone(), &wish, &mut mind, &mut book, Lasting::Kept, Trip::new(Cut::Never), true).await.expect("one honest line");
        let total = match action {
            Action::Sending => world.count(SENT),
            Action::Alarm => actions.alarms(),
        };
        assert_eq!(total, 0, "{action:?}: nothing irreversible may be done when the book cannot be written");
        assert!(kind == "failed" && !text.trim().is_empty() && !text.contains('\n'), "{action:?}: expected one honest sentence: {kind} {text:?}");
        drop(std::fs::remove_dir_all(&folder));
    }
}

// An old or harmless request, and a lost book.

fn entry(kind: &str, app: &str, about: &str, content: &str, is_final: bool, state: State) -> Entry {
    Entry {
        key: "k1".into(),
        step: Step { part: None, kind: kind.into(), app: app.into(), about: about.into(), content: content.into(), is_final, order: None },
        state,
        at: jiff::Zoned::now().datetime(),
        was_there: false,
        listed_on: String::new(),
        after: Vec::new(),
    }
}

fn left_open(words: &str, ledger: Vec<Entry>, since: jiff::civil::DateTime) -> Job {
    let mut job = Job::new("a1", words, false, Vec::new(), since);
    job.ledger = ledger;
    job
}

fn irreversible(action: Action) -> Entry {
    match action {
        Action::Sending => entry("sending", "net.whatsapp.WhatsApp", "Ali", "Geliyorum", true, State::Pressed),
        Action::Alarm => entry("order", "Freefall", "", "06:41 alarmı", true, State::Pressed),
    }
}

#[tokio::test(start_paused = true)]
async fn what_he_looked_at_before_the_question_is_not_what_he_looks_at_after_it() {
    let world = World::new();
    let mut book = Passing::default();
    book.replace(vec![left_open(SENDING, vec![irreversible(Action::Sending)], jiff::Zoned::now().datetime())]).expect("written");
    let mut mind = Voice::new(SENDING_LINES);
    let screen = freefall::core::screen::Screen { app: "Eski Sayfa".into(), bundle_id: "com.example.old".into(), ..Default::default() };
    let seen = freefall::here::speaking::Seen { reply: BridgeReply::Screen { screen, secrets: Vec::new(), is_still: true }, age: Duration::from_millis(300) };
    let wish = Wish { id: "b2", words: SENDING, is_called: true, by_phrase: false, seen: Some(seen), before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let (kind, text, inquiries) = run(&world, Arc::new(Actions::default()), &wish, &mut mind, &mut book, Lasting::Kept, Trip::new(Cut::Never), true).await.expect("a last line");
    assert!(inquiries.iter().any(|inquiry| inquiry.yes == "Yine de yap"), "{inquiries:?}");
    assert!(kind == "done" && !mind.asked[0].contains("Eski Sayfa"), "{kind} {text}: {}", mind.asked[0]);
}

#[tokio::test(start_paused = true)]
async fn an_unfinished_request_older_than_an_hour_is_not_asked_about() {
    let world = World::new();
    let actions = Arc::new(Actions::default());
    let old = left_open(SENDING, vec![irreversible(Action::Sending)], jiff::Zoned::now().datetime() - 2.hours());
    let mut book = Passing::default();
    book.replace(vec![old]).expect("written");
    let mut mind = Voice::new(SENDING_LINES);
    let wish = Wish { id: "b2", words: SENDING, is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let (kind, text, inquiries) = run(&world, actions.clone(), &wish, &mut mind, &mut book, Lasting::Kept, Trip::new(Cut::Never), false).await.expect("a last line");
    assert!(inquiries.iter().all(|inquiry| inquiry.yes != "Yine de yap"), "an old request must not be asked about: {inquiries:?}");
    assert_eq!((kind.as_str(), world.count(SENT)), ("done", 1), "it is done like any other request: {text:?}");
}

#[tokio::test(start_paused = true)]
async fn an_unfinished_request_with_nothing_irreversible_is_not_asked_about() {
    for ledger in [Vec::new(), vec![entry("writing", "Notlar", "Yeni Not", "süt", false, State::Pressed)]] {
        let world = World::new();
        let actions = Arc::new(Actions::default());
        let old = left_open(SENDING, ledger.clone(), jiff::Zoned::now().datetime());
        let mut book = Passing::default();
        book.replace(vec![old]).expect("written");
        let mut mind = Voice::new(SENDING_LINES);
        let wish = Wish { id: "b2", words: SENDING, is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
        let (kind, text, inquiries) = run(&world, actions.clone(), &wish, &mut mind, &mut book, Lasting::Kept, Trip::new(Cut::Never), false).await.expect("a last line");
        assert!(inquiries.iter().all(|inquiry| inquiry.yes != "Yine de yap"), "nothing irreversible stands: {ledger:?}, {inquiries:?}");
        assert_eq!((kind.as_str(), world.count(SENT)), ("done", 1), "{ledger:?}: it is done like any other request: {text:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_lost_book_behaves_as_before() {
    for action in [Action::Sending, Action::Alarm] {
        let world = World::new();
        let actions = Arc::new(Actions::default());
        let old = left_open(action.words(), vec![irreversible(action)], jiff::Zoned::now().datetime());
        let mut book = Passing::default();
        book.replace(vec![old]).expect("written");
        let mut mind = Voice::new(action.lines());
        let wish = Wish { id: "b2", words: action.words(), is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
        let (kind, text, inquiries) = run(&world, actions.clone(), &wish, &mut mind, &mut book, Lasting::Lost, Trip::new(Cut::Never), true).await.expect("a last line");
        assert!(inquiries.iter().all(|inquiry| inquiry.yes != "Yine de yap"), "{action:?}: the lost book asks nothing: {inquiries:?}");
        let total = match action {
            Action::Sending => world.count(SENT),
            Action::Alarm => actions.alarms(),
        };
        assert_eq!(total, 0, "{action:?}: nothing irreversible may be done with a lost book");
        assert!(kind == "failed" && !text.trim().is_empty() && !text.contains('\n'), "{action:?}: expected one honest sentence: {kind} {text:?}");
    }
}

/// He is asked about the old request, and then the app is gone or he says no. When the same line comes again nothing is known of his answer, so
/// it may not be done without one.
#[tokio::test(start_paused = true)]
async fn a_question_that_was_not_answered_with_yes_is_asked_again() {
    for action in [Action::Sending, Action::Alarm] {
        let world = World::new();
        let actions = Arc::new(Actions::default());
        let mut book = Passing::default();
        book.replace(vec![left_open(action.words(), vec![irreversible(action)], jiff::Zoned::now().datetime())]).expect("written");
        let wish = Wish { id: "b2", words: action.words(), is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
        for round in 0..2 {
            let mut mind = Voice::new(action.lines());
            let (kind, text, inquiries) = run(&world, actions.clone(), &wish, &mut mind, &mut book, Lasting::Kept, Trip::new(Cut::Never), false).await.expect("a last line");
            assert_eq!(inquiries.iter().filter(|inquiry| inquiry.yes == "Yine de yap").count(), 1, "{action:?}, round {round}: he is asked, {kind} {text}");
        }
        assert_eq!(world.count(SENT) + actions.alarms(), 0, "{action:?}: he never said yes");
    }
}

#[test]
fn chat_words_on_a_resting_card_survive_a_restart_without_granting_a_yes() {
    use freefall::core::job::Gate;
    use freefall::jobs;

    let folder = temp_folder();
    let seal = Seal::new(&[7; 32]);
    let now = freefall::clock::now();
    let card = Inquiry { question: "Göndereyim mi?".into(), place: "Mesajlar".into(), content: "Deneme".into(), yes: "Gönder".into(), vault: None };
    let mut book = Jobs::load_from(&folder, &seal).expect("a new book");
    jobs::save(&mut book, Job::of_one("a1", SENDING, false, Gate::answer(card.clone(), now), &[], now)).expect("parked");
    jobs::answer_in_words(&mut book, "a1", &card.id(), "taslak olarak bırak", None, now).expect("answered");
    let check = |book: &Jobs| {
        let job = jobs::find(book, "a1").expect("still there");
        assert!(job.gate(1).is_none() && job.part(1).is_some_and(|part| part.answer.is_none() && part.takes_his_key));
        assert!(job.words.contains("taslak olarak bırak"));
        assert!(job.brief(1).contains("Göndereyim mi?") && job.brief(1).contains("taslak olarak bırak"));
    };
    check(&book);
    drop(book);
    check(&Jobs::load_from(&folder, &seal).expect("a fresh start"));
    std::fs::remove_dir_all(folder).expect("clean up");
}

/// Whether he still wants what was left he may answer in words, too. They go along, and only a plain no ends it.
#[test]
fn chat_words_on_the_card_that_asks_whether_to_go_on() {
    use freefall::jobs;

    let now = freefall::clock::now();
    let left = Job::broken("a1", SENDING, "Mesajlar", "", Default::default(), Vec::new(), now);
    let about = left.renewal().id();
    for (said, goes_on) in [("evet ama göndermeden önce göster", true), ("vazgeçtim", false)] {
        let mut book = Passing::default();
        jobs::save(&mut book, left.clone()).expect("left");
        assert!(jobs::answer_in_words(&mut book, "a1", &about, said, None, now).expect("answered"));
        let after = jobs::find(&book, "a1").filter(|job| job.end.is_none()).map(|job| (job.words.ends_with(said), job.was_asked(SENDING), job.part(1).is_some_and(|part| part.answer.is_none())));
        assert_eq!(after, goes_on.then_some((true, true, true)), "{said}");
        // and between two parts he may say more, as long as it goes on
        assert_eq!(jobs::hear_more(&mut book, "a1", "kısa tut").expect("heard"), goes_on, "{said}");
        assert!(jobs::find(&book, "a1").filter(|job| job.end.is_none()).is_none_or(|job| job.words.ends_with("\nkısa tut") && job.was_asked(SENDING)));
    }
}
