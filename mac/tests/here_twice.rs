//! What the agent inside the app did twice, or could have, found by an independent reviewer (Gemini Neon, 2026-12-29).

#[allow(dead_code, reason = "phone.rs needs the rest of it")]
mod phone;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use freefall::brain::BrainError;
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::companion::{FromApp, ToApp};
use freefall::consent::{Inquiry, Judge};
use freefall::core::atlas::Atlas;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::core::job::Job;
use freefall::core::ledger::{Entry, State, Step};
use freefall::here::desk::Desk;
use freefall::here::{Line, Minds, Planning, Shelf, Wish, carry_out as here_carry_out};
use freefall::jobs::{self, Lasting};
use freefall::ports::{Device, Mind};
use freefall::seal::Seal;
use freefall::store::{Jobs, Keep, Passing};
use phone::request::Voice;
use phone::scene::Scene;
use phone::{Fate, Pace, World, nowhere};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::Instant;

type Lines = &'static [&'static str];

const QUICK: Pace = Pace { answer: Duration::from_millis(12), blank: Duration::ZERO };

/// A mind that returns scripted lines on turn 1, then fails with `BrainError::Silent` on turn 2.
struct FailsOnSecondTurn {
    first: Lines,
    turns: usize,
    at: usize,
}

impl Mind for FailsOnSecondTurn {
    async fn ask(&mut self, _message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.turns += 1;
        self.at = 0;
        if self.turns >= 2 {
            return Err(BrainError::Silent);
        }
        Ok(())
    }
    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        self.at += 1;
        Ok(self.first.get(self.at - 1).map(|line| (*line).to_owned()))
    }
}

fn here_catalog() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![app("net.whatsapp.WhatsApp", "WhatsApp"), app("com.apple.mobiletimer", "Saat")])
}

async fn run_here_request<M: Mind>(
    world: &World,
    wish: &Wish<'_>,
    mind: M,
    mut judge: Option<Judge<M>>,
    book: &mut dyn Keep,
    orders_done: Arc<Mutex<Vec<String>>>,
    error_after_fact: Option<&'static str>,
) -> (ToApp, Vec<Inquiry>) {
    let (tell, mut from) = mpsc::unbounded_channel();
    let (to, mut incoming) = mpsc::unbounded_channel();
    let start = Instant::now();
    let clock = || start.elapsed();
    let app_world = world.clone();
    let app_orders = orders_done.clone();
    let app = tokio::spawn(async move {
        let mut hands = app_world.phone(&Fate::new(&[]));
        let mut inquiries = Vec::new();
        let mut injected = false;
        while let Some(message) = from.recv().await {
            let line: Value = serde_json::from_str(&serde_json::to_string(&message).expect("there")).expect("there");
            match line["type"].as_str() {
                Some("bridge") => {
                    let op: BridgeOp = serde_json::from_value(line["op"].clone()).expect("there");
                    let before = error_after_fact.map_or(0, |fact| app_world.count(fact));
                    let mut reply = match op {
                        BridgeOp::IsLocked => BridgeReply::Bool { value: false },
                        BridgeOp::Apps => BridgeReply::Apps { apps: hands.apps().await.expect("the app") },
                        op => freefall::alone::perform(&mut hands, op, phone::HOME).await,
                    };
                    if let Some(fact) = error_after_fact
                        && !injected
                        && app_world.count(fact) > before
                    {
                        injected = true;
                        reply = BridgeReply::Error { text: "io error after press".into() };
                    }
                    let msg: FromApp = serde_json::from_value(json!({ "type": "bridge_result", "id": line["id"], "reply": reply })).expect("there");
                    let _ = to.send(msg);
                }
                Some("ask") => {
                    let inquiry: Inquiry = serde_json::from_value(line).expect("there");
                    let is_given = inquiry.yes != "Yine de yap";
                    let msg: FromApp = serde_json::from_value(json!({ "type": "consent", "about": inquiry.id(), "is_given": is_given })).expect("there");
                    let _ = to.send(msg);
                    inquiries.push(inquiry);
                }
                Some("order") => {
                    let id = line["id"].as_str().unwrap_or_default().to_owned();
                    app_orders.lock().expect("a lock").push(id);
                    let msg: FromApp = serde_json::from_value(json!({ "type": "did", "id": line["id"], "is_done": true, "text": "Kuruldu." })).expect("there");
                    let _ = to.send(msg);
                }
                _ => {}
            }
        }
        inquiries
    });
    let mut first = Some(mind);
    let mut maker = || first.take();
    let last = here_carry_out(
        wish,
        Mode::Smart,
        &here_catalog(),
        Minds { mind: &mut maker, judge: judge.as_mut(), listener: None, web: None, vault: &[], heard: None },
        Shelf { jobs: book, lasting: Lasting::Kept, planning: Planning::default(), layouts: None, habits: &[], facts: &[], ways: &[], atlas: &Atlas::default(), memory: None },
        Line { incoming: &mut incoming, outgoing: &tell, turns: &phone::alone() },
        &clock,
    )
    .await
    .last;
    drop(tell);
    let inquiries = app.await.expect("the app");
    (last, inquiries)
}

