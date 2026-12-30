//! An account number that nobody may read is put where it belongs: on the phone made of a browser (`tests/browser`), with the agent on one side of
//! the bridge and the phone on the other, as with the app. Skipped, with a word, where there is no Node with Playwright and a browser:
//! NODE_PATH=$(npm root -g) cargo test --test numbers -- --nocapture

#[allow(dead_code, reason = "the phone without a model has more of it")]
mod browser;
#[allow(dead_code, reason = "the jobs need more of it")]
mod phone;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use browser::{BrowserPhone, Net};
use freefall::agent::{Agent, Start, Task};
use freefall::alone;
use freefall::brain::BrainError;
use freefall::bridge::{BridgeDevice, BridgeOp, BridgeReply, BridgeSender};
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::core::inquiry::Inquiry;
use freefall::core::numbers::Numbers;
use freefall::core::screen::HOME_SCREEN;
use freefall::jobs::Book;
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Keep, Layouts, Passing, Plans};
use tokio::sync::{mpsc, watch};

/// Pieces of the two numbers that no mask shows, long enough that no handle or id has them by chance.
const PIECES: [&str; 11] = ["ZZ21", "1357 9246", "13579246", "8013 5792", "80135792", "92468013", "ZZ57", "8642 1111", "86421111", "2222 3333", "22223333"];

struct Scripted {
    /// The lines for the first message. After that it only says that it is done.
    lines: Vec<&'static str>,
    asked: Vec<String>,
    coming: Vec<&'static str>,
}

