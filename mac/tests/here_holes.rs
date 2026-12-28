//! What the app asks again after it has ended, and an app that has ended before the question comes. Run against `feat/agent-without-a-mac`.

#[allow(dead_code, reason = "phone.rs needs the rest of it")]
mod phone;

use std::time::Duration;

use freefall::brain::BrainError;
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::companion::{FromApp, ToApp};
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::here::{Line, Shelf, Wish, carry_out};
use freefall::jobs::Lasting;
use freefall::ports::{Device, Mind};
use freefall::store::{Keep, Passing};
use phone::request::Voice;
use phone::{Fate, World};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::Instant;

fn apps() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![app("com.spotify.client", "Spotify"), app("net.whatsapp.WhatsApp", "WhatsApp"), app("com.apple.mobiletimer", "Saat"), app("com.apple.mobilenotes", "Notlar")])
}

/// What goes wrong, at the operation of the hands with this number. A keyboard that is let go is not counted: nobody waits for that.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Trouble {
    Nothing,
    /// The app answers this operation and hangs up right after.
    HangUpAfter(usize),
}

/// What the app has seen.
#[derive(Debug, Default)]
struct Seen {
    lines: Vec<Value>,
    ops: usize,
}

fn sent(to: &mpsc::UnboundedSender<FromApp>, line: &Value) {
    let line = serde_json::from_str::<FromApp>(&line.to_string()).expect("a line of the app");
    // it may be over by then
    let _ = to.send(line);
}

/// The app: its hands, and no owner for what would be asked after it has hung up.
async fn attend(world: &World, mut from: mpsc::UnboundedReceiver<ToApp>, to: mpsc::UnboundedSender<FromApp>, trouble: Trouble) -> Seen {
    let (mut hands, mut seen) = (world.phone(&Fate::new(&[])), Seen::default());
    while let Some(message) = from.recv().await {
        let line: Value = serde_json::from_str(&serde_json::to_string(&message).expect("written")).expect("read");
        seen.lines.push(line.clone());
        match line["type"].as_str() {
            Some("bridge") => {
                let op: BridgeOp = serde_json::from_value(line["op"].clone()).expect("an operation");
                let at = if op == BridgeOp::LetGo { usize::MAX } else { seen.ops };
                seen.ops += usize::from(op != BridgeOp::LetGo);
                let reply = match op {
                    BridgeOp::IsLocked => BridgeReply::Bool { value: false },
                    BridgeOp::Apps => BridgeReply::Apps { apps: hands.apps().await.expect("apps") },
                    op => freefall::alone::perform(&mut hands, op, phone::HOME).await,
                };
                sent(&to, &json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
                if trouble == Trouble::HangUpAfter(at) {
                    return seen;
                }
            }
            Some("order") => sent(&to, &json!({ "type": "did", "id": line["id"], "is_done": true, "text": "Kuruldu." })),
            _ => {}
        }
    }
    seen
}

/// How a request ended: the one last line, and what came before it.
#[derive(Debug)]
struct End {
    kind: String,
    text: String,
    seen: Seen,
}

struct Request<'a> {
    wish: Wish<'a>,
    mode: Mode,
    lasting: Lasting,
    trouble: Trouble,
}

fn said(words: &str) -> Request<'_> {
    Request { wish: Wish { id: "a1", words, is_called: true, by_phrase: false }, mode: Mode::Smart, lasting: Lasting::Kept, trouble: Trouble::Nothing }
}

async fn done<M: Mind>(world: &World, request: &Request<'_>, mind: &mut M, book: &mut dyn Keep) -> End {
    let (tell, from) = mpsc::unbounded_channel();
    let (to, mut incoming) = mpsc::unbounded_channel();
    let start = Instant::now();
    let clock = || start.elapsed();
    let work = async {
        let outgoing = tell;
        carry_out(&request.wish, request.mode, &apps(), mind, Shelf { jobs: book, lasting: request.lasting }, Line { incoming: &mut incoming, outgoing: &outgoing }, &clock).await
    };
    let (last, seen) = tokio::join!(work, attend(world, from, to, request.trouble));
    let last: Value = serde_json::from_str(&serde_json::to_string(&last).expect("written")).expect("read");
    let is_last = |line: &Value| ["done", "answer", "failed"].contains(&line["type"].as_str().unwrap_or_default());
    assert!(is_last(&last) && !seen.lines.iter().any(is_last), "exactly one last line: {last}, {:?}", seen.lines);
    let mut ops = seen.lines.iter().filter(|line| line["type"] == "bridge");
    assert!(matches!(request.trouble, Trouble::HangUpAfter(_)) || ops.next_back().is_none_or(|line| line["op"]["op"] == "let_go"), "our keyboard would stay");
    End { kind: last["type"].as_str().unwrap_or_default().into(), text: last["text"].as_str().unwrap_or_default().into(), seen }
}

/// Takes its time to think, as a model over the network does.
struct Slow(Voice);

impl Mind for Slow {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        tokio::time::sleep(Duration::from_secs(8)).await;
        self.0.ask(message, picture).await
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        self.0.next_line().await
    }
}

/// Longer than the whole request takes, and shorter than a question waits for somebody who is not there.
const SOON: Duration = Duration::from_secs(15);

/// The app is gone and its book with it (iOS ended it), so the same request is asked again. The model names the same alarm a little
/// differently: `known_order` would have told the old number again, but it is in the book that is gone.
#[tokio::test(start_paused = true)]
async fn an_alarm_named_another_way_is_not_made_twice_when_the_book_is_lost() {
    let request = Request { lasting: Lasting::Lost, ..said("Sabah yediye alarm kur") };
    let first = done(&World::new(), &request, &mut Voice::new(&["alarm \"06:41\""]), &mut Passing::default()).await;
    let second = done(&World::new(), &request, &mut Voice::new(&["alarm \"06:41\" \"Sabah\""]), &mut Passing::default()).await;
    let orders = |end: &End| end.seen.lines.iter().filter(|line| line["type"] == "order").cloned().collect::<Vec<_>>();
    let (first, second) = (orders(&first), orders(&second));
    assert_eq!((first.len(), second.len()), (1, 1), "one alarm each time: {first:?}, {second:?}");
    assert_eq!(first[0]["id"], second[0]["id"], "the same alarm in other words is one alarm, and only the same number keeps it one: {first:?}, {second:?}");
}

/// The app answers the first look at the screen and is ended while the model still thinks. The next line needs the owner's yes, and it
/// is asked although nobody is there to hear it, so the request sits for the whole time an answer is waited for.
#[tokio::test(start_paused = true)]
async fn a_question_is_not_waited_for_after_the_app_has_hung_up() {
    let world = World::new();
    let start = Instant::now();
    let mut mind = Slow(Voice::new(&["switch \"El Feneri\" on", "fail \"Yapmadım.\""]));
    let request = Request { mode: Mode::Ask, trouble: Trouble::HangUpAfter(1), ..said("Feneri aç") };
    let end = done(&world, &request, &mut mind, &mut Passing::default()).await;
    assert!(end.kind == "failed" && end.text.contains("Bir aksilik") && !world.is_on("El Feneri"), "{end:?}");
    assert!(start.elapsed() < SOON, "the app was gone before the question, yet the request waited {:?}: {end:?}", start.elapsed());
}
