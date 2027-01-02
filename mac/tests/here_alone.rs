//! What a request costs that is alone: how long it takes by a clock that passes only while somebody waits, how often the phone and whoever thinks are asked. The numbers were
//! taken on 2027-01-02, before several could be done at once, so none of that may make one that is alone slower.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::time::Duration;

use freefall::brain::BrainError;
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::companion::{FromApp, ToApp};
use freefall::consent::Inquiry;
use freefall::core::atlas::Atlas;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::core::order::Order;
use freefall::here::{Line, Minds, Planning, Shelf, Wish, carry_out};
use freefall::jobs::Lasting;
use freefall::ports::{Device, Mind};
use freefall::store::Passing;
use freefall::web::{Found, Question, Web};
use phone::{Fate, World};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::Instant;

type Lines = &'static [&'static str];

fn apps() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![app("com.apple.mobilesafari", "Safari"), app("com.spotify.client", "Spotify"), app("net.whatsapp.WhatsApp", "WhatsApp"), app("com.apple.mobiletimer", "Saat"), app("com.apple.mobilenotes", "Notlar")])
}

/// Takes a second for every thought, and counts them. To each question it says the next of its answers, and whoever is made anew for a part says what belongs to that.
struct Thinks {
    plain: &'static [Lines],
    parts: &'static [(&'static str, Lines)],
    turn: usize,
    said: Lines,
    lines: std::slice::Iter<'static, &'static str>,
    asked: std::rc::Rc<std::cell::Cell<usize>>,
}

impl Mind for Thinks {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.asked.set(self.asked.get() + 1);
        tokio::time::sleep(Duration::from_secs(1)).await;
        let mine = message.lines().find(|line| line.contains("YOUR PART")).unwrap_or_default();
        let part = self.parts.iter().find(|(goal, _)| mine.contains(goal)).map(|(_, lines)| *lines);
        // shown the page once more after the last line, it says that line again
        self.said = part.or_else(|| self.plain.get(self.turn).copied().filter(|_| self.turn == 0 || self.plain.len() > 1)).unwrap_or(&self.said[self.said.len().saturating_sub(1)..]);
        self.lines = self.said.iter();
        self.turn += 1;
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        Ok(self.lines.next().map(|line| (*line).to_owned()))
    }
}

fn searching() -> Web {
    let (web, mut questions) = mpsc::unbounded_channel::<Question>();
    tokio::spawn(async move {
        while let Some(question) = questions.recv().await {
            tokio::time::sleep(Duration::from_secs(5)).await;
            drop(question.reply.send(Ok(Found { text: "Maç cumartesi 20.00'de.".into(), sources: Vec::new() })));
        }
    });
    web
}