/// Inside the app (`here::carry_out`), after "Gönder" runs and the next model turn fails with `BrainError::Silent`,
/// `here.rs:127` calls `jobs::end(..., false)` which wipes `job.ledger`. Repeating the same words with a new UUID ("b2")
/// never asks `ASK_AGAIN` and sends the WhatsApp message a SECOND time with ZERO owner cards!
#[tokio::test(start_paused = true)]
async fn what_was_sent_before_the_thinking_failed_is_not_sent_again() {
    const SENT: &str = "mesaj: Ali: Geliyorum";
    const SENDING: &str = "WhatsApp'tan Ali'ye geliyorum yaz";
    const SEND_AND_LOOK: Lines = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "look"];
    const SEND_AND_DONE: Lines = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""];

    let folder = nowhere();
    let seal = Seal::new(&[7; 32]);
    let mut book = Jobs::load_from(&folder, &seal).expect("there");
    let world = World::new();
    let orders = Arc::new(Mutex::new(Vec::new()));

    let mind1 = FailsOnSecondTurn { first: SEND_AND_LOOK, turns: 0, at: 0 };
    let judge1 = Judge::new(FailsOnSecondTurn { first: &["asked"], turns: 0, at: 0 });
    let wish1 = Wish { id: "a1", words: SENDING, is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let (last1, cards1) = run_here_request(&world, &wish1, mind1, Some(judge1), &mut book, orders.clone(), None).await;
    assert!(matches!(last1, ToApp::Failed { .. }), "first turn should fail after press: {last1:?}");
    assert_eq!(world.count(SENT), 1, "message was sent on first attempt");

    let mind2 = Voice::new(SEND_AND_DONE);
    let judge2 = Judge::new(Voice::new(&["asked"]));
    let wish2 = Wish { id: "b2", words: SENDING, is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let (last2, cards2) = run_here_request(&world, &wish2, mind2, Some(judge2), &mut book, orders.clone(), None).await;
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        cards2.iter().any(|c| c.yes == "Yine de yap") && world.count(SENT) == 1,
        "repeat after BrainError::Silent sent the message TWICE with ZERO ASK_AGAIN! sent={}, cards1={cards1:?}, cards2={cards2:?}, last2={last2:?}",
        world.count(SENT)
    );
}

