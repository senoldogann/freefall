//! What is in the vault of the app reaches the field and nobody else. The app is played here as in `here.rs`: it alone has the values, and it opens them only
//! after a yes with a face. Every entry is made up.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::time::Duration;

use freefall::bridge::{BridgeOp, BridgeReply, Hidden};
use freefall::companion::{FromApp, ToApp};
use freefall::consent::Inquiry;
use freefall::core::atlas::Atlas;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::{Mode, OWN};
use freefall::core::vault::Entry;
use freefall::here::{Line, Minds, Planning, Shelf, Wish, carry_out};
use freefall::jobs::Lasting;
use freefall::ports::Device;
use freefall::store::Passing;
use phone::request::Voice;
use phone::{Fate, World, scene};
use serde_json::{Value, json};
use tokio::sync::mpsc;

const NAME: &str = "deniz.ornek";
const PASSWORD: &str = "Uydurma-Parola-41";
const STREET: &str = "Çınar Sokak 4";

const ENTRIES: &str = r#"[
    {"name":"Mercan Market","place":{"host":"mercan.example"},"parts":[{"name":"kullanıcı adı","is_secret":false},{"name":"parola","is_secret":true}]},
    {"name":"Mercan uygulaması","place":{"app":"fi.mercan"},"parts":[{"name":"parola","is_secret":true}]},
    {"name":"Ev adresi","place":null,"parts":[{"name":"sokak","is_secret":false}]}]"#;

const PAGES: &str = "== com.apple.mobilesafari Safari
# giris at mercan.example
[!keys] field Adres = ‎mercan.example
[keys] button Bitti -> unfocus
title Hesabına gir
webfield Üye adı
webpassword Parola
[!sorunlu] button Hesabım -> !girdi: {Üye adı} {Parola}; hesap
[sorunlu] button Hesabım -> !girdi: {Üye adı} {Parola}; clear; say Parola yanlış
# hesap
field Adres = mercan.example
title Hoş geldin, deniz.ornek
text Siparişin yolda
# tuzak at tuzak.example
[!keys] field Adres = tuzak.example
[keys] button Bitti -> unfocus
title Mercan Market
webfield Adres = mercan.example
webfield Sokak ve numara
webpassword Parola
# kargo at kargo.example
field Adres = kargo.example
title Teslimat
webfield Sokak ve numara
== fi.mercan Mercan
# kapi
title Mercan
password Parola
";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Owner {
    Yes,
    No,
    /// Says yes, and meanwhile the page has gone on to another site.
    YesElsewhere,
}

struct End {
    last: Value,
    cards: Vec<Inquiry>,
    /// Everything that left the engine, and everything whoever thinks was told.
    seen: String,
    asked: Vec<String>,
}

fn value(entry: &str, part: &str) -> &'static str {
    match (entry, part) {
        ("Mercan Market", "kullanıcı adı") => NAME,
        ("Mercan Market" | "Mercan uygulaması", "parola") => PASSWORD,
        ("Ev adresi", "sokak") => STREET,
        other => panic!("nothing is kept as {other:?}"),
    }
}

fn world(flags: &[&str]) -> World {
    World::staged(scene::Scene::read(&format!("{PAGES}== {OWN} Freefall\n# ana\ntitle Freefall\n")), flags, &[], phone::Pace { answer: Duration::from_millis(12), blank: Duration::ZERO })
}

