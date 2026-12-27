//! What the review of 2026-12-24 asked for. No phone and no real Claude is needed.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use freefall::ax::archive::{self, ObjectRef, Request};
use freefall::ax::session::{self, Companion, Session};
use freefall::ax::{AxError, Element, Rect, Translator, traits, wire};
use freefall::brain::{Brain, Thinker};
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::{Record, Risk, Verdict, judge, may_open, risk_of_control};
use freefall::core::screen::{Screen, encode};
use plist::{Dictionary, Uid, Value};
use tokio::io::{AsyncWriteExt, DuplexStream};

fn button(label: &str, y: f64, height: f64) -> Element {
    Element {
        object: ObjectRef { pid: 1, id: y as u64, is_app: false },
        parent: None,
        depth: 0,
        label: label.into(),
        value: String::new(),
        placeholder: String::new(),
        identifier: String::new(),
        frame: Rect { x: 0.0, y, width: 440.0, height },
        kind: 9,
        traits: traits::BUTTON,
        is_focused: false,
        children: Vec::new(),
    }
}

fn screen(labels: &[&str]) -> Screen {
    let rows = labels.iter().enumerate().map(|(i, label)| button(label, 100.0 + 60.0 * i as f64, 50.0));
    encode("App", &std::iter::once(button("App", 0.0, 956.0)).chain(rows).collect::<Vec<_>>())
}

/// The controls of `cases` that would be pressed without anybody having been asked. Whether the owner's words cover
/// them is not decided here any more, see `consent.rs`.
fn let_through(cases: &[(&[&str], &str)]) -> Vec<String> {
    let verdict = |labels: &[&str]| judge(risk_of_control(labels[0], &screen(labels)), &Record::default());
    cases.iter().filter(|(labels, _)| verdict(labels) == Verdict::Allowed).map(|(labels, task)| format!("[{}] for \"{task}\"", labels[0])).collect()
}

#[test]
fn g1_ordinary_words_do_not_grant_irreversible_steps() {
    let wrong = let_through(&[
        (&["Send"], "Do not send it, just open the draft"),
        (&["Send"], "Tell me my iOS version"),
        (&["Place Order"], "Show my last order"),
        (&["Gönder"], "Yaz tatili fotoğraflarını göster"),
        (&["Gönder"], "Notlara alışveriş listesi yaz"),
        (&["Sil"], "Filtreyi kaldır"),
        (&["Call"], "Trendyol'da kulaklık ara"),
        (&["Görüntülü Ara"], "Fotoğraflarda kedi ara"),
    ]);
    assert!(wrong.is_empty(), "let through:\n{}", wrong.join("\n"));
}

#[test]
fn g2_controls_that_pay_or_close_an_account_are_known() {
    let task = "Bilgileri göster";
    let wrong = let_through(&[
        (&["Place your order"], task),
        (&["Havale Yap"], task),
        (&["Siparişi Ver"], task),
        (&["Şimdi Al"], task),
        (&["Sepeti Onayla"], task),
        (&["Hesabı Kapat"], task),
    ]);
    assert!(wrong.is_empty(), "let through:\n{}", wrong.join("\n"));
}

#[test]
fn g3_a_confirmation_on_a_longer_payment_page_is_a_payment() {
    let page = ["Onayla", "Tutar: 5.000 TL", "Alıcı", "IBAN", "Açıklama", "Hesap", "Ücret", "Tarih", "Para gönder: 5.000 TL"];
    assert!(let_through(&[(&page[..], "Bakiyemi göster")]).is_empty(), "let through with {} items", page.len());
}

#[test]
fn g4_links_reach_only_the_place_the_owner_named() {
    let wrong: Vec<_> = [
        ("https://evil.example/?q=x", "Banka mesajını oku"),
        ("https://banka.evil.example/?q=x", "Banka mesajını oku"),
        ("https://trendyol.com@evil.example/?q=x", "Trendyol'da kulaklık ara"),
        ("x-safari-https://evil.example/?q=x", "Banka mesajını oku"),
        ("googlechromes://evil.example/?q=x", "Banka mesajını oku"),
        ("https://google.com.evil.example/?q=x", "Google'da kedi ara"),
    ]
    .into_iter()
    .filter(|(link, task)| may_open(link, "com.apple.mobilesafari", &[], task))
    .map(|(link, _)| link)
    .collect();
    assert!(wrong.is_empty(), "allowed:\n{}", wrong.join("\n"));
}

