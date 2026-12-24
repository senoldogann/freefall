//! What the review of 2026-12-24 asked for. No phone and no real Claude is needed.

use std::time::Duration;

use freefall::ax::archive::{self, ObjectRef, Request};
use freefall::ax::session::Session;
use freefall::ax::{Element, Rect, Translator, traits, wire};
use freefall::brain::Brain;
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
    .filter(|(link, task)| may_open(link, "com.apple.mobilesafari", task))
    .map(|(link, _)| link)
    .collect();
    assert!(wrong.is_empty(), "allowed:\n{}", wrong.join("\n"));
}

#[test]
fn n1_apps_are_found_however_their_names_are_written() {
    let names = ["WhatsApp", "YouTube", "TikTok", "LinkedIn", "PayPal"];
    let catalog = Catalog::new(names.iter().map(|name| App { bundle_id: format!("test.{name}"), name: (*name).into() }).collect());
    let lost: Vec<_> = names.iter().map(|name| name.to_lowercase()).filter(|name| catalog.find(name).is_none()).collect();
    assert!(lost.is_empty(), "not found: {}", lost.join(", "));
}

#[test]
fn n2_the_gate_reads_names_with_capitals_inside() {
    let risk = |label: &str| risk_of_control(label, &screen(&[label]));
    let link = may_open("https://www.youtube.com/", "com.apple.mobilesafari", "YouTube'da kedi videosu bul");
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
    let uid = |n: u64| Value::Uid(Uid::new(n));
    let class = |name: &str| dictionary(vec![("$classname", name.into()), ("$classes", Value::Array(vec![name.into()]))]);
    let about = object.unwrap_or(ObjectRef { pid: 0, id: 0, is_app: false });
    let objects = vec![
        "$null".into(),
        dictionary(vec![
            ("$class", uid(2)),
            ("associatedRequestType", ATTRIBUTES.into()),
            ("notification", 0.into()),
            ("error", 0.into()),
            ("associatedTranslationObject", uid(if object.is_some() { 3 } else { 0 })),
            ("resultData", uid(5)),
        ]),
        class("AXPTranslatorResponse"),
        dictionary(vec![("$class", uid(4)), ("pid", about.pid.into()), ("objectID", (about.id as i64).into()), ("isApplicationElement", false.into())]),
        class("AXPTranslationObject"),
        result.into(),
    ];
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
    let (host, mut phone) = tokio::io::duplex(1 << 20);
    let open = tokio::spawn(Session::open(host));
    let version = loop {
        let message = wire::read(&mut phone).await.expect("a message");
        if message.id == 2 {
            break message;
        }
    };
    phone.write_all(&wire::answer(&version, 1.into())).await.expect("written");
    let session = open.await.expect("joined").expect("open");
    wire::read(&mut phone).await.expect("clientNeedsAccessibility");
    (session, phone)
}

#[tokio::test]
async fn s1_an_answer_that_names_no_element_is_not_given_to_another_question() {
    let (session, mut phone) = connect().await;
    let serve = async {
        for _ in 0..2 {
            wire::read(&mut phone).await.expect("a question");
        }
        phone.write_all(&reply(None, "this is B")).await.expect("written");
        phone.write_all(&reply(Some(A), "this is A")).await.expect("written");
    };
    let (a, b, ()) = tokio::join!(session.ask(about(A)), session.ask(about(B)), serve);
    let text = |answer: Result<archive::Response, freefall::ax::AxError>| answer.map(|answer| answer.result.text()).unwrap_or_else(|error| error.to_string());
    let (a, b) = (text(a), text(b));
    assert_ne!(a, "this is B", "the question about A got the answer about B; B got: {b}");
}

#[tokio::test]
async fn s2_a_question_that_was_given_up_does_not_end_the_session() {
    let (session, mut phone) = connect().await;
    assert!(tokio::time::timeout(Duration::from_millis(200), session.ask(about(A))).await.is_err());
    wire::read(&mut phone).await.expect("the first question");
    let serve = async {
        wire::read(&mut phone).await.expect("the second question");
        phone.write_all(&reply(Some(A), "second")).await.expect("written");
    };
    let (second, ()) = tokio::join!(session.ask(about(A)), serve);
    tokio::time::sleep(Duration::from_millis(100)).await;
    let is_open = session.is_open();
    let third = session.ask(about(A)).await.map(|_| ()).map_err(|error| error.to_string());
    assert!(second.is_ok(), "second question: {:?}; open afterwards: {is_open}; third question: {third:?}", second.map(|_| ()).map_err(|e| e.to_string()));
}

// Claude, played by a script in front of the real one on PATH:
// PATH=$PWD/tests/fake-claude/mute:$PATH cargo test --test review -- --ignored

async fn first_line() -> String {
    let mut brain = Brain::start("claude-sonnet-5-6", "").expect("started");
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