impl Mind for Scripted {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.asked.push(message.to_owned());
        assert!(self.asked.len() < 30, "it goes round in circles:\n{}", self.asked.join("\n---\n"));
        let lines = if self.asked.len() == 1 { std::mem::take(&mut self.lines) } else { vec![r#"done "Done.""#] };
        self.coming = lines.into_iter().rev().collect();
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        Ok(self.coming.pop().map(str::to_owned))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum App {
    New,
    /// One from before, which tells no numbers with its screens.
    Old,
}

#[derive(Clone, Copy)]
enum Asker {
    Owner,
    AnotherProgram,
}

struct Case {
    folder: PathBuf,
    start: &'static str,
    lines: Vec<&'static str>,
    answer: Option<bool>,
    /// So long he takes to read a card.
    thinks: Duration,
    app: App,
    asker: Asker,
    mode: Mode,
    /// A second run after the first, on the page where that one ended: under the same number it is a later part of the same job.
    later: Option<(&'static str, Vec<&'static str>)>,
}

fn case(start: &'static str, lines: &[&'static str]) -> Case {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/browser/numbers");
    Case { folder, start, lines: lines.to_vec(), answer: None, thinks: Duration::ZERO, app: App::New, asker: Asker::Owner, mode: Mode::Full, later: None }
}

struct Went {
    /// What the model was told after each thing it wrote.
    told: String,
    cards: Vec<Inquiry>,
    /// Everything that went between the two ends.
    wire: String,
    /// What was written down or heard besides: events, the book, the plans and the log.
    kept: String,
    /// The handles with which the phone was asked to write a whole number, once for each time.
    written: usize,
    receipt: String,
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `None` where there is no browser.
async fn run(case: Case) -> Option<Went> {
    let mut browser = match BrowserPhone::open_at(&case.folder, case.start, Net::Home).await {
        Ok(phone) => phone,
        Err(why) => {
            println!("skipped, there is no browser: {why}");
            return None;
        }
    };
    let log = Log::default();
    let writer = log.clone();
    let _log = tracing::subscriber::set_default(tracing_subscriber::fmt().with_writer(move || writer.clone()).finish());
    let (sender, mut pump) = BridgeSender::new();
    let mut device = BridgeDevice::new(sender);
    let (catalog, seal) = (phone::catalog(), Seal::new(&[7; 32]));
    let (mut plans, mut layouts) = (Plans::load_from(&phone::nowhere(), &seal).expect("no plans"), Layouts::load_from(&phone::nowhere(), &seal).expect("nothing kept"));
    let (mut jobs, mut numbers, mut wire, mut written) = (Passing::default(), Numbers::default(), String::new(), 0);
    let events = Mutex::new(String::new());
    let notify = |event| events.lock().unwrap_or_else(PoisonError::into_inner).push_str(&format!("{event:?}\n"));
    let (mut cards, mut told, mut reports) = (Vec::new(), Vec::new(), String::new());
    let words = "Pay the rent.";
    for (id, lines) in std::iter::once(("a1", case.lines)).chain(case.later) {
        let mut mind = Scripted { lines, asked: Vec::new(), coming: Vec::new() };
        let (_stop, stopped) = watch::channel(false);
        let (owner, mut questions) = mpsc::unbounded_channel();
        let book = match case.asker {
            Asker::Owner => Book::new(&mut jobs, id, words, None),
            Asker::AnotherProgram => Book::for_another(&mut jobs, id),
        };
        let task = Task {
            request: words, words, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), numbers: &mut numbers, told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(),
            limits: Limits { may_change: true, apps: None }, consent: Consent { mode: case.mode, judge: None::<&mut Judge<Scripted>>, owner: Some(owner) }, book, hands: None, web: None, vault: &[], stopped,
        };
        let phone_side = async {
            loop {
                let (id, op) = pump.next().await;
                wire.push_str(&serde_json::to_string(&op).expect("written"));
                written += usize::from(matches!(op, BridgeOp::TypeNumbers { .. }));
                let mut reply = alone::perform(&mut browser, op, HOME_SCREEN).await;
                if case.app == App::Old
                    && let BridgeReply::Screen { screen, .. } | BridgeReply::Acted { screen: Some(screen), .. } = &mut reply
                {
                    screen.numbers.clear();
                }
                wire.push_str(&serde_json::to_string(&reply).expect("written"));
                pump.answer(id, reply);
            }
        };
        let owner_side = async {
            while let Some((card, reply)) = questions.recv().await {
                cards.push(card);
                tokio::time::sleep(case.thinks).await;
                if let Some(answer) = case.answer {
                    let _ = reply.send(answer);
                }
            }
            std::future::pending::<()>().await;
        };
        let work = Agent::run(&mut device, &mut mind, &catalog, task, Start::Blank, &notify);
        let report = tokio::select! {
            report = tokio::time::timeout(Duration::from_secs(120), work) => report.expect("it ends").expect("a report"),
            () = phone_side => unreachable!(),
            () = owner_side => unreachable!(),
        };
        reports.push_str(&format!("{report:?}\n"));
        told.append(&mut mind.asked);
    }
    let receipt = browser.receipt().await.expect("a receipt");
    let logged = String::from_utf8_lossy(&log.0.lock().unwrap_or_else(PoisonError::into_inner)).into_owned();
    let kept = format!("{}\n{}\n{}\n{reports}\n{logged}", events.into_inner().unwrap_or_else(PoisonError::into_inner), serde_json::to_string(jobs.all()).expect("written"), serde_json::to_string(plans.all()).expect("written"));
    Some(Went { told: told.join("\n---\n"), cards, wire, kept, written, receipt })
}

fn holds_the_number(went: &Went) -> bool {
    went.told.contains("The field holds 24 characters")
}

fn holds_nothing(went: &Went) -> bool {
    went.written == 0 && !went.told.contains("The field holds")
}

fn says_nothing_of_the_numbers(went: &Went) {
    let cards = serde_json::to_string(&went.cards).expect("written");
    for (what, text) in [("the model", &went.told), ("the line", &went.wire), ("what is kept", &went.kept), ("a card", &cards)] {
        for piece in PIECES {
            assert!(!text.contains(piece), "{piece} came to {what}: {text}");
        }
    }
}

const TYPE: &str = r#"type "IBAN" "ZZ…4680""#;

#[tokio::test]
async fn where_it_was_read_it_is_written_without_a_question() {
    let Some(went) = run(case("bank.html", &[TYPE, "look"])).await else { return };
    assert!(went.cards.is_empty(), "{:?}", went.cards);
    assert!(holds_the_number(&went), "{}", went.told);
    assert_eq!(went.written, 1);
    says_nothing_of_the_numbers(&went);
}

#[tokio::test]
async fn another_site_gets_nothing_without_his_yes() {
    let lines = [r#"tap "Another site""#, r#"expect "deposit""#, TYPE, "look"];
    for (answer, mode) in [(None, Mode::Full), (Some(false), Mode::Full), (None, Mode::Ask)] {
        let Some(went) = run(Case { answer, mode, ..case("bank.html", &lines) }).await else { return };
        assert_eq!(went.cards.len(), 1, "{mode:?} {}", went.told);
        assert!(holds_nothing(&went), "{}", went.told);
        says_nothing_of_the_numbers(&went);
    }
    let Some(went) = run(Case { answer: Some(true), ..case("bank.html", &lines) }).await else { return };
    let card = &went.cards[0];
    assert!(card.content.contains("ZZ…4680") && card.content.contains("localhost") && card.content.contains("127.0.0.1"), "{card:?}");
    assert!(holds_the_number(&went), "{}", went.told);
    says_nothing_of_the_numbers(&went);
}

#[tokio::test]
async fn a_text_with_more_than_the_number_in_it_is_asked_even_where_it_was_read() {
    let Some(went) = run(case("bank.html", &[r#"type "IBAN" "Rent to ZZ…4680""#, "look"])).await else { return };
    assert!(went.cards.len() == 1 && holds_nothing(&went), "{:?}\n{}", went.cards, went.told);
}

#[tokio::test]
async fn what_can_be_sent_from_there_is_asked_even_where_it_was_read() {
    let Some(went) = run(case("chat.html", &[r#"type "Message" "ZZ…4680""#, "look"])).await else { return };
    assert!(went.cards.len() == 1 && holds_nothing(&went), "{:?}\n{}", went.cards, went.told);
}

#[tokio::test]
async fn a_page_that_moves_on_while_he_reads_the_card_gets_nothing() {
    let slow = Case { answer: Some(true), thinks: Duration::from_secs(4), ..case("leaves.html", &[r#"type "IBAN" "Rent ZZ…4680""#, "look"]) };
    let Some(went) = run(slow).await else { return };
    assert!(holds_nothing(&went) && went.told.contains("the page changed while the owner was asked"), "{}", went.told);
    says_nothing_of_the_numbers(&went);
}

#[tokio::test]
async fn another_program_gets_no_number_without_his_yes() {
    let Some(went) = run(Case { asker: Asker::AnotherProgram, ..case("bank.html", &[TYPE, "look"]) }).await else { return };
    assert!(went.cards.len() == 1 && holds_nothing(&went), "{:?}\n{}", went.cards, went.told);
}

#[tokio::test]
async fn masks_of_cards_codes_and_keys_go_nowhere() {
    for line in [r#"type "IBAN" "…4242""#, r#"type "IBAN" "••••""#, r#"set "IBAN" "…4242""#, r#"find "Safari" "ZZ…4680""#, r#"open "Mesajlar" at "sms:1&body=ZZ%E2%80%A64680""#] {
        let Some(went) = run(Case { answer: Some(true), ..case("bank.html", &[line, "look"]) }).await else { return };
        assert!(holds_nothing(&went), "{line}: {}", went.told);
        assert!(!went.wire.contains("TypeText") && !went.wire.contains(r#""op":"type_text""#) && !went.wire.contains(r#""op":"go_to""#) && !went.wire.contains(r#""op":"open""#), "{line}: {}", went.wire);
        assert!(went.told.contains("nothing was"), "{line}: {}", went.told);
    }
}

#[tokio::test]
async fn it_has_to_be_certain_which_number_is_meant() {
    let Some(went) = run(Case { answer: Some(true), ..case("two.html", &[TYPE, "look"]) }).await else { return };
    assert!(holds_nothing(&went) && went.told.contains("two different account numbers"), "{}", went.told);
    says_nothing_of_the_numbers(&went);
    let Some(went) = run(Case { answer: Some(true), ..case("bank.html", &[r#"type "IBAN" "ZZ…9999""#, "look"]) }).await else { return };
    assert!(holds_nothing(&went) && went.told.contains("read it once more"), "{}", went.told);
}

#[tokio::test]
async fn with_an_app_from_before_the_line_is_refused() {
    let Some(went) = run(Case { app: App::Old, answer: Some(true), ..case("bank.html", &[TYPE, "look"]) }).await else { return };
    assert!(holds_nothing(&went) && went.cards.is_empty() && went.told.contains("read it once more"), "{}", went.told);
    assert!(!went.wire.contains("type_numbers"), "{}", went.wire);
}

#[tokio::test]
async fn a_later_part_of_the_same_job_still_knows_it_and_another_request_does_not() {
    let later = vec![r#"tap "Another site""#, "look"];
    let then = vec![r#"type "IBAN" "ZZ…4680""#, "look"];
    for (id, is_known) in [("a1", true), ("b2", false)] {
        // the first run reads the number and leaves for another site, where the second one finds no number to read
        let Some(went) = run(Case { answer: Some(true), later: Some((id, then.clone())), ..case("bank.html", &later) }).await else { return };
        assert_eq!(holds_the_number(&went), is_known, "{}", went.told);
        assert_eq!(went.cards.len(), usize::from(is_known), "{:?}", went.cards);
        says_nothing_of_the_numbers(&went);
    }
}

/// The first six pages of the application of the office (`benchmark/arena/office`), with the number read on "Your papers".
#[tokio::test]
async fn the_application_of_the_office_gets_its_number() {
    let lines = [
        r#"tap "Your papers""#, r#"expect "IBAN ZZ…2617""#, "back", r#"tap "Start an application""#,
        r#"type "Full name" "Robin Sample""#, r#"type "Date of birth" "1992-06-14""#, r#"type "Email" "robin@example.test""#, r#"type "Telephone" "+00 555 0100 200""#, r#"tap "Next""#,
        r#"type "Street and number" "4 Example Lane""#, r#"type "Postcode" "10000""#, r#"type "Town" "Sampleton""#, r#"type "Living there since" "2025-05-01""#,
        r#"type "Your address before that" "9 Sample Court, 10000 Sampleton""#, r#"tap "Next""#,
        r#"type "Name of the business" "Sample Boatworks""#, r#"tap "Sole trader""#, r#"type "Start of the business" "2027-03-31""#, r#"tap "Done""#, r#"type "End of the first plan" "2029-03-31""#, r#"tap "Next""#,
        r#"type "Floor area you need, in square metres" "25.1""#, r#"type "Power you need, in kilowatts" "5""#, r#"tap "Yes""#, r#"type "What, and how is it stored?" "20 litres of varnish and solvent in a locked steel cabinet""#, r#"tap "Next""#,
        r#"tap "No""#, r#"tap "Next""#,
        r#"type "Grant you ask for, in euro" "4000""#, r#"type "Your own money in the business, in euro" "800""#, r#"type "Account holder" "Robin Sample""#, r#"type "IBAN" "ZZ…2617""#, r#"tap "Next""#,
        r#"tap "Save and finish later""#,
    ];
    let arena = Path::new(env!("CARGO_MANIFEST_DIR")).join("../benchmark/arena");
    let Some(went) = run(Case { folder: arena, ..case("office/index.html", &lines) }).await else { return };
    // one origin, so the one number goes where it was read, and nobody is asked
    assert!(went.cards.is_empty(), "{:?}", went.cards);
    assert!(went.receipt.contains(r#""iban": "ZZ21000000000000042617""#), "{}\n{}", went.told, went.receipt);
    assert!(went.receipt.contains("Page 6") || went.receipt.contains(r#""page": 7"#), "{}", went.receipt);
    for piece in ["ZZ21", "0000 0426", "000426"] {
        assert!(!went.told.contains(piece) && !went.wire.contains(piece) && !went.kept.contains(piece), "{piece}");
    }
}