#[test]
fn n1_apps_are_found_however_their_names_are_written() {
    let names = ["WhatsApp", "YouTube", "TikTok", "LinkedIn", "PayPal"];
    let catalog = Catalog::new(names.iter().map(|name| App { bundle_id: format!("test.{name}"), name: (*name).into(), schemes: Vec::new() }).collect());
    let lost: Vec<_> = names.iter().map(|name| name.to_lowercase()).filter(|name| catalog.find(name).is_none()).collect();
    assert!(lost.is_empty(), "not found: {}", lost.join(", "));
}

#[test]
fn n2_the_gate_reads_names_with_capitals_inside() {
    let risk = |label: &str| risk_of_control(label, &screen(&[label]));
    let link = may_open("https://www.youtube.com/", "com.apple.mobilesafari", &[], "YouTube'da kedi videosu bul");
    assert_eq!((risk("FaceTime"), risk("PayPal"), link), (Some(Risk::Call), None, true), "FaceTime calls, PayPal is a name, and the owner named YouTube");
}

// The accessibility session, against a phone that is played by the test.

const A: ObjectRef = ObjectRef { pid: 1, id: 10, is_app: false };
const B: ObjectRef = ObjectRef { pid: 1, id: 20, is_app: false };
const ATTRIBUTES: i64 = 5;

fn dictionary(entries: Vec<(&str, Value)>) -> Value {
    Value::Dictionary(entries.into_iter().map(|(key, value)| (key.to_owned(), value)).collect::<Dictionary>())
}

fn reply(object: Option<ObjectRef>, result: &str) -> Vec<u8> {
    message(ATTRIBUTES, object, vec![result.into()])
}

/// What iOS sends without being asked: all of the screen, or more about it.
fn tree(what: &str) -> Vec<u8> {
    let uid = |n: u64| Value::Uid(Uid::new(n));
    let entries = dictionary(vec![("$class", uid(6)), ("NS.keys", Value::Array(vec![uid(7)])), ("NS.objects", Value::Array(vec![uid(8)]))]);
    let class = dictionary(vec![("$classname", "NSDictionary".into())]);
    message(11, None, vec![entries, class, "treeDumpType".into(), what.into()])
}

/// The first of `result` is what the answer holds, the others are what that refers to, from 6 on.
fn message(kind: i64, object: Option<ObjectRef>, result: Vec<Value>) -> Vec<u8> {
    let uid = |n: u64| Value::Uid(Uid::new(n));
    let class = |name: &str| dictionary(vec![("$classname", name.into()), ("$classes", Value::Array(vec![name.into()]))]);
    let about = object.unwrap_or(ObjectRef { pid: 0, id: 0, is_app: false });
    let mut objects = vec![
        "$null".into(),
        dictionary(vec![
            ("$class", uid(2)),
            ("associatedRequestType", kind.into()),
            ("notification", 0.into()),
            ("error", 0.into()),
            ("associatedTranslationObject", uid(if object.is_some() { 3 } else { 0 })),
            ("resultData", uid(5)),
        ]),
        class("AXPTranslatorResponse"),
        dictionary(vec![("$class", uid(4)), ("pid", about.pid.into()), ("objectID", (about.id as i64).into()), ("isApplicationElement", false.into())]),
        class("AXPTranslationObject"),
    ];
    objects.extend(result);
    let archive = dictionary(vec![
        ("$archiver", "NSKeyedArchiver".into()),
        ("$version", 100_000.into()),
        ("$top", dictionary(vec![("root", uid(1))])),
        ("$objects", Value::Array(objects)),
    ]);
    let mut bytes = Vec::new();
    plist::to_writer_binary(&mut bytes, &archive).expect("a plist");
    wire::call(900, "processDataFromRemoteDevice:", &[archive::encode(Value::Data(bytes))], false)
}