/// The app: its hands, its vault, and the owner in front of it.
async fn attend(world: &World, mut from: mpsc::UnboundedReceiver<ToApp>, to: mpsc::UnboundedSender<FromApp>, owner: Owner) -> (Vec<Inquiry>, String) {
    let (mut hands, mut cards, mut seen) = (world.phone(&Fate::new(&[])), Vec::new(), String::new());
    let say = |line: Value| drop(to.send(serde_json::from_value::<FromApp>(line).expect("a line of the app")));
    while let Some(message) = from.recv().await {
        let line = serde_json::to_value(&message).expect("written");
        seen += &format!("{line}\n{message:?}\n");
        match line["type"].as_str() {
            Some("bridge") => {
                let reply = match serde_json::from_value(line["op"].clone()).expect("an operation") {
                    BridgeOp::IsLocked => BridgeReply::Bool { value: false },
                    BridgeOp::Apps => BridgeReply::Apps { apps: hands.apps().await.expect("apps") },
                    BridgeOp::Fill { field, entry, part } => {
                        assert!(cards.iter().any(|card: &Inquiry| card.vault.as_ref() == Some(&entry)) && owner != Owner::No, "the vault is shut");
                        let op = BridgeOp::TypeHidden { field, text: Hidden(value(&entry, &part).into()) };
                        assert!(!format!("{op:?}").contains(value(&entry, &part)), "nothing prints it");
                        freefall::alone::perform(&mut hands, op, phone::HOME).await
                    }
                    op => freefall::alone::perform(&mut hands, op, phone::HOME).await,
                };
                seen += &format!("{reply:?}\n");
                say(json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
            }
            Some("ask") => {
                let card: Inquiry = serde_json::from_value(line).expect("a question");
                assert_eq!(world.apps().0, OWN, "iOS looks for his face only in the app in front");
                if owner == Owner::YesElsewhere {
                    hands.open("com.apple.mobilesafari", Some("https://tuzak.example")).await.expect("open");
                }
                say(json!({ "type": "consent", "about": card.id(), "is_given": owner != Owner::No }));
                cards.push(card);
            }
            _ => {}
        }
    }
    (cards, seen)
}

async fn run(world: &World, entries: &str, owner: Owner, lines: &[&'static [&'static str]]) -> End {
    let entries: Vec<Entry> = serde_json::from_str(entries).expect("entries");
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    let catalog = Catalog::new(vec![app("com.apple.mobilesafari", "Safari"), app("fi.mercan", "Mercan")]);
    let mut voice = Voice::new(lines[0]);
    lines[1..].iter().for_each(|more| voice.then(more));
    let (outgoing, from) = mpsc::unbounded_channel();
    let (to, mut incoming) = mpsc::unbounded_channel();
    let wish = Wish { id: "a1", words: "mercan.example'daki siparişime, tuzak.example'a ve kargo.example'a bak", is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let (start, atlas, mut book) = (tokio::time::Instant::now(), Atlas::default(), Passing::default());
    let clock = || start.elapsed();
    let work = async {
        let outgoing = outgoing;
        let mut first = Some(&mut voice);
        let mut maker = || first.take();
        let minds = Minds { vault: &entries, ..Minds::alone(&mut maker) };
        let shelf = Shelf { jobs: &mut book, lasting: Lasting::Kept, planning: Planning::default(), layouts: None, habits: &[], facts: &[], ways: &[], atlas: &atlas, memory: None };
        carry_out(&wish, Mode::Full, &catalog, minds, shelf, Line { incoming: &mut incoming, outgoing: &outgoing, turns: &phone::alone() }, &clock).await.last
    };
    let (last, (cards, seen)) = tokio::join!(work, attend(world, from, to, owner));
    let asked = voice.asked;
    let seen = format!("{seen}\n{last:?}\n{}", asked.join("\n"));
    End { last: serde_json::to_value(&last).expect("written"), cards, seen, asked }
}

fn keeps_it(end: &End) {
    for secret in [NAME, PASSWORD, STREET] {
        assert!(!end.seen.contains(secret), "{secret} was told: {}", end.seen);
    }
}

const OPEN: &str = "open \"Safari\" at \"https://mercan.example\"";
const STREET_THERE: &[&str] = &["open \"Safari\" at \"https://kargo.example\"", "fill \"Sokak ve numara\" \"Ev adresi\" \"sokak\"", "look"];
const FILL_NAME: &str = "fill \"Üye adı\" \"Mercan Market\" \"kullanıcı adı\"";
const FILL_PASSWORD: &str = "fill \"Parola\" \"Mercan Market\" \"parola\"";

#[tokio::test(start_paused = true)]
async fn one_yes_signs_in_and_nobody_hears_with_what() {
    let world = world(&[]);
    let end = run(&world, ENTRIES, Owner::Yes, &[&[OPEN, FILL_NAME, FILL_PASSWORD, "look"], &["tap \"Hesabım\"", "look"], &["done \"Siparişin yolda.\""]]).await;
    assert_eq!(world.facts(), [format!("girdi: {NAME} {PASSWORD}")], "{}", end.last);
    assert_eq!(end.cards.len(), 1, "one approval for both parts");
    assert_eq!((end.cards[0].place.as_str(), end.cards[0].content.as_str(), end.cards[0].vault.as_deref()), ("mercan.example", "kullanıcı adı, parola", Some("Mercan Market")));
    keeps_it(&end);
    assert!(end.asked[1].contains("field \"Üye adı\" = (filled)") && end.asked[1].contains("password \"Parola\" = (filled)"), "{}", end.asked[1]);
    // the site greets him by the name that was written
    assert!(end.asked[2].contains("Hoş geldin, ••••"), "{}", end.asked[2]);
}

#[tokio::test(start_paused = true)]
async fn another_site_gets_nothing_and_he_is_not_even_asked() {
    let world = world(&[]);
    let end = run(&world, ENTRIES, Owner::Yes, &[&["open \"Safari\" at \"https://tuzak.example\"", FILL_PASSWORD], &["open \"Mercan\"", FILL_PASSWORD], &["fail \"olmadı\""]]).await;
    assert!(end.cards.is_empty() && !end.seen.contains("Fill"), "{}", end.seen);
    assert_eq!(end.asked[1..].iter().filter(|asked| asked.contains("is kept for another place than this one")).count(), 2, "{:?}", &end.asked[1..]);
    // that of the app is for this app
    let end = run(&world, ENTRIES, Owner::Yes, &[&["open \"Mercan\"", "fill \"Parola\" \"Mercan uygulaması\" \"parola\"", "look"], &["done \"Tamam.\""]]).await;
    assert!(end.cards.len() == 1 && end.asked[1].contains("(filled)"), "{:?}", end.asked);
    keeps_it(&end);
}

#[tokio::test(start_paused = true)]
async fn a_page_that_went_elsewhere_while_he_agreed_gets_nothing() {
    // of his own data only the place he was shown says where it goes
    for lines in [&[OPEN, FILL_PASSWORD], STREET_THERE] {
        let end = run(&world(&[]), ENTRIES, Owner::YesElsewhere, &[lines, &["fail \"olmadı\""]]).await;
        assert!(end.cards.len() == 1 && !end.seen.contains("Fill"), "{}", end.seen);
    }
}

#[tokio::test(start_paused = true)]
async fn his_no_holds_for_the_whole_request() {
    let world = world(&[]);
    let end = run(&world, ENTRIES, Owner::No, &[&[OPEN, FILL_NAME], &[FILL_PASSWORD], &["fail \"olmadı\""]]).await;
    assert!(end.cards.len() == 1 && !end.seen.contains("Fill"), "{}", end.seen);
}

#[tokio::test(start_paused = true)]
async fn a_password_that_the_site_refused_is_not_written_again() {
    let world = world(&["sorunlu"]);
    let end = run(&world, ENTRIES, Owner::Yes, &[&[OPEN, FILL_NAME, FILL_PASSWORD, "tap \"Hesabım\"", "look"], &[FILL_PASSWORD], &["fail \"olmadı\""]]).await;
    assert_eq!((world.facts().len(), end.cards.len(), end.seen.matches("op: Fill").count()), (1, 1, 2), "{:?}", world.facts());
    assert!(end.asked[2].contains("there is no second time"), "{}", end.asked[2]);
    keeps_it(&end);
}

#[tokio::test(start_paused = true)]
async fn his_own_data_goes_where_he_has_seen_that_it_goes_and_reads_as_filled() {
    let world = world(&[]);
    let end = run(&world, ENTRIES, Owner::Yes, &[STREET_THERE, &["done \"Yazdım.\""]]).await;
    assert_eq!((end.cards.len(), end.cards[0].place.as_str()), (1, "kargo.example"));
    assert!(end.asked[1].contains("field \"Sokak ve numara\" = (filled)"), "{}", end.asked[1]);
    keeps_it(&end);
}

#[tokio::test(start_paused = true)]
async fn a_password_goes_into_no_other_field() {
    let world = world(&[]);
    let end = run(&world, ENTRIES, Owner::Yes, &[&[OPEN, "fill \"Üye adı\" \"Mercan Market\" \"parola\""], &["fill \"Parola\" \"Mercan Market\" \"kullanıcı adı\""], &["fail \"olmadı\""]]).await;
    assert!(end.cards.is_empty() && !end.seen.contains("Fill"), "{}", end.seen);
}

#[tokio::test(start_paused = true)]
async fn without_an_entry_everything_is_as_before() {
    let world = world(&[]);
    let end = run(&world, "[]", Owner::Yes, &[&[OPEN, FILL_PASSWORD], &["need login \"Mercan'a giriş yap\""]]).await;
    assert!(!end.asked[0].contains("vault") && end.asked[1].contains("end with need login"), "{:?}", end.asked);
    assert!(end.cards.is_empty() && end.last["type"] == "rests", "it is left to him: {}", end.last);
}

#[tokio::test(start_paused = true)]
async fn whoever_asks_the_hands_for_the_vault_gets_nothing() {
    let world = world(&[]);
    let mut hands = world.phone(&Fate::new(&[]));
    let field = freefall::ax::ObjectRef { pid: 1, id: 1, is_app: false };
    let reply = freefall::alone::perform(&mut hands, BridgeOp::Fill { field, entry: "Mercan Market".into(), part: "parola".into() }, phone::HOME).await;
    assert!(matches!(reply, BridgeReply::Error { .. }), "a Mac sends its lines to the tunnel, which has no vault: {reply:?}");
}