/// Milliseconds, questions to the phone without those that nobody waits for, and thoughts.
async fn cost(words: &str, plain: &'static [Lines], parts: &'static [(&'static str, Lines)]) -> (String, u128, usize, usize) {
    let world = World::new();
    world.open(&["com.apple.mobiletimer"]);
    let (tell, mut from) = mpsc::unbounded_channel::<ToApp>();
    let (to, mut incoming) = mpsc::unbounded_channel::<FromApp>();
    let start = Instant::now();
    let (asked, catalog, atlas, clock) = (std::rc::Rc::<std::cell::Cell<usize>>::default(), apps(), Atlas::default(), || start.elapsed());
    let wish = Wish { id: "a1", words, is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO };
    let work = async {
        let outgoing = tell;
        let mut book = Passing::default();
        let mut maker = || Some(Thinks { plain, parts, turn: 0, said: &[], lines: [].iter(), asked: asked.clone() });
        let minds = Minds { web: Some(searching()), ..Minds::alone(&mut maker) };
        let shelf = Shelf { jobs: &mut book, lasting: Lasting::Kept, planning: Planning::default(), layouts: None, habits: &[], facts: &[], ways: &[], atlas: &atlas, memory: None };
        let last = carry_out(&wish, Mode::Smart, &catalog, minds, shelf, Line { incoming: &mut incoming, outgoing: &outgoing, turns: &phone::alone() }, &clock).await.last;
        (last, start.elapsed())
    };
    let app = async {
        let (mut hands, mut ops) = (world.phone(&Fate::new(&[])), 0);
        let sent = |line: Value| drop(to.send(serde_json::from_value::<FromApp>(line).expect("a line of the app")));
        while let Some(message) = from.recv().await {
            let line = serde_json::to_value(&message).expect("written");
            match line["type"].as_str() {
                Some("bridge") => {
                    let op: BridgeOp = serde_json::from_value(line["op"].clone()).expect("an operation");
                    ops += usize::from(op != BridgeOp::LetGo);
                    let reply = match op {
                        BridgeOp::IsLocked => BridgeReply::Bool { value: false },
                        BridgeOp::Apps => BridgeReply::Apps { apps: hands.apps().await.expect("apps") },
                        op => freefall::alone::perform(&mut hands, op, phone::HOME).await,
                    };
                    sent(json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
                }
                Some("order") => {
                    let order: Order = serde_json::from_value(line["order"].clone()).expect("an order");
                    drop(world.carry_out(&Fate::new(&[]), line["id"].as_str().unwrap_or_default(), &order).await);
                    sent(json!({ "type": "did", "id": line["id"], "is_done": true, "text": "Kuruldu." }));
                }
                Some("ask") => {
                    let inquiry: Inquiry = serde_json::from_value(line).expect("a question");
                    sent(json!({ "type": "consent", "about": inquiry.id(), "is_given": true }));
                }
                _ => {}
            }
        }
        ops
    };
    let ((last, took), ops) = tokio::join!(work, app);
    let last = serde_json::to_value(&last).expect("written");
    (format!("{} {}", last["type"].as_str().unwrap_or_default(), last["text"].as_str().unwrap_or_default()), took.as_millis(), ops, asked.get())
}

const MESSAGE: Lines = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""];
const TWO_PARTS: Lines = &["part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"", "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\""];
const PARTS: &[(&str, Lines)] = &[
    ("Notlar'a Zeynep için not yaz", &["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Metin\" \"Zeynep için not\"", "done \"Notu yazdım.\""]),
    ("Saat'e 14:00 alarmı kur", &["alarm \"2099-12-26 14:00\"", "done \"Alarmı kurdum.\""]),
];

#[tokio::test(start_paused = true)]
async fn a_request_that_is_alone_is_as_quick_as_before_there_could_be_three() {
    let found = [
        cost("WhatsApp'tan Ali'ye geliyorum yaz", &[MESSAGE], &[]).await,
        cost("Spotify'ı aç", &[], &[]).await,
        cost("Sonraki maçı araştır", &[&["web \"=\""]], &[]).await,
        cost("Burada ne yazıyor", &[&["answer \"Bir alarm.\""]], &[]).await,
        cost("06:41 alarmını göster, sonra notlarıma bak", &[&["tap \"06:41\"", "look"], &["open \"Notlar\"", "read down 5"], &["answer \"İki not.\""]], &[]).await,
        cost("Zeynep için not yaz ve 14:00 alarm kur", &[TWO_PARTS], PARTS).await,
        cost("On dakika sonra çal", &[&["timer \"600\""]], &[]).await,
    ];
    let before = [
        ("done Yazdım.", 2222, 12, 1),
        ("done Spotify açık.", 262, 2, 0),
        ("answer Maç cumartesi 20.00'de.", 6036, 2, 1),
        ("answer Bir alarm.", 1036, 2, 1),
        ("answer İki not.", 3826, 7, 3),
        ("done Notu yazdım. Alarmı kurdum.", 5986, 21, 4),
        ("done Kuruldu.", 1036, 2, 1),
    ];
    assert_eq!(found, before.map(|(last, took, ops, thoughts)| (last.to_owned(), took, ops, thoughts)));
}