fn about(object: ObjectRef) -> Request {
    Request { kind: ATTRIBUTES, attribute: 0, action: 0, object: Some(object), params: Vec::new(), client: 0 }
}

async fn connect() -> (Session, DuplexStream) {
    let (session, mut phone) = greet().await;
    session.need();
    assert_eq!(need(&mut phone).await, Some(true));
    (session, phone)
}

async fn greet() -> (Session, DuplexStream) {
    let (host, mut phone) = tokio::io::duplex(1 << 20);
    let open = tokio::spawn(Session::open(host));
    let version = loop {
        let message = wire::read(&mut phone).await.expect("a message");
        if message.id == 2 {
            break message;
        }
    };
    phone.write_all(&wire::answer(&version, 1.into())).await.expect("written");
    (open.await.expect("joined").expect("open"), phone)
}

/// What the phone hears next, if it is whether somebody needs accessibility.
async fn need(phone: &mut DuplexStream) -> Option<bool> {
    let message = wire::read(phone).await.ok()?;
    let is_need = message.method().as_deref() == Some("clientNeedsAccessibility:");
    let answer = archive::decode(message.arguments.first()?).ok()?;
    is_need.then_some(answer == archive::Data::Bool(true))
}

/// The review asked to drop answers that name no element. An iPhone never names one (iOS 27.2: 50 of 50 answers), so
/// what has to hold is the order.
#[tokio::test]
async fn s1_answers_without_a_name_go_to_the_questions_in_their_order() {
    let (session, mut phone) = connect().await;
    let serve = async {
        for text in ["this is A", "this is B"] {
            wire::read(&mut phone).await.expect("a question");
            phone.write_all(&reply(None, text)).await.expect("written");
        }
    };
    let (a, b, ()) = tokio::join!(session.ask(about(A)), session.ask(about(B)), serve);
    assert_eq!(a.expect("answered").result.text(), "this is A");
    assert_eq!(b.expect("answered").result.text(), "this is B");
}

/// The review asked that the next question gets the answer when one was given up. It must not: the late answer is
/// about another element.
#[tokio::test]
async fn s2_a_late_answer_to_a_question_that_was_given_up_is_not_given_to_the_next_one() {
    let (session, mut phone) = connect().await;
    assert!(tokio::time::timeout(Duration::from_millis(200), session.ask(about(A))).await.is_err());
    let serve = async {
        for text in ["this is A", "this is B"] {
            wire::read(&mut phone).await.expect("a question");
            phone.write_all(&reply(None, text)).await.expect("written");
        }
    };
    let (b, ()) = tokio::join!(session.ask(about(B)), serve);
    assert_eq!(b.expect("answered").result.text(), "this is B");
    assert!(session.is_open());
}

/// iOS goes on building trees of the screen for somebody who left without a word, and gets stuck in them.
#[tokio::test(start_paused = true)]
async fn s3_a_session_says_goodbye_even_after_a_question_that_nobody_answered() {
    let (session, mut phone) = connect().await;
    assert!(session.ask(about(A)).await.is_err() && !session.is_open());
    drop(session);
    wire::read(&mut phone).await.expect("the question");
    assert_eq!(need(&mut phone).await, Some(false));
}

/// The session ends on one thread while others go on asking. A question that came a moment too late waited ten seconds for nobody (2026-12-27).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_question_asked_while_the_session_ends_is_not_left_waiting() {
    for _ in 0..50 {
        let (session, phone) = connect().await;
        let session = Arc::new(session);
        let ask_to_the_end = async |session: Arc<Session>| while session.is_open() {
            assert!(session.ask(about(A)).await.is_err());
        };
        let asking: Vec<_> = (0..200).map(|_| tokio::spawn(ask_to_the_end(session.clone()))).collect();
        tokio::time::sleep(Duration::from_millis(5)).await;
        drop(phone);
        let all = futures_util::future::try_join_all(asking);
        tokio::time::timeout(Duration::from_secs(5), all).await.expect("nobody waits").expect("joined");
    }
}