/// Even after an app crash leaves open plain job "a1" in `Jobs`, ONE unrelated plain request ("b2" alarm)
/// evicts "a1" in `jobs::save` (`mac/src/jobs.rs:30-31`), so repeating "a1"'s words as "c3" sends the message TWICE!
#[tokio::test(start_paused = true)]
async fn another_request_does_not_make_the_book_forget_what_may_have_been_sent() {
    const SENT: &str = "mesaj: Ali: Geliyorum";
    const SENDING: &str = "WhatsApp'tan Ali'ye geliyorum yaz";
    const SEND_AND_DONE: Lines = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""];

    let folder = nowhere();
    let seal = Seal::new(&[7; 32]);
    let mut book = Jobs::load_from(&folder, &seal).expect("there");
    let world = World::new();
    let orders = Arc::new(Mutex::new(Vec::new()));

    book.replace(vec![may_have_sent("a1", SENDING)]).expect("there");

    let alarm_mind = Voice::new(&["alarm \"06:41\""]);
    let wish_b = Wish { id: "b2", words: "Sabah yediye alarm kur", is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let _ = run_here_request(&world, &wish_b, alarm_mind, None, &mut book, orders.clone(), None).await;

    let mind3 = Voice::new(SEND_AND_DONE);
    let judge3 = Judge::new(Voice::new(&["asked"]));
    let wish3 = Wish { id: "c3", words: SENDING, is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let (last3, cards3) = run_here_request(&world, &wish3, mind3, Some(judge3), &mut book, orders.clone(), None).await;
    // a whole sentence says by itself what it is about, also in the middle of a talk
    let wish4 = Wish { id: "d4", before: vec![("Ali'ye ne yazayım".into(), "Geliyorum yazayım mı?".into())], ..wish3 };
    let (_, cards4) = run_here_request(&world, &wish4, Voice::new(SEND_AND_DONE), Some(Judge::new(Voice::new(&["asked"]))), &mut book, orders.clone(), None).await;
    let _ = std::fs::remove_dir_all(&folder);
    assert!(cards4.iter().any(|card| card.yes == "Yine de yap") && world.count(SENT) == 0, "{cards4:?}");
    assert!(
        cards3.iter().any(|c| c.yes == "Yine de yap") && world.count(SENT) == 0,
        "intervening plain alarm evicted crashed open job 'a1', so repeat 'c3' ran with ZERO ASK_AGAIN! sent_again={}, cards3={cards3:?}, last3={last3:?}",
        world.count(SENT)
    );
}

/// What is left of a plain request in the book if iOS has ended the app after the press.
fn may_have_sent(id: &str, words: &str) -> Job {
    let (step, at) = (Step { part: None, kind: "sending".into(), app: "net.whatsapp.WhatsApp".into(), about: "Ali".into(), content: "Geliyorum".into(), is_final: true, order: None }, jiff::Zoned::now().datetime());
    let entry = Entry { key: "k1".into(), step, state: State::Pressed, at, was_there: false, listed_on: String::new(), after: Vec::new() };
    Job { ledger: vec![entry], ..Job::new(id, words, false, Vec::new(), at) }
}

/// Said once more in its own chat it may be the same. In another one his yes is about something else, and he is not asked there about what he does not see.
#[tokio::test(start_paused = true)]
async fn what_a_yes_may_have_done_is_asked_about_in_its_own_chat_only() {
    let (world, mut book) = (World::new(), Passing::default());
    jobs::save(&mut book, Job { is_in_talk: true, chat: Some("a".into()), ..may_have_sent("a1", "Evet") }).expect("kept");
    for (chat, is_asked) in [("b", false), ("a", true)] {
        let before = vec![("Yarın hava nasıl".to_owned(), "Yağmurlu. Şemsiyeyi anımsatayım mı?".to_owned())];
        let wish = Wish { id: chat, words: "Evet", is_called: true, by_phrase: false, seen: None, before, chat: Some(chat), is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
        let (_, cards) = run_here_request(&world, &wish, Voice::new(&["answer \"Peki.\""]), None, &mut book, Arc::default(), None).await;
        assert_eq!(cards.iter().any(|card| card.yes == "Yine de yap"), is_asked, "in {chat}: {cards:?}");
    }
}

/// "Bunu gönder" with another picture is another request as long as the first one goes on. Of one that broke off nobody knows whether he means that again.
#[tokio::test(start_paused = true)]
async fn the_same_words_with_something_added_are_asked_about_only_after_a_break() {
    const WORDS: &str = "Bunu Ali'ye gönder";
    let (world, desk) = (World::new(), Arc::new(Desk::default()));
    desk.turn().lay_out(Passing::default());
    let mut first = desk.page("a1");
    jobs::save(first.as_mut().expect("it is open"), Job { is_in_talk: true, chat: Some("a1".into()), ..may_have_sent("a1", WORDS) }).expect("kept");
    // in a chat in which something else was talked about before
    let before = vec![("Yarın hava nasıl".to_owned(), "Yağmurlu.".to_owned())];
    for (id, has_broken_off) in [("b2", false), ("c3", true)] {
        if has_broken_off {
            first = None;
        }
        let wish = Wish { id, words: WORDS, is_called: true, by_phrase: false, seen: None, before: before.clone(), chat: Some(id), is_following: false, answer: None, attachment: Some("Başka bir fiş"), waited: Duration::ZERO };
        let (_, cards) = run_here_request(&world, &wish, Voice::new(&["answer \"Peki.\""]), None, &mut desk.page(id).expect("it is open"), Arc::default(), None).await;
        assert_eq!(cards.iter().any(|card| card.yes == "Yine de yap"), has_broken_off, "{id}: {cards:?}");
    }
    assert!(first.is_none());
}

/// Inside the app (`here::carry_out`), if `BridgeOp::AxAsk` presses "Şimdi Öde" and returns `BridgeReply::Error`,
/// `act_once` leaves `Entry` in `State::Intended` (not `State::Unknown`), `agent.rs:677` tells the model to "find another way",
/// `ledger::doubt` ignores `State::Intended`, and `self.record` grants `Verdict::Allowed` — pressing "Şimdi Öde" TWICE on ONE card!
#[tokio::test(start_paused = true)]
async fn a_payment_whose_answer_was_unreadable_is_not_made_again() {
    let scene = Scene::read(
        "== com.apple.mobiletimer Saat
# bir
title Fatura
text Ödenecek tutar: 486,20 TL
[!once] button Şimdi Öde -> +once; !odendi
[once] button Şimdi Öde -> !odendi; =son
# son
title Tamam
",
    );
    let world = World::staged(scene, &[], &[], QUICK);
    let mut book = Passing::default();
    let orders = Arc::new(Mutex::new(Vec::new()));
    let mut mind = Voice::new(&["open \"Saat\"", "tap \"Şimdi Öde\""]);
    mind.then(&["tap \"Şimdi Öde\""]);
    mind.then(&["done \"Ödedim.\""]);
    let wish = Wish { id: "a1", words: "Faturayı öde", is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let (last, cards) = run_here_request(&world, &wish, mind, None, &mut book, orders, Some("odendi")).await;
    assert_eq!(
        world.count("odendi"),
        1,
        "BridgeReply::Error after press caused 'Şimdi Öde' to execute TWICE with only {} card(s)! paid={}, cards={:?}, last={last:?}",
        cards.len(),
        world.count("odendi"),
        cards.iter().map(|c| &c.content).collect::<Vec<_>>(),
    );
}
