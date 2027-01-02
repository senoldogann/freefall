//! What he has added to a request, looked at and used by the real Claude. Run with: cargo test --features live-eval --test added -- --ignored --nocapture
//! The receipt is invented (`added/receipt.jpg`).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use freefall::afar::Afar;
use freefall::agent::{Agent, Outcome, Start, Task};
use freefall::brain::{Brain, Thinker};
use freefall::companion::{Attachment, FromApp};
use freefall::consent::Consent;
use freefall::core::atlas::{Atlas, Told};
use freefall::core::catalog::Catalog;
use freefall::core::guard::{Limits, Mode};
use freefall::core::numbers::Numbers;
use freefall::core::prompt;
use freefall::core::provider::SONNET;
use freefall::here::desk::Desk;
use freefall::jobs::Book;
use freefall::seal::Seal;
use freefall::serve::beside::{Asked, Beside, MOST};
use freefall::store::{Layouts, Passing, Plans};
use tokio::sync::watch;

const WORDS: &str = "Bunda ne kadar ödenecek?";
const TOTAL: &str = "144,50";

#[tokio::test]
#[ignore = "asks the real Claude"]
async fn he_hears_what_is_to_be_paid_on_a_receipt() {
    freefall::log::start();
    let (thinker, desk) = (Thinker::plan(SONNET), Arc::new(Desk::default()));
    desk.turn().lay_out(Passing::default());
    let mut beside = Beside::new(&desk, (PathBuf::new(), Seal::new(&[7; 32])), |_| unreachable!("nothing is begun beside"));
    beside.is_heard_by(|_, _| true, Vec::new(), Some(MOST));
    let attachment = Some(Attachment { pictures: vec![BASE64.encode(include_bytes!("added/receipt.jpg"))], text: String::new() });
    let asked = Asked::of(&FromApp::Task { chat: None, before: Vec::new(), id: "receipt".into(), text: WORDS.into(), is_called: true, by_phrase: false, waited_ms: 0, attachment }).expect("a request");
    let start = Instant::now();
    assert!(beside.has_it_read(&asked, &thinker));
    let read = beside.reads.recv().await.expect("somebody looks");
    println!("looked at in {:.1} s, whoever looks started with it", start.elapsed().as_secs_f64());
    beside.has_read(read);
    let seen = beside.comes_up().and_then(|asked| asked.attachment).expect("it was read").text;
    println!("{seen}");
    assert!(seen.contains(TOTAL));
    // whoever does the request is there already, as in the service
    let mut mind = Brain::start(&thinker, prompt::system());
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    let (start, mut jobs, catalog) = (Instant::now(), Passing::default(), Catalog::default());
    let (_stop, stopped) = watch::channel(false);
    let task = Task {
        request: WORDS, words: WORDS, plans: &mut Plans::none(), layouts: &mut Layouts::none(), facts: Vec::new(), before: prompt::attached(&seen), way: String::new(), atlas: &Atlas::default(), numbers: &mut Numbers::default(),
        told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None }, consent: Consent { mode: Mode::Smart, judge: None, owner: None },
        book: Book::new(&mut jobs, "receipt", WORDS, None), hands: None, web: None, vault: &[], stopped,
    };
    let report = Agent::run(&mut Afar, &mut mind, &catalog, task, Start::Blank, &|_| {}).await.expect("an answer");
    println!("answered {:.1} s later: {:?}", start.elapsed().as_secs_f64(), report.outcome);
    assert!(matches!(&report.outcome, Outcome::Answer(text) if text.contains(TOTAL)));
}