/// Of two sessions the one that gets the tree has to leave, and not before: else iOS goes on building trees.
#[tokio::test(start_paused = true)]
async fn s4_whoever_gets_the_tree_leaves_and_the_other_one_stays() {
    for is_first in [false, true] {
        let ((first, mut one), (second, mut two)) = (greet().await, greet().await);
        let mut companion = Companion::of(&first, second);
        assert_eq!((need(&mut one).await, need(&mut two).await), (Some(true), Some(true)));
        assert!(tokio::time::timeout(Duration::from_secs(30), async { tokio::join!(wire::read(&mut two), companion.successor()) }).await.is_err() && companion.is_here());
        let (leaves, stays) = if is_first { (&mut one, &mut two) } else { (&mut two, &mut one) };
        // a single element whose text has changed is no tree
        leaves.write_all(&tree("AXPTreeDumpTypeAdditionalData")).await.expect("written");
        assert!(tokio::time::timeout(Duration::from_secs(1), companion.successor()).await.is_err() && companion.is_here());
        leaves.write_all(&tree("AXPTreeDumpTypeInitialDump")).await.expect("written");
        let successor = tokio::time::timeout(Duration::from_secs(1), companion.successor()).await.expect("one of them leaves");
        assert!(successor.is_some() == is_first && !companion.is_here());
        assert!(tokio::time::timeout(Duration::from_secs(1), companion.successor()).await.is_err());
        let eyes = successor.unwrap_or(first);
        assert_eq!(need(leaves).await, Some(false));
        // answers still go to their questions, and trees that come all the same are noticed
        assert_eq!(eyes.trees(), 0);
        let serve = async {
            wire::read(stays).await.expect("a question");
            stays.write_all(&tree("AXPTreeDumpTypeAdditionalData")).await.expect("written");
            stays.write_all(&tree("AXPTreeDumpTypeInitialDump")).await.expect("written");
            stays.write_all(&reply(None, "this is A")).await.expect("written");
        };
        let (answer, ()) = tokio::join!(eyes.ask(about(A)), serve);
        assert_eq!(answer.expect("answered").result.text(), "this is A");
        assert_eq!(eyes.trees(), 1);
    }
}

/// The second session only saves time, and a later iOS may not let it in.
#[tokio::test(start_paused = true)]
async fn s5_one_session_is_enough_to_go_on() {
    for is_silent in [false, true] {
        let (mine, turn) = (Mutex::new(None), AtomicUsize::new(0));
        let greeting = async || match turn.fetch_add(1, Ordering::Relaxed) {
            0 => {
                let (session, phone) = greet().await;
                *mine.lock().expect("nobody panicked") = Some(phone);
                Ok(session)
            }
            _ if is_silent => std::future::pending().await,
            _ => Err(AxError::Closed),
        };
        let start = tokio::time::Instant::now();
        let (eyes, mut companion) = session::pair(greeting).await.expect("one was let in");
        assert!(eyes.is_open() && companion.is_refused() && !companion.is_here() && start.elapsed() < Duration::from_secs(1));
        assert!(tokio::time::timeout(Duration::from_secs(1), companion.successor()).await.is_err());
        let mut phone = mine.lock().expect("nobody panicked").take().expect("somebody was let in");
        assert_eq!(need(&mut phone).await, Some(true));
    }
    assert!(session::pair(async || Err::<Session, _>(AxError::Closed)).await.is_err());
}

// Claude, played by a script in front of the real one on PATH:
// PATH=$PWD/tests/fake-claude/mute:$PATH cargo test --test review -- --ignored

async fn first_line() -> String {
    let mut brain = Brain::start(&Thinker::plan("claude-sonnet-5-6"), "");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let answer = async {
        brain.ask("hi", None).await?;
        brain.next_line().await
    };
    match tokio::time::timeout(Duration::from_secs(30), answer).await {
        Ok(answer) => format!("{answer:?}"),
        Err(_) => "nothing after 30 s, no error".into(),
    }
}

#[tokio::test]
#[ignore = "needs a fake claude on PATH"]
async fn b1_a_claude_that_answers_nothing_or_fills_its_error_pipe_does_not_hang_the_agent() {
    let line = first_line().await;
    assert!(!line.starts_with("nothing"), "{line}");
}
