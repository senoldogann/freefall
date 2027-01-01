//! The phone made of a browser, without a model: a scripted mind buys something in the shop, answers the quiz to its end and reads the text to its last
//! line, through the same `Agent` as on the iPhone. Skipped, with a word, where there is no Node with Playwright and a browser:
//! NODE_PATH=$(npm root -g) cargo test --test browser_phone -- --nocapture

mod browser;
#[allow(dead_code, reason = "the jobs need more of it")]
mod phone;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use browser::{BrowserPhone, Net};
use freefall::agent::{Agent, Event, Outcome, Proof, Start, Task};
use freefall::brain::BrainError;
use freefall::bridge::{BridgeDevice, BridgeSender};
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::core::inquiry::Inquiry;
use freefall::core::job::{self, Job};
use freefall::core::action::Direction;
use freefall::core::numbers::Numbers;
use freefall::core::screen::{self, Screen};
use freefall::jobs::Book;
use freefall::ports::{Device, Mind};
use freefall::seal::Seal;
use freefall::store::{Layouts, Passing, Plans};
use futures_util::StreamExt;
use phone::request::{Team, carry_out_on};
use tokio::sync::{mpsc, watch};

/// What it writes for what it is told.
type Script = fn(&str) -> &'static [&'static str];
/// The same with something of its own in it.
type Writes = Box<dyn Fn(&str) -> &'static [&'static str] + Send>;

struct Scripted {
    script: Writes,
    asked: Vec<String>,
    coming: Vec<&'static str>,
    /// The pictures that came several at a time.
    pictures: Vec<Vec<u8>>,
}

impl Mind for Scripted {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.asked.push(message.to_owned());
        assert!(self.asked.len() < 200, "it goes round in circles:\n{}", self.asked.join("\n---\n"));
        self.coming = (self.script)(message).iter().rev().copied().collect();
        Ok(())
    }

    async fn ask_with_pictures(&mut self, message: &str, pictures: &[&[u8]]) -> Result<(), BrainError> {
        self.pictures.extend(pictures.iter().map(|picture| picture.to_vec()));
        self.ask(message, None).await
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        Ok(self.coming.pop().map(str::to_owned))
    }
}

struct Went {
    outcome: Outcome,
    asked: Vec<String>,
    pictures: Vec<Vec<u8>>,
    /// What the owner was asked. He says yes to all of it.
    cards: Vec<Inquiry>,
    receipt: String,
    /// How often the page was pushed on by a screen.
    pushes: u64,
}

fn pages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/browser/pages")
}

/// `None` where there is no browser.
async fn open(folder: &Path, start: &str) -> Option<BrowserPhone> {
    match BrowserPhone::open_at(folder, start, Net::Home).await {
        Ok(phone) => Some(phone),
        Err(why) => {
            println!("skipped, there is no browser: {why}");
            None
        }
    }
}

async fn run(start: &str, words: &str, script: Script) -> Option<Went> {
    run_in(&pages(), start, words, script).await
}

async fn run_in(folder: &Path, start: &str, words: &str, script: Script) -> Option<Went> {
    run_with(folder, start, words, Box::new(script)).await
}

async fn run_with(folder: &Path, start: &str, words: &str, script: Writes) -> Option<Went> {
    run_far(folder, start, words, script, Duration::ZERO, None).await
}

/// The same with the phone this far away. With a `proof` nothing is done, and it is looked whether something was.
async fn run_far(folder: &Path, start: &str, words: &str, script: Writes, lag: Duration, proof: Option<&Proof>) -> Option<Went> {
    let mut phone = open(folder, start).await?;
    phone.answers_after(lag);
    let (catalog, seal) = (phone::catalog(), Seal::new(&[7; 32]));
    let (mut plans, mut layouts) = (Plans::load_from(&phone::nowhere(), &seal).expect("no plans"), Layouts::load_from(&phone::nowhere(), &seal).expect("nothing kept"));
    let (mut jobs, mut mind) = (Passing::default(), Scripted { script, asked: Vec::new(), coming: Vec::new(), pictures: Vec::new() });
    let (_stop, stopped) = watch::channel(false);
    let (owner, mut questions) = mpsc::unbounded_channel();
    let task = Task {
        numbers: &mut Numbers::default(),
        request: words, words, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(),
        limits: Limits { may_change: proof.is_none(), apps: None }, consent: Consent { mode: Mode::Smart, judge: None::<&mut Judge<Scripted>>, owner: Some(owner) }, book: Book::new(&mut jobs, "a1", words, None), hands: None, web: None, vault: &[], stopped,
    };
    let yes = tokio::spawn(async move {
        let mut cards = Vec::new();
        while let Some((card, reply)) = questions.recv().await {
            cards.push(card);
            let _ = reply.send(true);
        }
        cards
    });
    let tell = |event: Event| {
        if let (Event::Step { named, ms, problem, .. }, true) = (event, std::env::var("REPLAY").is_ok()) {
            println!("{ms:>6.0} ms {named} | {}", problem.unwrap_or_default());
        }
    };
    let begun = std::time::Instant::now();
    let work = async {
        match proof {
            Some(proof) => Agent::prove(&mut phone, &mut mind, &catalog, task, proof, &tell).await,
            None => Agent::run(&mut phone, &mut mind, &catalog, task, Start::Blank, &tell).await,
        }
    };
    let report = tokio::time::timeout(Duration::from_secs(240), work).await.expect("it ends").expect("a report");
    let takes = begun.elapsed();
    // the sender went with the task, so he has been asked everything
    let cards = yes.await.expect("every card");
    let at = phone.whereabouts();
    println!("--- what the agent is told of {start} at first:\n{}\n", mind.asked.first().map_or("", String::as_str));
    println!("--- in {}, ended on {} ({}) after {} pages, {takes:.2?} and {} questions\n", phone.engine, at.title, at.url, at.loads, at.questions);
    let receipt = phone.receipt().await.expect("a receipt");
    Some(Went { outcome: report.outcome, asked: mind.asked, pictures: mind.pictures, cards, receipt, pushes: at.pushes })
}

/// The lines of an earlier run in the arena once more, without a model, to see how long each of them takes: REPLAY=file with one line in each row. What a reading
/// brings is waited for, as the model did.
#[tokio::test]
#[ignore = "wants the lines of a run"]
async fn the_lines_of_a_run_again() {
    static LINES: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(|| {
        let file = std::env::var("REPLAY").expect("REPLAY=file");
        let lines = std::fs::read_to_string(&file).expect("the lines").lines().map(|line| &*line.to_owned().leak()).collect::<Vec<_>>();
        [lines, vec!["done \"Oldu.\""]].concat()
    });
    static AT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let script: Script = |_| {
        let at = AT.load(std::sync::atomic::Ordering::SeqCst).min(LINES.len() - 1);
        let end = LINES[at..].iter().position(|line| line.starts_with("read")).map_or(LINES.len(), |found| at + found + 1);
        AT.store(end, std::sync::atomic::Ordering::SeqCst);
        &LINES[at..end]
    };
    let arena = Path::new(env!("CARGO_MANIFEST_DIR")).join("../benchmark/arena");
    run_in(&arena, "index.html", "Do the same once more.", script).await;
}

/// A purchase over three forms, each on a page of its own.
const PURCHASE: Script = |_| {
    &[
        r#"tap "Add Blue mug""#, r#"tap "Add Blue mug""#, r#"tap "Add Clay teapot""#, r#"tap "Basket""#, r#"tap "Go to checkout""#,
        r#"type "Name" "Robin Sample""#, r#"type "City" "Kerrin""#, r#"tap "Continue to delivery""#, r#"tap "Express delivery""#,
        r#"tap "Continue to the last step""#, r#"tap "Pay 57 euros""#, r#"expect "Your order is placed""#, r#"done "Bought.""#,
    ]
};

#[tokio::test]
async fn something_is_bought_in_the_shop() {
    let words = "Buy two blue mugs and the clay teapot for Robin Sample in Kerrin, express delivery, and pay.";
    let Some(went) = run("shop.html", words, PURCHASE).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert!(went.receipt.contains("Order placed: 2 x Blue mug, 1 x Clay teapot. Express delivery. To Robin Sample, Kerrin. Total 57 euros."), "{}", went.receipt);
}

#[tokio::test]
async fn the_quiz_is_answered_to_its_end() {
    let script: Script = |_| {
        &[
            r#"tap "56""#, r#"tap "Pacific""#, r#"tap "Next page""#, r#"tap "11""#, r#"tap "13""#, r#"type "Your answer" "H2O""#,
            // the keyboard covers the button, and by its name the bar's "Next" would be taken for it
            r#"tap "Done""#, r#"tap "Next page""#,
            r#"tap "366""#, r#"tap "Green""#, r#"tap "Hand in""#, r#"expect "Handed in""#, r#"done "Handed in.""#,
        ]
    };
    let Some(went) = run("quiz.html", "Answer all six questions of this quiz and hand it in.", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert!(went.receipt.contains("Quiz handed in: 6 of 6 right."), "{}", went.receipt);
}

/// Over mobile data every answer of the phone takes more than a tenth of a second.
#[tokio::test]
async fn a_purchase_over_several_forms_is_done_on_a_phone_that_is_far_away() {
    let Some(went) = run_far(&pages(), "shop.html", "Buy two blue mugs and the clay teapot for Robin Sample in Kerrin, express delivery, and pay.", Box::new(PURCHASE), Duration::from_millis(120), None).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert!(went.receipt.contains("Order placed: 2 x Blue mug, 1 x Clay teapot. Express delivery. To Robin Sample, Kerrin. Total 57 euros."), "{}", went.receipt);
}

#[tokio::test]
async fn the_text_is_read_to_its_last_line() {
    let script: Script = |message| {
        if message.contains("the word is sent") || message.contains(r#"expect "The word is sent": ok"#) {
            &[r#"done "Sent.""#]
        } else if message.contains("its last word is LANTERN") {
            &[r#"type "The word of the last line" "LANTERN""#, r#"tap "Send the word""#, r#"expect "The word is sent""#, r#"done "Sent.""#]
        } else {
            &["read down 5"]
        }
    };
    let Some(went) = run("text.html", "Read this book to its end, type the word of its last line into the box and send it.", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert!(went.receipt.contains("Word sent: LANTERN"), "{}", went.receipt);
    // every day of the book was told to whoever thinks, so nothing was skipped on the way
    let told = went.asked.join("\n");
    let unseen: Vec<usize> = (1..=62).filter(|day| !told.contains(&format!("Day {day}. "))).collect();
    assert!(unseen.is_empty(), "never shown: {unseen:?}");
}

/// A folder with one page of the test's own, beside what every page needs.
async fn run_on(name: &str, html: &str, words: &str, script: Script) -> Option<Went> {
    run_page(name, html, words, Box::new(script)).await
}

async fn run_page(name: &str, html: &str, words: &str, script: Writes) -> Option<Went> {
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    for needed in ["page.js", "receipt.html", "style.css"] {
        std::fs::copy(pages().join(needed), folder.join(needed)).expect("copied");
    }
    std::fs::write(folder.join(name), html).expect("written");
    let went = run_with(&folder, name, words, script).await;
    std::fs::remove_dir_all(&folder).expect("removed");
    went
}

/// On the web a headline leads to its story and the name of a thing to the thing, and a question of a FAQ opens its answer: links and buttons that are headings, too. Until
/// 2026-12-30 they were told as the title of a page, and a press on one was said to be done without being carried out.
#[tokio::test]
async fn a_heading_that_leads_somewhere_is_pressed() {
    let shop = r#"<title>Lamps</title><h1>Lamps</h1><ul><li><a href="lamp.html"><span aria-hidden="true">H</span><h3>Daylight work lamp</h3></a><p>99.00</p></li></ul>
<h2><button onclick="note('answer opened'); back.hidden = false">Can I send it back?</button></h2><p id="back" hidden>Within 30 days.</p>"#;
    let script: Script = |message| {
        if message.contains("1600 lumens") {
            &[r#"done "It is there.""#]
        } else if message.contains(r#"title "Lamps""#) {
            &[r#"tap "Can I send it back?""#, r#"tap "Daylight work lamp""#, "look"]
        } else {
            &[r#"fail "Nothing opened.""#]
        }
    };
    let Some(went) = run_through(&[("lamps.html", shop), ("lamp.html", "<title>Lamp</title><h1>Daylight work lamp</h1><p>1600 lumens</p>")], "Open the lamp", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert!(went.receipt.contains("answer opened"), "{}", went.receipt);
    assert!(went.asked[0].contains(r#"link "Daylight work lamp""#) && went.asked[0].contains(r#"button "Can I send it back?""#) && !went.asked[0].contains(" = 3"), "{}", went.asked[0]);
}

/// Thirty patterns as big sites build them, each done with the lines of somebody who goes by what a person hears of the page. Whoever wrote them did not know how pages are read here.
/// What the page kept counts, once and no more: where the words that say so stand below the edge of the screen, nobody has seen them. ONLY=name does those with this in their name.
#[tokio::test(flavor = "multi_thread")]
async fn patterns_of_real_pages_are_done_by_their_names() {
    #[derive(serde::Deserialize)]
    struct Pattern {
        name: String,
        lines: Vec<String>,
        kept: String,
    }
    let all = std::fs::read_to_string(pages().join("patterns.json")).expect("the patterns");
    let only = std::env::var("ONLY").unwrap_or_default();
    let patterns = serde_json::from_str::<Vec<Pattern>>(&all).expect("a list").into_iter().filter(|pattern| pattern.name.contains(&only));
    let wrong: Vec<String> = futures_util::stream::iter(patterns).map(|Pattern { name, lines, kept }| async move {
        let lines: &'static [&'static str] = lines.into_iter().chain(["done \"Done.\"".to_owned()]).map(|line| &*line.leak()).collect::<Vec<_>>().leak();
        let is_begun = std::sync::atomic::AtomicBool::new(false);
        // before it may say that something for others is done it is shown the page once more, and whatever does not fit ends it
        let script = move |told: &str| match is_begun.swap(true, std::sync::atomic::Ordering::SeqCst) {
            false => lines,
            true if told.contains(r#"done "Done.": ok"#) => &[r#"done "Done.""#][..],
            true => &[r#"fail "No.""#][..],
        };
        let went = run_with(&pages(), "patterns.html", "Do this on the page.", Box::new(script)).await?;
        let is_right = went.receipt.matches(&kept).count() == 1;
        let told = went.asked.get(1).map_or("nothing was refused", String::as_str);
        (!is_right).then(|| format!("{name}: {:?}, kept: {:?}\n{}\n", went.outcome, went.receipt, told.chars().take(700).collect::<String>()))
    }).buffer_unordered(5).filter_map(std::future::ready).collect().await;
    assert!(wrong.is_empty(), "{} do not work:\n{}", wrong.len(), wrong.join("\n"));
}

/// Three steps under the same names on one page that writes itself anew: for a moment after its button the old step is still there, with another word on the
/// button, or drawn anew with what was typed.
const FORM_IN_STEPS: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Form</title>
<main></main>
<script>
function note(line) { localStorage.setItem("done", JSON.stringify([...JSON.parse(localStorage.getItem("done") ?? "[]"), line])) }
let step = 1;
const main = document.querySelector("main"), field = () => main.querySelector("input");
function show() { main.innerHTML = step > 3 ? "<p>All sent.</p>" : `<h1>Step ${step} of 3</h1><label>Answer <input></label><button onclick="send(this)">Continue</button>` }
function send(button) {
  const typed = field().value;
  note(`step ${step} got '${typed}'`);
  if (REDRAWN) { show(); field().value = typed; button = main.querySelector("button") }
  button.textContent = "Sending";
  setTimeout(() => { step++; show() }, TAKES);
}
show();
</script>"#;

/// The first of these lost what was meant for its second and third step when no page of the web was waited for, and said that it was done (2026-12-31).
#[tokio::test(flavor = "multi_thread")]
async fn a_form_in_steps_on_one_page_gets_every_answer_in_its_own_step() {
    const LINES: &[&str] = &[r#"type "Answer" "one""#, r#"tap "Continue""#, r#"type "Answer" "two""#, r#"tap "Continue""#, r#"type "Answer" "three""#, r#"tap "Continue""#, r#"expect "All sent.""#, r#"done "Sent.""#];
    // goes on with the step that is on the screen, as whoever thinks does
    let script: Script = |message| {
        let step = ["Step 1 of 3", "Step 2 of 3", "Step 3 of 3", "All sent."].iter().enumerate().filter_map(|(step, title)| message.rfind(title).map(|at| (at, step))).max();
        step.map_or(&["look"], |(_, step)| &LINES[2 * step..])
    };
    for (redrawn, takes, lag) in [("false", 400, 0), ("false", 800, 40), ("true", 400, 0)] {
        let page = FORM_IN_STEPS.replace("REDRAWN", redrawn).replace("TAKES", &takes.to_string());
        let folder = phone::nowhere();
        std::fs::create_dir_all(&folder).expect("a folder");
        for needed in ["page.js", "receipt.html", "style.css"] {
            std::fs::copy(pages().join(needed), folder.join(needed)).expect("copied");
        }
        std::fs::write(folder.join("steps.html"), page).expect("written");
        let went = run_far(&folder, "steps.html", "Do the three steps.", Box::new(script), Duration::from_millis(lag), None).await;
        std::fs::remove_dir_all(&folder).expect("removed");
        let Some(went) = went else { return };
        assert!(matches!(went.outcome, Outcome::Done(_)), "{redrawn} {takes} {lag}: {:?}\n{}", went.outcome, went.asked.join("\n---\n"));
        assert_eq!(went.receipt, "Receipt\nstep 1 got 'one'\nstep 2 got 'two'\nstep 3 got 'three'", "{redrawn} {takes} {lag}");
    }
}

/// Pages of the test's own that lead to each other, beside what every page needs. The first one is opened.
async fn run_through(files: &[(&str, &str)], words: &str, script: Script) -> Option<Went> {
    const HEAD: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><script>function note(line) { localStorage.setItem("done", JSON.stringify([...JSON.parse(localStorage.getItem("done") ?? "[]"), line])) }</script>"#;
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    for needed in ["page.js", "receipt.html", "style.css"] {
        std::fs::copy(pages().join(needed), folder.join(needed)).expect("copied");
    }
    for (name, body) in files {
        std::fs::write(folder.join(name), format!("{HEAD}{body}")).expect("written");
    }
    let went = run_in(&folder, files[0].0, words, script).await;
    std::fs::remove_dir_all(&folder).expect("removed");
    went
}

/// What a shop for practising showed on 2026-12-30: the heading is out of sight at the button, and below it stands the footer with a heading of its own.
const BASKET: &str = r#"<title>Basket</title>
<h1>Shopping cart</h1>
<p style="height: 900px">Fiction, 2 x 24.00</p>
<p>Smartphone, 1 x 100.00</p>
<h3>Estimate shipping</h3><p>Enter your destination to get a shipping estimate.</p>
<p>Sub-Total: 148.00</p><p>Tax: 0.00</p>
<button onclick="location.href = 'guest.html'">Checkout</button>
<h3>Information</h3><p><a href="basket.html">Shipping &amp; Returns</a></p>"#;
const AS_GUEST: &str = r#"<title>Sign in</title>
<h1>Welcome, Please Sign In!</h1>
<button onclick="location.href = 'confirm.html'">Checkout as Guest</button>
<label>Email <input></label><button>Log in</button>"#;
const LAST_STEP: &str = r#"<title>Checkout</title>
<h1>Confirm order</h1>
<p>Cash On Delivery</p><p>Order total: 148.00</p>
<button onclick="note('Order placed'); this.after('Your order has been successfully processed!')">Confirm</button>"#;

#[tokio::test]
async fn one_order_is_one_question() {
    let script: Script = |_| &[r#"scroll down"#, r#"tap "Checkout""#, r#"tap "Checkout as Guest""#, r#"tap "Confirm""#, r#"expect "successfully processed""#, r#"done "Ordered.""#];
    let files = [("basket.html", BASKET), ("guest.html", AS_GUEST), ("confirm.html", LAST_STEP)];
    let Some(went) = run_through(&files, "Order what is in my basket as a guest, cash on delivery.", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert!(went.receipt.contains("Order placed"), "{}", went.receipt);
    let asked: Vec<&str> = went.cards.iter().map(|card| card.content.as_str()).collect();
    assert!(matches!(asked[..], [last] if last.starts_with("Confirm") && last.contains("148.00")), "{asked:?}");
}

/// The other card of that day: under the button stands what the site says of itself.
const PAYMENT: &str = r#"<title>Payment</title>
<h1>Payment</h1>
<p>Cash on Delivery</p>
<button onclick="note('Checked'); this.after(' Payment was successful')">Check payment</button>
<p>This is a shop for practising. v2.5 | Built 2026-12-27 | Angular 20.0.5</p>"#;

#[tokio::test]
async fn the_day_a_site_was_built_is_not_on_the_card() {
    let script: Script = |_| &[r#"tap "Check payment""#, r#"expect "successful""#, r#"done "Checked.""#];
    let Some(went) = run_through(&[("payment.html", PAYMENT)], "Check the payment.", script).await else { return };
    let asked: Vec<(&str, &str)> = went.cards.iter().map(|card| (card.place.as_str(), card.content.as_str())).collect();
    // the browser of this test shows "localhost", which is no name of a site
    assert_eq!(asked, [("Payment, Safari", "Check payment")]);
}

/// Six paragraphs of a contract, each some 1,000 letters long, with something that matters at the very end of each, and a field for one of those words.
const CLAUSES: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Terms</title>
<main></main>
<label>The word <input id="word"></label><button onclick="note('Word sent: ' + word.value)">Send the word</button>
<script>
function note(line) { localStorage.setItem("done", JSON.stringify([...JSON.parse(localStorage.getItem("done") ?? "[]"), line])) }
const filler = "The tenant keeps the rooms in good order and tells the landlord of anything that is broken. ".repeat(11);
document.querySelector("main").innerHTML = ["AMBER", "BIRCH", "CEDAR", "DUNE", "LANTERN", "FERN"].map((word) => `<p>Clause ${word.toLowerCase()}. ${filler}The last word of this clause is ${word}.</p>`).join("");
</script>"#;

#[tokio::test]
async fn long_paragraphs_are_read_to_their_end() {
    let script: Script = |message| {
        if message.contains(r#"tap "Send the word": ok"#) {
            &[r#"done "Sent.""#]
        } else if message.contains("The last word of this clause is LANTERN.") {
            &[r#"type "The word" "LANTERN""#, r#"tap "Send the word""#, "look"]
        } else {
            &["read down 5"]
        }
    };
    let Some(went) = run_on("terms.html", CLAUSES, "Read the terms, type the last word of the fifth clause into the box and send it.", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert!(went.receipt.contains("Word sent: LANTERN"), "{}", went.receipt);
    let told = went.asked.join("\n");
    for word in ["AMBER", "BIRCH", "CEDAR", "DUNE", "LANTERN", "FERN"] {
        assert!(told.contains(&format!("The last word of this clause is {word}.")), "the end of the clause with {word} was never shown");
    }
    assert!(went.asked[0].contains("more letters]"), "what is cut says how much is missing: {}", went.asked[0]);
}

/// Six sheets of a document that was scanned: nothing on them is text. Each has a colour of its own, to be found again in the pictures.
const SCAN: &str = r##"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Scan</title>
<main></main>
<script>
for (const colour of ["#d00000", "#00a000", "#0000d0", "#d0a000", "#a000a0", "#00a0a0"]) {
  const sheet = document.createElement("canvas");
  sheet.width = 360; sheet.height = 560; sheet.style.display = "block";
  const ink = sheet.getContext("2d");
  ink.fillStyle = colour;
  ink.fillRect(60, 200, 240, 160);
  document.querySelector("main").append(sheet);
}
AFTER
</script>"##;

/// Of the colours of the sheets, those that no picture shows.
fn unseen(pictures: &[Vec<u8>]) -> Vec<[u8; 3]> {
    let pictures: Vec<_> = pictures.iter().map(|jpeg| image::load_from_memory(jpeg).expect("a jpeg").into_rgb8()).collect();
    let is_near = |one: &image::Rgb<u8>, other: [u8; 3]| one.0.iter().zip(other).all(|(one, other)| one.abs_diff(other) < 40);
    let colours = [[208, 0, 0], [0, 160, 0], [0, 0, 208], [208, 160, 0], [160, 0, 160], [0, 160, 160]];
    colours.into_iter().filter(|colour| !pictures.iter().any(|picture| picture.pixels().any(|pixel| is_near(pixel, *colour)))).collect()
}

#[tokio::test]
async fn a_document_without_text_is_pictured_to_its_end_in_one_go() {
    let script: Script = |message| if message.contains("pictures come with this") { &[r#"done "Read.""#] } else { &["picture down 10"] };
    let Some(went) = run_on("scan.html", &SCAN.replace("AFTER", ""), "Tell me what this document says.", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert_eq!(went.asked.len(), 2, "one thought to ask for the pictures and one with them: {}", went.asked.join("\n---\n"));
    assert!(went.asked[1].contains("There is nothing more below the last one."), "{}", went.asked[1]);
    assert_eq!(unseen(&went.pictures), Vec::<[u8; 3]>::new(), "in {} pictures", went.pictures.len());
    // each takes the phone a second, and half of what they showed was on the one before (2026-12-31)
    assert!(went.pictures.len() <= 8, "{}", went.pictures.len());
}

#[tokio::test]
async fn what_must_not_be_seen_further_down_is_not_pictured() {
    let script: Script = |message| if message.contains("pictures come with this") { &[r#"done "Read.""#] } else { &["picture down 10"] };
    let page = SCAN.replace("AFTER", r#"document.querySelector("main").insertAdjacentHTML("beforeend", '<label>Password <input type="password"></label><p style="height: 900px"></p>')"#);
    let Some(went) = run_on("locked.html", &page, "Tell me what this document says.", script).await else { return };
    assert!(went.asked.len() == 2 && went.asked[1].contains("there is a password on this page"), "{}", went.asked.join("\n---\n"));
    // the last picture is from before the field was there to be read
    let last = image::load_from_memory(went.pictures.last().expect("some")).expect("a jpeg").into_rgb8();
    assert!(last.pixels().any(|pixel| pixel[1] > 120 && pixel[0] < 40), "it got down to the last sheet");
}

/// Forty pages that each take three presses, with the same names on every page.
const EXAM: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Exam</title>
<main></main>
<script>
function note(line) { localStorage.setItem("done", JSON.stringify([...JSON.parse(localStorage.getItem("done") ?? "[]"), line])) }
const things = "apple bread chair drum eagle fork glove harp igloo jar kite lamp mirror needle onion piano quilt rope sail table urn vase wheel xylophone yarn anchor basket candle desk envelope feather gate hammer ink jacket kettle ladder magnet net oar".split(" ");
let at = 0;
function show() {
  document.querySelector("main").innerHTML = at === things.length ? "<p>All pages are done.</p>"
    : `<h1>Page ${at + 1} of ${things.length}</h1><p>Is the ${things[at]} a thing?</p><button onclick="this.setAttribute('aria-pressed', 'true')">True</button><button onclick="this.after(' Saved.'); this.disabled = true">Save</button><button onclick="at++; show(); if (at === things.length) note('Finished')">Next</button>`;
}
show();
</script>"#;

#[tokio::test]
async fn a_request_of_a_hundred_and_twenty_steps_is_done() {
    let script: Script = |message| {
        if message.contains("All pages are done.") {
            &[r#"done "Done.""#]
        } else if message.starts_with(r#"tap "True": ok"#) {
            &[r#"tap "Save""#, "look"]
        } else if message.starts_with(r#"tap "Save": ok"#) {
            &[r#"tap "Next""#, "look"]
        } else {
            &[r#"tap "True""#, "look"]
        }
    };
    let Some(went) = run_on("exam.html", EXAM, "Answer all forty pages of this exam.", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?} after {} thoughts", went.outcome, went.asked.len());
    assert!(went.receipt.contains("Finished"), "{}", went.receipt);
    assert!(went.asked.len() > 120, "one press with each thought: {}", went.asked.len());
}

/// A page that changes by itself and never gets anywhere.
const TICKING: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Waiting</title>
<p id="clock">Time on this page 00:00</p><button>Refresh</button>
<script>let at = 0; setInterval(() => clock.textContent = `Time on this page ${String(++at / 60 | 0).padStart(2, "0")}:${String(at % 60).padStart(2, "0")}`, 20);</script>"#;

#[tokio::test]
async fn a_page_that_changes_by_itself_ends_a_request() {
    let looking: Script = |_| &["look"];
    let pressing: Script = |_| &[r#"tap "Refresh""#, "look"];
    for script in [looking, pressing] {
        let Some(went) = run_on("ticking.html", TICKING, "Wait until it says ready.", script).await else { return };
        assert!(matches!(went.outcome, Outcome::Failed(_)), "{:?}", went.outcome);
        assert!(went.asked.len() <= 14, "{} thoughts", went.asked.len());
    }
}

/// What the three pages do not have: a list to choose from, a question of the page, a way back, the home screen and another app.
const ODDS: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Odds</title>
<label>Colour <select onchange="note('Colour: ' + this.value)"><option>Red</option><option>Green</option></select></label>
<button onclick="if (confirm('Really send it?')) note('Sent')">Send it</button>
<a href="other.html">Other page</a>
<script>function note(line) { localStorage.setItem("done", JSON.stringify([...JSON.parse(localStorage.getItem("done") ?? "[]"), line])) }</script>"#;

#[tokio::test]
async fn lists_questions_the_way_back_and_other_apps_work() {
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    for name in ["page.js", "receipt.html", "style.css"] {
        std::fs::copy(pages().join(name), folder.join(name)).expect("copied");
    }
    std::fs::write(folder.join("odds.html"), ODDS).expect("written");
    std::fs::write(folder.join("other.html"), "<title>Other</title><p>Over here</p>").expect("written");
    let script: Script = |_| {
        &[
            r#"tap "Colour""#, r#"tap "Green""#, r#"set "Colour" "Red""#, r#"tap "Send it""#, r#"expect "Really send it?""#, r#"tap "OK""#, r#"tap "Other page""#, r#"expect "Over here""#, "back",
            r#"expect "Send it""#, "home", r#"open "Notlar""#, r#"expect "Alışveriş""#, r#"open "Safari""#, r#"expect "Send it""#, r#"done "Done.""#,
        ]
    };
    let went = run_in(&folder, "odds.html", "Choose green, send it, look at the other page and at my notes.", script).await;
    std::fs::remove_dir_all(&folder).expect("removed");
    let Some(went) = went else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert_eq!(went.asked.len(), 1, "every line fits: {}", went.asked.join("\n---\n"));
    assert!(went.receipt.contains("Colour: Green") && went.receipt.contains("Colour: Red") && went.receipt.contains("Sent"), "{}", went.receipt);
}

/// The checkout of a shop that nobody made for this (2026-12-30): one list says nothing of what is chosen, the other has 250 countries and opens near its end, and the
/// heading "Search" can be seen when its field cannot.
const CHECKOUT: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Checkout</title>
<label>Sort <select id="sort" onchange="note('Sort: ' + this.value)"><option></option><option>Price</option></select></label>
<label>Country <select id="country" onchange="note('Country: ' + this.value)"></select></label>
<main></main><h4 id="heading">Search</h4><div style="height: 120px"></div><input aria-label="Search" oninput="note('Search: ' + this.value)"><p id="last"></p><input aria-label="Name"><div style="height: 900px"></div>
<script>
function note(line) { localStorage.setItem("done", JSON.stringify([...JSON.parse(localStorage.getItem("done") ?? "[]"), line])); last.textContent = line }
country.innerHTML = Array.from({ length: 250 }, (_, at) => `<option ${at === 232 ? "selected" : ""}>${at === 74 ? "Finland" : "Country " + at}</option>`).join("");
document.querySelector("main").style.height = `${790 - heading.getBoundingClientRect().bottom}px`;
</script>"#;

#[tokio::test]
async fn the_lists_and_the_search_of_a_checkout_are_filled_in_with_a_line_each() {
    let script: Script = |_| &[r#"set "Sort" "Price""#, r#"set "Country" "Finland""#, r#"type "Search" "gloves""#, r#"expect "Search: gloves""#, r#"done "Done.""#];
    let Some(went) = run_on("checkout.html", CHECKOUT, "Sort by price, choose Finland and search for gloves.", script).await else { return };
    assert_eq!(went.asked.len(), 1, "every line fits: {}", went.asked.join("\n---\n"));
    for done in ["Sort: Price", "Country: Finland", "Search: gloves"] {
        assert!(went.receipt.contains(done), "{done}: {}", went.receipt);
    }
}

/// What stands further down on a page that has just come is asked for at once. The one before it may have a button of the same name, and may still be there, with or without a word that the next
/// one is on its way: that button is not meant.
#[tokio::test]
async fn a_button_further_down_is_the_one_of_the_page_that_comes() {
    let page = |step: &str, more: &str| format!(r#"<title>{step}</title><h1>{step}</h1>{more}<div style="height: 1500px"></div><button type="button" onclick="note('{step}'); this.append(', done')">Continue</button>"#);
    for says in ["", "this.after(' Loading');"] {
        let first = page("First step", &format!(r##"<p><a href="#" onclick="{says} setTimeout(() => (location.href = 'second.html'), 300)">Next step</a></p>"##));
        let script: Script = |message| if message.contains("Continue, done") { &[r#"done "Done.""#] } else { &[r#"tap "Next step""#, r#"tap "Continue""#, "look"] };
        let Some(went) = run_through(&[("first.html", &first), ("second.html", &page("Second step", ""))], "Do both steps.", script).await else { return };
        assert!(went.asked.len() == 2 && went.receipt.contains("Second step") && !went.receipt.contains("First step"), "{says}: {}\n{}", went.receipt, went.asked.join("\n---\n"));
    }
}

/// Whoever writes "press this and read on" cannot know that the page that comes is a short one. All of it stands on the screen then, and it is not pushed on to see whether more comes.
#[tokio::test]
async fn a_page_that_stands_on_the_screen_as_a_whole_is_not_pushed_on() {
    let shop = r#"<title>Shop</title><h1>Shop</h1><p><a href="offers.html">Offers</a></p>"#;
    let offers = r#"<title>Offers</title><h1>Offers</h1><p>SPRING15 takes 15 % off.</p><button type="button">Use it</button>"#;
    let script: Script = |message| if message.contains("SPRING15") { &[r#"done "Read.""#] } else { &[r#"tap "Offers""#, "read down 5"] };
    let Some(went) = run_through(&[("shop.html", shop), ("offers.html", offers)], "What offers are there?", script).await else { return };
    assert!(went.asked.len() == 2 && went.asked[1].contains("That is all there is.") && went.pushes == 0, "pushed on {} times\n{}", went.pushes, went.asked[1]);
}

/// In an exam of forty questions each answer further up or down was looked for screen by screen, and 80 presses took 60 s (2026-12-30).
#[tokio::test]
async fn an_exam_is_answered_without_scrolling_through_it() {
    let questions: String = (1..=12).map(|number| format!("<fieldset><legend>Question {number}, about something that takes a few lines to read before anybody can answer it, however quick he is.</legend>{}</fieldset>", ["yes", "no", "neither"].map(|answer| format!("<label><input type=\"radio\" name=\"q{number}\" onchange=\"note('{number} {answer}')\"> {number} is {answer}</label><br>")).concat())).collect();
    let exam = format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Exam</title><h1>Exam</h1><p id="clock"></p>{questions}<p id="last"></p><button onclick="note('handed in')">Finish</button>
<script>
function note(line) {{ localStorage.setItem("done", JSON.stringify([...JSON.parse(localStorage.getItem("done") ?? "[]"), line])); last.textContent = "Kept: " + line }}
let left = 5400; const tick = () => {{ clock.replaceChildren(`Time left: ${{left--}}`); clock.replaceWith(clock.cloneNode(true)) }}; tick(); setInterval(tick, 200);
</script>"#);
    let script: Script = |message| if message.contains("Question 12") {
        &[r#"tap "1 is no""#, r#"tap "9 is yes""#, r#"tap "2 is neither""#, r#"tap "3 is yes""#, r#"tap "12 is no""#, r#"tap "4 is no""#, r#"tap "5 is yes""#, r#"tap "11 is neither""#, r#"tap "6 is no""#, r#"tap "Finish""#, r#"expect "Kept: handed in""#, r#"done "Done.""#]
    } else {
        &["read down 5"]
    };
    let Some(went) = run_on("exam.html", &exam, "Do this exam.", script).await else { return };
    let answers = ["1 no", "9 yes", "2 neither", "3 yes", "12 no", "4 no", "5 yes", "11 neither", "6 no", "handed in"];
    assert!(answers.iter().all(|answer| went.receipt.contains(answer)), "{}", went.receipt);
    // it is read where it lies; with a search for every answer it was pushed on 12 times
    assert_eq!(went.pushes, 0);
}

/// A list that has more for whoever comes near its end, three times. It must not be told as all there is before that, and nothing of it twice.
#[tokio::test]
async fn a_list_that_grows_at_its_end_is_read_to_its_last_line() {
    const NEWS: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>News</title><h1>News</h1><main></main>
<script>
const more = () => { const from = document.querySelectorAll("p").length + 1; document.querySelector("main").insertAdjacentHTML("beforeend", Array.from({ length: 30 }, (_, at) => `<p>Item ${from + at}. Something has happened.</p>`).join("")) };
more(); let left = 3;
const near = () => { if (left && innerHeight + scrollY > document.body.scrollHeight - 200) { left--; more() } };
// at once: how soon a page hears of being scrolled depends on what else this Mac does
for (const how of ["scrollIntoView", "scrollBy"]) { const scroll = Element.prototype[how]; Element.prototype[how] = function (...by) { scroll.apply(this, by); near() } }
</script>"#;
    let script: Script = |message| if ["That is all there is.", "nothing more in that direction"].iter().any(|end| message.contains(end)) { &[r#"done "Read.""#] } else { &["read down 5"] };
    let Some(went) = run_on("news.html", NEWS, "Read all the news.", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    let (told, read) = (went.asked.concat(), went.asked.iter().flat_map(|message| message.split("<read>").skip(1).filter_map(|rest| rest.split("</read>").next())).collect::<String>());
    let wrong: Vec<_> = (1..=120).map(|item| format!("Item {item}. ")).filter(|item| !told.contains(item) || read.matches(item).count() > 1).collect();
    assert!(wrong.is_empty(), "never told, or read twice: {wrong:?}");
    // the page as it was, then all that came at its end, and an end that is certain
    assert!(went.asked.len() <= 4, "{}", went.asked.len());
}

/// Many pages keep a bar on the screen wherever they are, first or last of all that stands on them. The one at the end was gone to for more of the list, which moves nothing; and from the one at
/// the top on everything above the screen was read once more.
#[tokio::test]
async fn a_bar_that_stays_on_the_screen_is_neither_the_beginning_nor_the_end_of_a_page() {
    const SHOP: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Lamps</title>
<header style="position: sticky; top: 0; background: white"><a href="lamps.html">Shop</a></header><h1>Lamps</h1><main></main><nav style="position: fixed; bottom: 0; background: white"><a href="lamps.html">Basket</a></nav>
<script>
const more = () => { const from = document.querySelectorAll("p").length + 1; document.querySelector("main").insertAdjacentHTML("beforeend", Array.from({ length: 30 }, (_, at) => `<p>Lamp ${from + at}. It shines.</p>`).join("")) };
more(); let left = 2;
const near = () => { if (left && innerHeight + scrollY > document.body.scrollHeight - 200) { left--; more() } };
for (const how of ["scrollIntoView", "scrollBy"]) { const scroll = Element.prototype[how]; Element.prototype[how] = function (...by) { scroll.apply(this, by); near() } }
</script>"#;
    let script: Script = |message| if ["That is all there is.", "nothing more in that direction"].iter().any(|end| message.contains(end)) { &[r#"done "Read.""#] } else { &["read down 5"] };
    let Some(went) = run_on("lamps.html", SHOP, "Which lamps are there?", script).await else { return };
    let (told, read) = (went.asked.concat(), went.asked.iter().flat_map(|message| message.split("<read>").skip(1).filter_map(|rest| rest.split("</read>").next())).collect::<String>());
    let wrong: Vec<_> = (1..=90).map(|lamp| format!("Lamp {lamp}. ")).filter(|lamp| !told.contains(lamp) || read.matches(lamp).count() > 1).collect();
    assert!(wrong.is_empty() && went.asked.len() <= 4, "never told, or read twice: {wrong:?}\n{}", went.asked.join("\n---\n"));

    let html = SHOP.replace("left = 2", "left = 0").replace("length: 30", "length: 90");
    let script: Script = |message| if message.contains("<read>") { &[r#"done "Read.""#] } else if message.contains("scroll down: ok") { &["read down 5"] } else { &["scroll down", "scroll down", "look"] };
    let Some(went) = run_on("lamps.html", &html, "What comes further down?", script).await else { return };
    let read = went.asked.last().and_then(|message| message.split("<read>").nth(1)).unwrap_or_default();
    assert!(read.contains("Lamp 90. ") && !read.contains("Lamp 2. "), "{}", went.asked.join("\n---\n"));
}

/// With its bars small Safari does not go to the top for a touch above. What stands there is brought up instead, and that is quicker, too.
#[tokio::test]
async fn a_page_goes_to_its_top_whatever_the_bars_show() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Story</title><h1>The beginning</h1><main></main><script>document.querySelector("main").innerHTML = Array.from({ length: 90 }, (_, at) => `<p>Line ${at}.</p>`).join("");</script>"#;
    let script: Script = |message| match message {
        _ if message.contains("scroll top: ok") => &[r#"done "Read.""#],
        _ if message.contains("pictures come with this") => &["scroll top", "look"],
        _ => &["picture down 3"],
    };
    let Some(went) = run_on("story.html", html, "Go back to the beginning.", script).await else { return };
    assert!(went.asked.last().is_some_and(|last| last.contains(r#"title "The beginning""#)), "{}", went.asked.join("\n---\n"));
}

/// What was read further down and is called just so is meant, and not what is only called something like it on the screen: the one was pressed for the other, or nobody knew which.
#[tokio::test]
async fn a_name_that_stands_further_down_is_not_taken_for_another_one_on_the_screen() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Months</title><h1>Months</h1><button onclick="add('moved')">Move Oct–Dec down</button><p><button onclick="add('emptied')">Hide every month</button></p>
<div style="height: 1500px"></div><p><label><input type="checkbox" onchange="add('Oct')"> Oct</label></p><p><button onclick="add('hidden')">Hide</button></p><script>const done = [], add = (what) => { done.push(what); localStorage.setItem("done", JSON.stringify(done)); };</script>"#;
    let script: Script = |message| if message.contains("look: ok") { &[r#"done "Done.""#] } else if message.contains("<read>") { &[r#"tap "Oct""#, "scroll top", r#"tap "Hide""#, "look"] } else { &["read down 9"] };
    let Some(went) = run_on("months.html", html, "Tick October and hide it.", script).await else { return };
    assert!(["Oct", "hidden"].iter().all(|done| went.receipt.contains(done)) && !["moved", "emptied"].iter().any(|done| went.receipt.contains(done)), "{}\n{}", went.receipt, went.asked.join("\n---\n"));
}

/// The same where the phone reads for itself and answers over a line: what it has read and seen to stand still is not asked for once more, whether the page stayed where it is
/// or was gone to its end.
#[tokio::test]
async fn a_page_that_was_read_at_once_is_not_read_once_more_over_a_line() {
    for round_trip in [40, 120] {
        let Some(mut own) = open(&pages(), "text.html").await else { return };
        let (sender, mut pump) = BridgeSender::new();
        let (mut phone, asked) = (BridgeDevice::new(sender), Arc::new(Mutex::new(Vec::new())));
        let (line, noted) = (Duration::from_millis(round_trip / 2), asked.clone());
        let there = tokio::spawn(async move {
            loop {
                let (id, op) = pump.next().await;
                noted.lock().expect("nobody fell").push(op.name());
                tokio::time::sleep(line).await;
                let reply = freefall::alone::perform(&mut own, op, "").await;
                tokio::time::sleep(line).await;
                pump.answer(id, reply);
            }
        });
        let mut team = Team::new(&["read down 5"], &["harmless"]);
        team.claude.then(&["read down 5"]);
        team.claude.then(&["answer \"Read.\""]);
        let start = std::time::Instant::now();
        let report = carry_out_on(&mut phone, "Read this book to its end.", Vec::new(), None, &mut team).await;
        there.abort();
        let asked = asked.lock().expect("nobody fell").clone();
        println!("a page of the web, read and asked for more, {round_trip} ms: {} questions, {} ms: {asked:?}", asked.len(), start.elapsed().as_millis());
        assert_eq!(report.outcome, Outcome::Answer("Read.".into()));
        assert!(team.claude.asked[1].contains("its last word is LANTERN"), "{}", team.claude.asked[1]);
        // before: 9, with one look more after each reading
        assert!(asked.len() <= 7, "{asked:?}");
    }
}

/// What a page has said of a text in its first answer is not asked for once more: for 600 things that took 1.5 of 2.4 s (on the phone, 2026-12-31). The hint of a field is in no such
/// answer, so it is still asked for.
#[tokio::test]
async fn a_long_page_is_told_in_a_few_answers() {
    let lines: String = (1..=400).map(|line| format!("<p>Line {line} of it.</p>")).collect();
    let page = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Long</title>
<h1>A long page</h1>LINES<h2>At the end</h2><a href="long.html">Once more</a><input placeholder="As in your passport">"#;
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("long.html"), page.replace("LINES", &lines)).expect("written");
    let opened = open(&folder, "long.html").await;
    std::fs::remove_dir_all(&folder).expect("removed");
    let Some(mut phone) = opened else { return };
    let now = phone.read_front("", &Screen::default()).await.expect("a page");
    let before = phone.whereabouts().questions;
    let read = phone.read_on("", now.clone(), Direction::Down, 1, 240_000, None).await.expect("all of it");
    let questions = phone.whereabouts().questions - before;
    let told = [screen::lines(&now), read.found].concat().join("\n");
    let unseen: Vec<usize> = (1..=400).filter(|line| !told.contains(&format!("Line {line} of it."))).collect();
    assert!(unseen.is_empty() && told.contains("As in your passport") && told.contains(r#"link "Once more""#) && told.contains(r#"title "At the end""#), "{unseen:?}\n{told}");
    assert!(questions < 80, "{questions} questions");
}

/// The bars of Safari are there at once and hold still, and were taken for the page: it was read screen by screen then, with a finger, and took 4 s instead of half a one. The same
/// happened where the page had been open already and was loaded anew between two looks (3 of 8 pages on the phone, 2026-12-31).
#[tokio::test]
async fn a_page_that_is_still_on_its_way_is_awaited_and_read_at_once() {
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    let lines: String = (1..=120).map(|line| format!("<p>Line {line} of it.</p>")).collect();
    std::fs::write(folder.join("slow.html"), format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Slow</title><h1>A page</h1>{lines}"#)).expect("written");
    std::fs::write(folder.join("empty.html"), r#"<!doctype html><meta charset="utf-8"><title>Before</title><p>Another page.</p>"#).expect("written");
    let Some(mut phone) = open(&folder, "empty.html").await else { return };
    phone.read_front("", &Screen::default()).await.expect("a page");
    phone.comes_after(Duration::from_millis(700));
    let mut team = Team::new(&[r#"open "Safari" at "https://sayfa.example/slow.html""#, "read down 5"], &["harmless"]);
    team.claude.then(&["answer \"Read.\""]);
    let report = carry_out_on(&mut phone, "Open sayfa.example/slow.html and read it.", Vec::new(), None, &mut team).await;
    std::fs::remove_dir_all(&folder).expect("removed");
    assert_eq!(report.outcome, Outcome::Answer("Read.".into()));
    let told = &team.claude.asked[1];
    let unseen: Vec<usize> = (1..=120).filter(|line| told.split("</read>").next().is_none_or(|read| read.matches(&format!("Line {line} of it.")).count() != 1)).collect();
    assert!(unseen.is_empty(), "never told, or twice: {unseen:?}\n{told}");
    assert_eq!(phone.whereabouts().pushes, 0, "it was pushed on");
}

/// A link leads to a page that takes its time, as nearly all of them do: the page before stays, and then there is nothing but the name of the next one. The one was read for the other after 0.26 s,
/// as "all there is" (Safari in a simulator with a slow server, 2026-12-31).
#[tokio::test]
async fn a_page_that_a_link_leads_to_is_waited_for() {
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    let page = |name: &str, body: &str| format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{name}</title><h1>{name}</h1>{body}"#);
    std::fs::write(folder.join("list.html"), page("Lamps", r#"<p><a href="lamp.html">Globe</a></p><button onclick="this.after(' More of the list')">Next</button>"#)).expect("written");
    std::fs::write(folder.join("lamp.html"), page("Globe", r#"<p>700 lumens</p><button onclick="this.after(' Saved')">Save it</button><button onclick="this.after(' The clamp')">Next</button>"#)).expect("written");
    let lines: [(&[&str], &str); 5] = [
        (&[r#"tap "Globe""#, "read down 5"], "700 lumens"),
        (&[r#"tap "Globe""#], "700 lumens"),
        (&[r#"tap "Globe""#, r#"tap "Save it""#, "look"], "Saved"),
        (&[r#"tap "Globe""#, r#"tap "Next""#, "look"], "The clamp"),
        (&[r#"tap "Globe""#, r#"expect "Next""#, "look"], "700 lumens"),
    ];
    for (lines, expected) in lines {
        let Some(mut phone) = open(&folder, "list.html").await else { return };
        phone.read_front("", &Screen::default()).await.expect("a page");
        phone.leads_slowly(Duration::from_millis(900), Duration::from_millis(900));
        let mut team = Team::new(lines, &["harmless"]);
        team.claude.then(&["done \"Done.\""]);
        carry_out_on(&mut phone, "Look at the globe.", Vec::new(), None, &mut team).await;
        assert!(team.claude.asked[1].contains(expected), "{}", team.claude.asked[1]);
    }
    // on a page that waits for a picture that never comes nothing shows that another one is on its way
    let Some(mut phone) = open(&folder, "list.html").await else { return };
    phone.is_never_done();
    phone.read_front("", &Screen::default()).await.expect("a page");
    phone.leads_slowly(Duration::from_millis(1500), Duration::ZERO);
    let mut team = Team::new(&[r#"tap "Globe""#, "read down 5"], &["harmless"]);
    team.claude.then(&["done \"Done.\""]);
    carry_out_on(&mut phone, "Look at the globe.", Vec::new(), None, &mut team).await;
    assert!(team.claude.asked[1].contains("700 lumens"), "{}", team.claude.asked[1]);
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// The last line of every page of a shop is the same thing. Whoever had read a list to it and went on to one of its lamps was taken for somebody who had read that page as well: nothing below the
/// first screen was told, and that was "all there is" (Safari in a simulator, 2026-12-31).
#[tokio::test]
async fn what_was_read_to_its_end_is_not_the_next_page() {
    let html = r##"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Lamps</title><nav></nav><main></main><footer>Nothing can be bought here.</footer><script>
document.querySelector("nav").innerHTML = Array.from({ length: 30 }, (_, at) => `<a href="#">Shelf ${at}</a> `).join("");
const show = () => document.querySelector("main").innerHTML = location.hash
  ? `<h1>Globe</h1>${"<p>It shines.</p>".repeat(40)}<p>700 lumens</p>${"<p>Somebody likes it.</p>".repeat(40)}` : `<h1>Lamps</h1><p><a href="#globe">Globe</a></p>${"<p>Another lamp.</p>".repeat(40)}`;
onhashchange = show; show();</script>"##;
    let script: Script = |message| if message.contains("Globe\": ok") { &[r#"done "Read.""#] } else { &["read down 5"] };
    let lines: Writes = Box::new(move |message| if message.contains("<read>") && !message.contains("Globe\": ok") { &[r#"tap "Globe""#, "read down 5"] } else { script(message) });
    let Some(went) = run_page("lamps.html", html, "How bright is the globe?", lines).await else { return };
    assert!(went.asked.last().is_some_and(|last| last.contains("700 lumens")), "{}", went.asked.join("\n---\n"));
}

/// A page may leave its lines to be drawn once somebody comes near them, and then iOS tells none of its texts. An exam of fifty questions was told as 188 buttons without a name and "the page to
/// its end"; it was read up and down three times for its questions, 14 s, before anybody took a picture (on the phone, 2026-12-31).
#[tokio::test]
async fn a_page_that_keeps_its_texts_back_is_pictured() {
    let page = |rest: &str| format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Lazy</title><h1>A page</h1>{rest}
<script>function note(line) {{ localStorage.setItem("done", JSON.stringify([...JSON.parse(localStorage.getItem("done") ?? "[]"), line])); event.target.closest("button").append(", chosen") }}</script>"#);
    let answers = |number: usize| ["yes", "no"].map(|answer| format!("<li><button type=\"button\" onclick=\"note('{number} {answer}')\"><b>{number}</b> <span>is {answer}</span></button></li>")).concat();
    let exam: String = (1..=40).map(|number| format!("<div data-drawn-when-near><p>Question {number}, about this and that?</p><ol>{}</ol></div>", answers(number))).collect();
    let text: String = (1..=12).map(|part| format!("<section data-drawn-when-near><h2>Part {part}</h2>{}</section>", (1..=12).map(|line| format!("<p>Line {part}.{line} of it.</p>")).collect::<String>())).collect();
    let script: Script = |message| if message.contains("pictures come with this") {
        // what he has seen in them stands further down, one after the other
        &[r#"tap "3 is yes""#, r#"tap "17 is no""#, r#"expect "17 is no, chosen""#, r#"done "Done.""#]
    } else {
        &["read down 1"]
    };
    let Some(went) = run_on("exam.html", &page(&exam), "Do this exam.", script).await else { return };
    assert_eq!(went.asked.len(), 2, "{}", went.asked.join("\n---\n"));
    assert!(went.pictures.len() == 2 && !went.asked[1].contains("to its end"), "{} pictures\n{}", went.pictures.len(), went.asked[1]);
    assert!(["3 yes", "17 no"].iter().all(|answer| went.receipt.contains(answer)), "{}", went.receipt);
    // with nothing to press on it, its headings show it
    let script: Script = |message| if message.contains("pictures come with this") { &[r#"done "Done.""#] } else { &["read down 1"] };
    let Some(went) = run_on("text.html", &page(&text), "Read this text.", script).await else { return };
    assert!(went.asked.len() == 2 && went.pictures.len() == 2, "{} pictures\n{}", went.pictures.len(), went.asked.join("\n---\n"));
    // a large picture without a name says nothing either, and the text around it is read as ever
    let around = |from: usize| (from..from + 40).map(|line| format!("<p>Line {line} of it.</p>")).collect::<String>();
    let script: Script = |message| if message.contains("Line 80 ") { &[r#"done "Done.""#] } else { &["read down 5"] };
    let Some(went) = run_on("picture.html", &page(&format!("{}<div style=\"height: 1400px\"></div>{}", around(1), around(41))), "Read this text.", script).await else { return };
    assert!(went.asked.len() == 2 && went.pictures.is_empty() && went.asked[1].contains("More than a screen of it has nothing on it"), "{}", went.asked.join("\n---\n"));
}

/// Where a page asks for a day or a time, iOS opens a calendar or wheels, and no key gets into the field. A line for each of them is what a model writes by itself. Until 2026-12-31 it was
/// refused after more than a second, because "9.3.2027" is no choice of a list, and a day and a time took three thoughts more.
#[tokio::test]
async fn a_day_and_a_time_are_chosen_with_a_line_each() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Trip</title><h1>Trip</h1>
<label>Day <input id="day" type="date" value="2027-03-08"></label><label>Leaving from <input id="time" type="time" value="08:00"></label>
<label>Way back <input id="back" type="date" value="2027-12-30"></label><label>Date of birth <input id="birth" type="date"></label>
<button type="button" onclick="localStorage.setItem('done', JSON.stringify([[day, time, back, birth].map((field) => field.value).join(' ')])); this.append(', noted')">Search</button>"#;
    let script: Script = |message| if message.contains("noted") {
        &[r#"done "Done.""#]
    } else {
        // a day in another month, one behind the turn of the year and one of long ago
        &[r#"set "Day" "19.5.2027""#, r#"set "Leaving from" "10:30""#, r#"set "Way back" "Jan 2, 2028""#, r#"set "Date of birth" "1985-04-07""#, r#"tap "Search""#, "look"]
    };
    let Some(went) = run_on("trip.html", html, "Search for a trip.", script).await else { return };
    assert_eq!(went.asked.len(), 2, "{}", went.asked.join("\n---\n"));
    assert!(went.receipt.contains("2027-05-19 10:30 2028-01-02 1985-04-07"), "{}", went.receipt);
}

/// What closes the calendar of a simulator is told before its days are. That looked like a list without the day, and a day of birth took five thoughts (an application in a simulator, 2026-12-31).
#[tokio::test]
async fn a_day_is_chosen_on_a_calendar_that_is_not_all_there_at_once() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>About you</title><h1>About you</h1>
<label>Date of birth <input type="date" data-late="350" onchange="localStorage.setItem('done', JSON.stringify([this.value]))"></label>"#;
    let script: Script = |message| if message.contains("14.6.1992") { &[r#"done "Done.""#] } else { &[r#"set "Date of birth" "1992-06-14""#, "look"] };
    let Some(went) = run_on("about.html", html, "Born on 14 June 1992.", script).await else { return };
    assert!(went.asked.len() == 2 && went.receipt.contains("1992-06-14"), "{}", went.asked.join("\n---\n"));
}

/// What lay under the keyboard is told once that is gone, and was taken for a list that the page had opened: the day after a name was never chosen (an application in a simulator, 2027-01-01).
#[tokio::test]
async fn a_day_is_chosen_right_after_something_was_typed() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>About you</title><h1>About you</h1>
<label>Full name <input id="name"></label><p><label>Date of birth <input type="date" data-late="400" onchange="localStorage.setItem('done', JSON.stringify([document.getElementById('name').value + ' ' + this.value]))"></label></p>
<div style="height:420px"></div><label>Telephone <input></label><button type="button">Next</button>"#;
    let script: Script = |message| if message.contains("14.6.1992") { &[r#"done "Done.""#] } else { &[r#"type "Full name" "Robin""#, r#"set "Date of birth" "1992-06-14""#, "look"] };
    let Some(went) = run_on("about.html", html, "Robin, born on 14 June 1992.", script).await else { return };
    assert!(went.asked.len() == 2 && went.receipt.contains("Robin 1992-06-14"), "{}", went.asked.join("\n---\n"));
}

/// An iPhone touches a list where it stands, and below the bar of Safari that touch is for the bar: the address opened, and three thoughts went into finding back (an exam on the phone, twice on
/// 2026-12-31). In a simulator nothing opens at all.
#[tokio::test]
async fn a_list_below_the_bar_of_safari_is_opened() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Search</title><h1>Search</h1><div style="height: 1600px"></div>
<label style="position: absolute; top: 740px">Changes <select style="display: block; height: 41px" onchange="localStorage.setItem('done', JSON.stringify([this.value]))"><option>Direct only<option selected>Any</select></label>"#;
    for (lines, thoughts) in [(&[r#"set "Changes" "Direct only""#, "look"][..], 2), (&[r#"tap "Changes""#, r#"tap "Direct only""#, "look"], 2)] {
        let script: Writes = Box::new(move |message| if message.contains("= Direct only") { &[r#"done "Done.""#] } else { lines });
        let Some(went) = run_page("search.html", html, "Only direct trains.", script).await else { return };
        assert!(went.asked.len() == thoughts && went.receipt.contains("Direct only"), "{}", went.asked.join("\n---\n"));
    }
}

/// Nobody is told of the bar for a moment after a list has closed. The list after that was touched where the bar is, and the tabs of Safari opened (a simulator beside a build, 2026-12-31).
#[tokio::test]
async fn a_list_below_the_bar_is_opened_right_after_another_one() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Search</title><h1>Search</h1><div style="height: 1600px"></div>
<label style="position: absolute; top: 400px">Class <select style="display: block; height: 41px" id="first"><option>Any class<option>Second</select></label>
<label style="position: absolute; top: 740px">Changes <select style="display: block; height: 41px" onchange="localStorage.setItem('done', JSON.stringify([document.getElementById('first').value + ', ' + this.value]))"><option>Direct only<option selected>Any</select></label>"#;
    let script: Script = |message| if message.contains("= Direct only") { &[r#"done "Done.""#] } else { &[r#"set "Class" "Second""#, r#"set "Changes" "Direct only""#, "look"] };
    let Some(went) = run_on("search.html", html, "Second class and only direct trains.", script).await else { return };
    assert!(went.asked.len() == 2 && went.receipt.contains("Second, Direct only"), "{}", went.asked.join("\n---\n"));
}

/// Whoever takes a button for a box and sets it to 1 hears that it is none. It was pressed as a list is, to look for a "1" in it.
#[tokio::test]
async fn a_button_is_not_pressed_by_setting_it() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Lamp</title><h1>Lamp</h1><button type="button" onclick="this.after(' pressed')">Add to basket</button>"#;
    let script: Script = |message| if message.contains("tap it instead") { &[r#"done "Done.""#] } else { &[r#"set "Add to basket" 1"#, "look"] };
    let Some(went) = run_on("lamp.html", html, "Show me the lamp.", script).await else { return };
    assert!(went.asked.len() == 2 && !went.asked[1].contains("pressed"), "{}", went.asked.join("\n---\n"));
}

/// Now and then iOS says yes to a press on a list and does not open it (one of fourteen in a simulator, 2026-12-31). To open one twice does no harm.
#[tokio::test]
async fn a_list_that_did_not_open_is_pressed_once_more() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Size</title><h1>Size</h1>
<label>Size <select data-lost="1" onchange="localStorage.setItem('done', JSON.stringify([this.value]))"><option>Small<option>Large</select></label>"#;
    let script: Script = |message| if message.contains("= Large") { &[r#"done "Done.""#] } else { &[r#"set "Size" "Large""#, "look"] };
    let Some(went) = run_on("size.html", html, "A large one.", script).await else { return };
    assert!(went.asked.len() == 2 && went.receipt.contains("Large"), "{}", went.asked.join("\n---\n"));
}

/// Nobody knows how the lines of a list are called before it is open: "2" is "Slot 2" where only one has that number. And what a short one does not have nobody looks for with a finger,
/// which chooses the line on which it is lifted (an exam in a simulator, 2026-12-31: 10.7 s, and the list was closed after it).
#[tokio::test]
async fn a_short_list_is_read_and_not_searched() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Talks</title><h1>Talks</h1>
<label>Evin <select onchange="localStorage.setItem('done', JSON.stringify([this.value]))"><option>Choose<option>Slot 5<option>Slot 2<option>Slot 4</select></label>"#;
    let script: Script = |message| if message.contains("= Slot 2") { &[r#"done "Done.""#] } else { &[r#"set "Evin" "2""#, "look"] };
    let Some(went) = run_on("talks.html", html, "Evin speaks second.", script).await else { return };
    assert!(went.asked.len() == 2 && went.receipt.contains("Slot 2"), "{}", went.asked.join("\n---\n"));

    let script: Script = |message| match message {
        _ if message.contains("= Slot 4") => &[r#"done "Done.""#],
        _ if message.contains("Tap the one that is meant") => &[r#"tap "Slot 4""#, "look"],
        _ => &[r#"set "Evin" "3""#],
    };
    let start = std::time::Instant::now();
    let Some(went) = run_on("talks.html", html, "Evin speaks third.", script).await else { return };
    assert!(went.asked.len() == 3 && went.receipt.contains("Slot 4") && start.elapsed().as_secs() < 8, "{:?}\n{}", start.elapsed(), went.asked.join("\n---\n"));
}

/// A page may write its lists anew when a field before them is left, and that happens just as the list is touched. The buttons it wrote with them were taken for the lines of the list, and for
/// 10.5 s somebody looked for "0.8" among them (an exam in a simulator, 2026-12-31).
#[tokio::test]
async fn a_list_that_is_written_anew_when_it_is_touched_is_opened_all_the_same() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Graph</title><h1>Graph</h1>
<label>Your answer <input onchange="draw()"></label><div id="below"></div>
<script>const draw = () => { below.innerHTML = `<label>4–8 min <select onchange="localStorage.setItem('done', JSON.stringify([this.value]))"><option>Choose<option>0.9<option>0.8</select></label><p><button>Previous page</button><button>Next page</button>`; }; draw();</script>"#;
    let script: Script = |message| if message.contains("= 0.8") { &[r#"done "Done.""#] } else { &[r#"type "Your answer" "4""#, r#"set "4–8 min" "0.8""#, "look"] };
    let Some(went) = run_on("graph.html", html, "Fill it in.", script).await else { return };
    assert!(went.asked.len() == 2 && went.receipt.contains("0.8"), "{}", went.asked.join("\n---\n"));
}

/// Of a page under the keyboard iOS tells nothing. The next field of a form was called gone then, where whoever wrote both lines named it by its number (a form in a simulator, 2026-12-31).
#[tokio::test]
async fn a_field_under_the_keyboard_is_brought_up() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Names</title><h1>Names</h1>
<p><input aria-label="First name" id="first"></p><div style="height: 480px"></div><p><input aria-label="Last name" id="last"></p>
<button onclick="localStorage.setItem('done', JSON.stringify([first.value + ' ' + last.value])); this.after(' Sent')">Send</button>"#;
    let script: Script = |message| if message.contains("Sent") { &[r#"done "Done.""#] } else { &[r#"type 2 "Robin""#, r#"type 3 "Sample""#, r#"tap "Send""#, "look"] };
    let Some(went) = run_on("names.html", html, "I am Robin Sample.", script).await else { return };
    assert!(went.asked.len() == 2 && went.receipt.contains("Robin Sample"), "{}", went.asked.join("\n---\n"));
}

/// What several pages say is gathered in one answer and told together. What is written after that without having seen it is not done, neither an end nor a press on the page itself.
#[tokio::test]
async fn several_pages_are_read_in_one_answer() {
    let html = r##"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Lamps</title><main></main><script>
const lamps = { Globe: 700, Clamp: 1100, Lantern: 900 };
const show = () => {
  const name = decodeURIComponent(location.hash.slice(1));
  document.querySelector("main").innerHTML = name
    ? `<h1>${name}</h1>${"<p>It shines.</p>".repeat(40)}<p>${lamps[name]} lumens</p><button onclick="localStorage.setItem('done', JSON.stringify(['${name}'])); this.after(' Added')">Put ${name} into the basket</button>`
    : `<h1>Lamps</h1>${Object.keys(lamps).map((name) => `<p><a href="#${name}">${name}</a></p>`).join("")}`;
};
onhashchange = show; show();</script>"##;
    let all = &[r#"tap "Globe""#, "read down 5", "back", r#"tap "Clamp""#, "read down 5", "back", r#"tap "Lantern""#, "read down 5"];
    let script: Writes = Box::new(move |message| match message {
        _ if ["700 lumens", "1100 lumens", "900 lumens"].iter().all(|light| message.contains(light)) => &["back", r#"tap "Clamp""#, "read down 5", r#"tap "Put Clamp into the basket""#],
        _ if message.contains("Added") => &[r#"done "It is in the basket.""#],
        _ if message.contains("1100 lumens") => &[r#"tap "Put Clamp into the basket""#, "look"],
        _ => all,
    });
    let Some(went) = run_page("lamps.html", html, "The brightest lamp into the basket.", script).await else { return };
    // the list, the three lamps, the page on which something is pressed only once it was seen, and what came of it
    assert!(went.asked.len() == 4 && went.receipt.contains("Clamp"), "{}", went.asked.join("\n---\n"));

    let script: Script = |message| if message.contains("you had not seen yet") { &[r#"answer "Clamp.""#] } else { &[r#"tap "Globe""#, "read down 5", "back", r#"tap "Clamp""#, "read down 5", "back", r#"answer "Globe.""#] };
    let Some(went) = run_on("lamps.html", html, "Which lamp is the brightest?", script).await else { return };
    assert!(matches!(&went.outcome, Outcome::Answer(text) if text == "Clamp.") && went.asked[1].contains("1100 lumens"), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
}

/// What is expected may stand further up on the page, as the number beside "Basket" does. But after something was sent only what comes on the screen shows that it was: a menu may say "Sent" all
/// the time.
#[tokio::test]
async fn what_is_expected_is_looked_for_on_the_whole_page() {
    let html = |button: &str| format!(r##"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Lamp</title><p><a href="#basket" id="basket">Basket (0)</a> <a href="#sent">Sent</a></p><h1>Lamp</h1>
<main></main><label><input type="radio"> Forest</label><button onclick="basket.textContent = 'Basket (1)'">{button}</button><script>document.querySelector("main").innerHTML = "<p>It shines.</p>".repeat(60);</script>"##);
    let script: Script = |message| if message.contains(r#"expect "Basket (1)": ok"#) { &[r#"done "It is in the basket.""#] } else { &[r#"tap "Forest""#, r#"tap "Add it""#, r#"expect "Basket (1)""#, "look"] };
    let Some(went) = run_on("lamp.html", &html("Add it"), "Put the lamp into the basket.", script).await else { return };
    assert!(went.asked.len() == 2 && went.asked[1].contains(r#"link "Basket (1)""#), "{}", went.asked.join("\n---\n"));

    let script: Script = |message| if message.contains("is not on the screen") { &[r#"fail "Nobody knows.""#] } else { &[r#"tap "Send""#, r#"expect "Sent""#, r#"done "Sent.""#] };
    let Some(went) = run_on("lamp.html", &html("Send"), "Send it.", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Failed(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
}

/// Something is chosen on nearly every checkout, and most of it changes no sum. The phone reads by itself what stands further up then, and only where that has changed, however late the page writes
/// it, whoever thinks has to look before anything is paid.
#[tokio::test]
async fn a_choice_that_changes_no_sum_costs_no_thought() {
    let page = |sum: &str, late: usize| format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Checkout</title><h1>Checkout</h1><p id="total">Total 40.00 €</p>
<div style="height: 1200px"></div><p><label><input type="radio" onchange="setTimeout(() => (total.textContent = 'Total {sum} €'), {late})"> 12:00 to 16:00</label></p>
<button type="button" onclick="localStorage.setItem('done', JSON.stringify(['paid: ' + total.textContent])); this.after(' Thank you')">Pay now</button>"#);
    let script: Script = |message| match () {
        () if message.contains("Thank you") => &[r#"done "Bought.""#],
        () if message.contains("Scroll up") => &["scroll top", r#"tap "Pay now""#, "look"],
        () if message.contains("scroll down: ok") => &[r#"tap "12:00 to 16:00""#, r#"tap "Pay now""#, "look"],
        () => &["scroll down", "scroll down", "look"],
    };
    for (sum, late, thoughts) in [("40.00", 0, 3), ("49.00", 0, 4), ("49.00", 1100, 4)] {
        let Some(went) = run_on("checkout.html", &page(sum, late), "Buy it, it has to be here in the afternoon.", script).await else { return };
        let asked: Vec<&str> = went.cards.iter().map(|card| card.content.as_str()).collect();
        assert!(asked.len() == 1 && asked[0].contains(sum) && !asked[0].contains("may have changed") && went.receipt.contains(sum), "{sum} after {late}: {asked:?}\n{}", went.asked.join("\n---\n"));
        assert_eq!(went.asked.len(), thoughts, "{sum} after {late}: {}", went.asked.join("\n---\n"));
    }
}

/// Boxes are ticked where they stand, too, but pressed twice they are as they were: one that "all of them" has ticked stays so when it is set, and one that is tapped changes. "Share" on a box may
/// share something at once, so whoever judges is asked about it.
#[tokio::test]
async fn boxes_are_ticked_where_they_stand() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Breakfast</title><h1>Breakfast</h1><div id="all"></div><button type="button">Order</button>
<script>const names = ["All of them", "Bread", "Cheese", "Honey", "Olives", "Tea", "Eggs", "Jam", "Share this with my friends"];
all.innerHTML = names.map((name) => `<p style="height: 180px"><label><input type="checkbox" value="${name}"> ${name}</label></p>`).join("");
const boxes = [...document.querySelectorAll("input")];
boxes[0].onchange = () => boxes.slice(1, 8).forEach((box) => (box.checked = boxes[0].checked));
document.querySelector("button").onclick = (event) => { localStorage.setItem("done", JSON.stringify([boxes.filter((box) => box.checked).map((box) => box.value).join(", ")])); event.target.append("ed"); };</script>"#;
    let script: Script = |message| if message.contains("Ordered") {
        &[r#"done "Done.""#]
    } else if message.contains("Eggs") {
        &[r#"set "All of them" 1"#, r#"set "Cheese" 1"#, r#"tap "Olives""#, r#"set "Jam" 0"#, r#"tap "Tea""#, r#"tap "Tea""#, r#"tap "Share this with my friends""#, r#"tap "Order""#, "look"]
    } else {
        &["read down 9"]
    };
    let Some(went) = run_on("breakfast.html", html, "Breakfast without olives and jam.", script).await else { return };
    assert!(went.receipt.ends_with("\nAll of them, Bread, Cheese, Honey, Tea, Eggs, Share this with my friends"), "{}\n{}", went.receipt, went.asked.join("\n---\n"));
    assert_eq!(went.cards.iter().map(|card| card.content.as_str()).collect::<Vec<_>>(), ["Share this with my friends", "Order"]);
}

/// A page may write everything anew when something is chosen. What had been read of its button before was taken for a second one of the same name, so neither was pressed (two of five tasks in
/// the simulator, 2026-12-31).
#[tokio::test]
async fn a_button_that_a_page_has_written_anew_is_one() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Delivery</title><h1>Delivery</h1>
<div style="height: 720px"></div><label><input type="radio" onchange="drawButton()"> Morning</label><div style="height: 1700px"></div><div id="below"></div>
<script>function drawButton() {
  const button = document.createElement("button");
  button.append("Continue");
  button.onclick = () => { localStorage.setItem("done", JSON.stringify(["went on"])); button.append(", done"); };
  below.replaceChildren(button);
}
drawButton();</script>"#;
    let script: Script = |message| if message.contains("Continue, done") {
        &[r#"done "Done.""#]
    } else if message.contains("<read>") {
        &["scroll down", r#"tap "Morning""#, r#"tap "Continue""#, "look"]
    } else {
        &["read down 9"]
    };
    let Some(went) = run_on("delivery.html", html, "In the morning, please.", script).await else { return };
    assert!(went.asked.len() == 3 && went.receipt.contains("went on"), "{}", went.asked.join("\n---\n"));
}

/// iOS says yes to a press on a thing that the page has written anew just before, and nothing happens. It was told as "nothing changed", and whoever thinks had to think again.
#[tokio::test]
async fn what_a_page_writes_anew_just_before_a_press_is_pressed_all_the_same() {
    let html = r##"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Shop</title><h1>Shop</h1><div id="bar"></div>
<script>const [note, done] = [(line) => { done.push(line); localStorage.setItem("done", JSON.stringify(done)); document.querySelector("h1").textContent = `Shop, ${done.length} done`; }, []];
function drawBar() {
  bar.innerHTML = `<a href="#basket">Basket (2)</a> <label>Size <select><option>Small<option selected>Large</select></label>`;
  bar.querySelector("a").onclick = () => note("basket opened");
  bar.querySelector("select").onchange = (event) => note(event.target.value);
}
drawBar();
// before the first press on each of them
let presses = 0;
window.justBeforeAPress = () => { if ([1, 3].includes(++presses)) drawBar(); };</script>"##;
    let script: Script = |message| if message.contains("2 done") { &[r#"done "Done.""#] } else { &[r#"tap "Basket""#, r#"set "Size" "Small""#, "look"] };
    let Some(went) = run_on("shop.html", html, "Look into the basket, and take the small one.", script).await else { return };
    assert!(went.asked.len() == 2 && went.receipt.contains("basket opened") && went.receipt.contains("Small"), "{}\n{}", went.receipt, went.asked.join("\n---\n"));
}

/// Each answer was brought into sight and the page looked at after it, half a second for each of 81 in an exam on the phone (2026-12-31). iOS marks them where they stand, and they say so
/// themselves. Here the page writes everything anew for each answer, or nothing, and the next page comes late.
#[tokio::test]
async fn the_answers_of_an_exam_are_marked_where_they_stand() {
    let page = |draws_anew: bool| format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Exam</title><div id="exam"></div>
<script>let page = 1; const chosen = {{}};
function draw() {{
  exam.innerHTML = `<h1>Page ${{page}} of 2</h1>` + Array.from({{ length: 12 }}, (_, at) => at + 1).map((n) => `<h2>Question ${{page}}.${{n}}</h2>` + ["true", "false", "open"].map((word) =>
    `<p><label><input type="radio" name="q${{n}}" value="${{word}}" ${{chosen[`${{page}}.${{n}}`] === word ? "checked" : ""}}> ${{page}}.${{n}} is ${{word}}</label></p>`).join("")).join("") + `<button type="button">Go on</button>`;
  exam.querySelectorAll("input").forEach((input) => (input.onchange = () => {{ chosen[`${{page}}.${{input.name.slice(1)}}`] = input.value; if ({draws_anew}) draw(); }}));
  exam.querySelector("button").onclick = () => setTimeout(() => {{ localStorage.setItem("done", JSON.stringify([JSON.stringify(chosen)])); page++; draw(); scrollTo(0, 0); }}, 300);
}}
draw();</script>"#);
    // by their words, out of their order, one of them twice
    let script: Script = |message| if message.contains("Page 3 of 2") {
        &[r#"done "Done.""#]
    } else if message.contains("2.12 is open") {
        &[r#"tap "2.1 is false""#, r#"tap "2.12 is true""#, r#"set "2.6 is open" 1"#, r#"tap "Go on""#, r#"expect "Page 3 of 2""#]
    } else if message.contains("1.12 is open") {
        &[r#"tap "1.1 is false""#, r#"tap "1.12 is true""#, r#"tap "1.7 is open""#, r#"tap "1.1 is true""#, r#"set "1.4 is false" 1"#, r#"tap "Go on""#, "read down 9"]
    } else {
        &["read down 9"]
    };
    for draws_anew in [false, true] {
        let Some(went) = run_on("exam.html", &page(draws_anew), "Do this exam.", script).await else { return };
        let kept = r#"{"1.1":"true","1.12":"true","1.7":"open","1.4":"false","2.1":"false","2.12":"true","2.6":"open"}"#;
        assert!(went.asked.len() == 4 && went.receipt.contains(kept), "{draws_anew}: {}\n{}", went.receipt, went.asked.join("\n---\n"));
    }
}

/// "Yes" stands under each question, so whoever thinks says it by its number. Here the page writes everything anew for each answer and puts a remark under it, so that the next question stands
/// where another one was.
#[tokio::test]
async fn the_same_word_is_marked_under_the_question_that_was_meant() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Survey</title><div id="survey"></div>
<script>const chosen = {};
function draw() {
  survey.innerHTML = "<h1>Survey</h1>" + ["red", "round", "heavy"].map((what) => `<p>Is it ${what}?</p>` + ["Yes", "No"].map((word) => `<p><label><input type="radio" name="${what}" value="${word}" ${chosen[what] === word ? "checked" : ""}> ${word}</label></p>`).join("")
    + (chosen[what] ? "<p>Thank you for this one.</p>".repeat(3) : "")).join("") + "<button>Send</button>";
  survey.querySelectorAll("input").forEach((input) => (input.onchange = () => { chosen[input.name] = input.value; draw(); }));
  survey.querySelector("button").onclick = () => { localStorage.setItem("done", JSON.stringify([["red", "round", "heavy"].map((what) => chosen[what] ?? "nothing").join(" ")])); survey.innerHTML = "<h1>Sent</h1>"; };
}
draw();</script>"#;
    let script: Script = |message| match () {
        () if message.contains(r#"title "Sent""#) => &[r#"done "Done.""#],
        () if message.contains("3 switch \"Yes\" = 0") && message.contains("10 switch \"No\" = 0") && message.contains("13 switch \"Yes\" = 0") => &["tap 3", "tap 10", "tap 13", r#"tap "Send""#],
        () => &[r#"fail "Something is not as it was.""#],
    };
    let Some(went) = run_on("survey.html", html, "It is red and heavy, but not round.", script).await else { return };
    assert!(went.receipt.ends_with("\nYes No Yes"), "{}\n{}", went.receipt, went.asked.join("\n---\n"));
}

/// Of an exam about a chart two questions had the same months for answers. Those of the second were marked under the first, and an exam that was answered rightly got 38 of 40 points, twice (in a
/// simulator, 2027-01-01). Whoever answers a page in one go goes down it.
#[tokio::test]
async fn answers_that_are_called_alike_go_to_the_question_that_is_next() {
    let question = |name: &str, kind: &str, answers: &[&str]| {
        let answers: String = answers.iter().map(|answer| format!(r#"<p><label><input type="{kind}" name="{name}" value="{answer}"> {answer}</label></p>"#)).collect();
        format!("<h2>Question {name}</h2><p>What does the chart say about {name}?</p>{answers}")
    };
    let page = [
        r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Exam</title><style>label { line-height: 70px }</style><h1>Exam</h1>"#,
        &question("growth", "radio", &["Dec", "Oct", "Jun", "Apr"]), &question("peaks", "checkbox", &["Feb", "Apr", "May", "Jun", "Oct"]), &question("fall", "radio", &["May", "Apr", "Dec"]),
        r#"<button onclick="localStorage.setItem('done', JSON.stringify([[...document.querySelectorAll(':checked')].map((one) => one.name + ' ' + one.value).join(', ')])); this.after(' Handed in')">Hand in</button>"#,
    ].concat();
    let script: Script = |message| if message.contains("Handed in") { &[r#"done "Done.""#] } else { &["read down 5", "look"] };
    let lines: Writes = Box::new(move |message| if message.contains("<read>") { &[r#"tap "Dec""#, r#"tap "Feb""#, r#"tap "Apr""#, r#"set "Jun" 1"#, r#"tap "Oct""#, r#"tap "Apr""#, r#"tap "Hand in""#, "look"] } else { script(message) });
    let Some(went) = run_page("exam.html", &page, "Answer the exam.", lines).await else { return };
    assert!(went.receipt.contains("growth Dec, peaks Feb, peaks Apr, peaks Jun, peaks Oct, fall Apr"), "{}\n{}", went.receipt, went.asked.join("\n---\n"));
}

/// Some pages go on to the next question as soon as one is answered, and there the same words are an answer to something else. Nobody has chosen that one, so nothing is pressed there: neither
/// where the page is gone at once, nor where it goes a moment after it has marked the answer.
#[tokio::test]
async fn no_answer_is_given_to_a_question_that_comes_by_itself() {
    let page = |after: &str| format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Quiz</title><div id="quiz"></div>
<script>let at = 1; const given = [];
function draw() {{
  quiz.innerHTML = at > 3 ? "<h1>All answered</h1>" : `<h1>Question ${{at}} of 3</h1><p>Is ${{at}} odd?</p>` + ["True", "False"].map((word) => `<p><label><input type="radio" name="q" value="${{word}}"> ${{word}}</label></p>`).join("") + "<button>Skip</button>";
  quiz.querySelectorAll("input").forEach((input) => (input.onchange = () => give(input.value)));
  quiz.querySelector("button").onclick = () => give("skipped");
}}
function give(answer) {{ given.push(answer); localStorage.setItem("done", JSON.stringify([given.join(" ")])); at++; {after}; }}
draw();</script>"#);
    let script: Script = |message| match () {
        () if message.contains("All answered") => &[r#"done "Done.""#],
        // it goes on in a moment
        () if message.contains(" = 1\n4 text") || message.contains(" = 1\n6 text") => &["wait"],
        () if message.contains("Question 3 of 3") => &[r#"tap "True""#],
        () if message.contains("Question 2 of 3") => &[r#"tap "False""#],
        // whoever has not seen that it goes on by itself
        () if message.contains(r#"button "Skip""#) && !message.contains("does not go on") => &[r#"tap "True""#, r#"tap "Skip""#],
        () => &[r#"tap "True""#],
    };
    for after in ["draw()", "setTimeout(draw, 40)"] {
        let Some(went) = run_on("quiz.html", &page(after), "Do this quiz.", script).await else { return };
        assert!(went.receipt.ends_with("\nTrue False True"), "{after}: {}\n{}", went.receipt, went.asked.join("\n---\n"));
    }
}

/// What is chosen for the delivery changes what is to be paid, and pages write that a moment later. He is asked about the sum that is taken.
#[tokio::test]
async fn he_is_asked_about_the_sum_with_the_delivery_that_was_chosen() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Checkout</title><h1>Checkout</h1><p>Lamp</p>
<p><label><input type="radio" name="way" checked> In five days</label></p><p><label><input type="radio" name="way" onchange="setTimeout(() => (total.textContent = 'Total 49.00 €'), 300)"> Tomorrow</label></p>
<p id="total">Total 40.00 €</p><button type="button" onclick="localStorage.setItem('done', JSON.stringify(['paid: ' + total.textContent])); this.after(' Thank you')">Pay now</button>"#;
    let script: Script = |message| if message.contains("Thank you") { &[r#"done "Bought.""#] } else { &[r#"tap "Tomorrow""#, r#"tap "Pay now""#, r#"expect "Thank you""#, r#"done "Bought.""#] };
    let Some(went) = run_on("checkout.html", html, "Buy the lamp, it has to be here tomorrow.", script).await else { return };
    let asked: Vec<&str> = went.cards.iter().map(|card| card.content.as_str()).collect();
    assert!(asked.len() == 1 && asked[0].contains("49.00") && !asked[0].contains("40.00"), "{asked:?}");
    assert!(went.receipt.ends_with("paid: Total 49.00 €"), "{}", went.receipt);
}

/// The same where nothing has cost anything before, and the sum is written half a second after the choice, further up or on the same screen.
#[tokio::test]
async fn he_is_asked_about_a_sum_that_comes_only_with_the_choice() {
    let page = |between: usize| format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Delivery</title><h1>Delivery</h1><p id="total">Choose when it comes</p>
<p><label><input type="radio" name="way" onchange="setTimeout(() => (total.textContent = 'Total 49.00 €'), 500)"> Tomorrow</label></p><div style="height: {between}px"></div>
<button type="button" onclick="localStorage.setItem('done', JSON.stringify(['paid: ' + total.textContent])); this.after(' Thank you')">Pay now</button>"#);
    let script: Script = |message| match () {
        () if message.contains("Thank you") => &[r#"done "Bought.""#],
        () if message.contains("Scroll up") => &["scroll top", r#"tap "Pay now""#, "look"],
        () if message.contains("<read>") || message.contains(r#"button "Pay now""#) => &[r#"tap "Tomorrow""#, r#"tap "Pay now""#, "look"],
        () => &["read down 9"],
    };
    for between in [0, 1500] {
        let Some(went) = run_on("delivery.html", &page(between), "Buy it, it has to be here tomorrow.", script).await else { return };
        let asked: Vec<&str> = went.cards.iter().map(|card| card.content.as_str()).collect();
        assert!(asked.len() == 1 && asked[0].contains("49.00"), "{between}: {asked:?}\n{}", went.asked.join("\n---\n"));
    }
}

/// The same where the sum stands further up and the delivery is chosen from a list, which lies over the page like another one.
#[tokio::test]
async fn a_sum_further_up_is_not_forgotten_when_something_is_chosen_from_a_list() {
    let html = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Checkout</title><h1>Checkout</h1><p id="total">Total 40.00 €</p>
<div style="height: 1200px"></div><label>Delivery <select onchange="total.textContent = 'Total ' + this.value"><option value="40.00 €">In five days<option value="49.00 €">Tomorrow</select></label>
<div style="height: 1200px"></div><button type="button" onclick="localStorage.setItem('done', JSON.stringify(['paid: ' + total.textContent])); this.after(' Thank you')">Pay now</button>"#;
    let script: Script = |message| match () {
        () if message.contains("Thank you") => &[r#"done "Bought.""#],
        () if message.contains("Scroll up") => &["scroll top", r#"tap "Pay now""#, "look"],
        () if message.contains("<read>") => &[r#"set "Delivery" "Tomorrow""#, r#"tap "Pay now""#, "look"],
        () => &["read down 9"],
    };
    let Some(went) = run_on("checkout.html", html, "Buy it, it has to be here tomorrow.", script).await else { return };
    let asked: Vec<&str> = went.cards.iter().map(|card| card.content.as_str()).collect();
    assert!(asked.len() == 1 && asked[0].contains("49.00"), "{asked:?}\n{}", went.asked.join("\n---\n"));
}

/// Where only one field is on the screen, whatever is to be written goes there, however it is called, and a field for a day is none for whoever types. So a day that belonged further down would
/// have been written over the name.
#[tokio::test]
async fn what_is_written_goes_into_the_field_that_is_meant() {
    let far = "<div style=\"height: 1500px\"></div>";
    let html = format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Form</title><h1>Form</h1>
<label>Name <input id="name"></label>{far}<label>Email <input id="email"></label>{far}<label>Date of birth <input id="birth" type="date"></label>{far}
<button type="button" onclick="localStorage.setItem('done', JSON.stringify([[name_(), email.value, birth.value].join(' ')])); this.append(', noted')">Send</button><script>const name_ = () => document.getElementById("name").value;</script>"#);
    let script: Script = |message| if message.contains("noted") {
        &[r#"done "Done.""#]
    } else if message.contains(r#"field "Email""#) {
        &[r#"type "Name" "Robin""#, r#"type "Date of birth" "1985-04-07""#, "scroll top", r#"type "Email" "robin@example.test""#, r#"tap "Send""#, "look"]
    } else {
        &["read down 9"]
    };
    let Some(went) = run_on("form.html", &html, "Fill in this form.", script).await else { return };
    assert!(went.receipt.contains("Robin robin@example.test 1985-04-07"), "{}\n{}", went.receipt, went.asked.join("\n---\n"));
}

/// Of an article with more than ten thousand things on it no answer came within 5.7 s, and the reader was gone with it (on the phone, 2026-12-31). It is read screen by screen then.
#[tokio::test]
async fn a_page_too_large_to_be_told_at_once_is_read_all_the_same() {
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    let lines: String = (1..=60).map(|line| format!("<p>Line {line} of it.</p>")).collect();
    std::fs::write(folder.join("large.html"), format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Large</title><h1>A page</h1>{lines}"#)).expect("written");
    let opened = open(&folder, "large.html").await;
    std::fs::remove_dir_all(&folder).expect("removed");
    let Some(mut phone) = opened else { return };
    phone.is_too_large();
    let mut team = Team::new(&["read down 5"], &["harmless"]);
    team.claude.then(&["answer \"Read.\""]);
    let report = carry_out_on(&mut phone, "Read this page to its end.", Vec::new(), None, &mut team).await;
    assert_eq!(report.outcome, Outcome::Answer("Read.".into()));
    // the first screen he saw before
    let told = team.claude.asked.concat();
    let unseen: Vec<usize> = (1..=60).filter(|line| !told.contains(&format!("Line {line} of it."))).collect();
    assert!(unseen.is_empty() && told.contains("That is all there is."), "{unseen:?}\n{told}");
}

/// A novel has half a million letters, and in pieces of 24,000 it took 21 thoughts on the phone (2026-12-31).
#[tokio::test]
async fn a_whole_book_is_read_in_a_few_pieces() {
    let novel: String = (1..=3000).map(|number| format!("<p>Paragraph {number}. {}</p>", "It goes on for as long as they mostly do. ".repeat(4))).collect();
    let book = format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Book</title><h1>Book</h1>{novel}"#);
    let script: Script = |message| if message.contains("That is the page to its end.") { &[r#"done "Read.""#] } else { &["read down 100"] };
    let Some(went) = run_on("book.html", &book, "Read this book.", script).await else { return };
    let numbers = |text: &str| text.split("Paragraph ").skip(1).filter_map(|rest| rest.split('.').next()?.parse().ok()).collect::<Vec<usize>>();
    let read: Vec<usize> = went.asked.iter().flat_map(|message| message.split("<read>").skip(1).filter_map(|rest| rest.split("</read>").next())).flat_map(numbers).collect();
    assert!(read.is_sorted_by(|before, after| before < after), "twice, or not in its order: {:?}", read.windows(2).find(|two| two[1] <= two[0]));
    // what stands on the screen at the end of a piece is told there
    let told: BTreeSet<usize> = went.asked.iter().flat_map(|message| numbers(message)).collect();
    assert!(told.iter().copied().eq(1..=3000), "{} of 3000 were told", told.len());
    assert!(went.asked.len() <= 5, "{} thoughts", went.asked.len());
}

/// Scrolling for a name took up to 5 s, and in vain where it stood further up (on the phone, 2026-12-31).
#[tokio::test]
async fn what_is_called_by_its_name_is_found_anywhere_on_a_page() {
    let lines = |from: usize| (from..from + 200).map(|number| format!("<p>Line {number}. It goes on and on.</p>")).collect::<String>();
    let button = |name: &str| format!(r#"<button onclick="note('{name}'); this.after(' {name} is pressed.')">{name}</button>"#);
    let page = [
        r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Long</title><h1>A long page</h1>"#,
        &button("Beginning"), &lines(1), &button("Middle"), &lines(201), "<p>", &button("Row"), "</p><p>", &button("Row"), "</p>", &button("Ending"),
        r#"<script>const note = line => localStorage.setItem("done", JSON.stringify([...JSON.parse(localStorage.getItem("done") ?? "[]"), line]))</script>"#,
    ].concat();
    let script: Script = |message| if message.contains("to its top.") {
        &[r#"tap "Row""#]
    } else if message.contains("none of them on the screen") {
        &[r#"tap "Nowhere to be found""#]
    } else if message.contains(r#"there is no "Nowhere to be found" on this page"#) {
        &[r#"done "Done.""#]
    } else {
        &[r#"tap "Ending""#, r#"expect "Ending is pressed.""#, r#"tap "Beginning""#, r#"expect "Beginning is pressed.""#, r#"tap "Middle""#, r#"expect "Middle is pressed.""#, "read up 100"]
    };
    let Some(went) = run_on("long.html", &page, "Press the ending, the beginning and the middle.", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert!(["Ending", "Beginning", "Middle"].iter().all(|name| went.receipt.contains(name)) && !went.receipt.contains("Row"), "{}", went.receipt);
    // from the middle up, each line once and from top to bottom
    let read = went.asked[1].split("<read>").nth(1).and_then(|rest| rest.split("</read>").next()).expect("a reading");
    let numbers: Vec<usize> = read.split("Line ").skip(1).filter_map(|rest| rest.split('.').next()?.parse().ok()).collect();
    // but for those that are on the screen, which are told there
    assert!(numbers.first() == Some(&1) && numbers.windows(2).all(|two| two[1] > two[0]) && numbers.len() > 150, "{numbers:?}");
    // and nobody scrolled for a name, not even for the last one
    assert_eq!(went.pushes, 0);
}

/// Of twelve things in a row the first two were told, and of a table its first columns, without a word that there is more: what lies beside the screen was left out, for some pages keep a menu
/// there that nobody has opened (Safari in a simulator, 2026-12-31).
#[tokio::test]
async fn a_row_and_a_table_that_go_on_to_the_side_are_read_and_pressed() {
    let days: String = (1..=14).map(|day| format!(r#"<button style="flex:none;width:110px" onclick="note('day {day}'); chosen.textContent = 'It is day {day}.'">Day {day}</button>"#)).collect();
    let ferries: String = [["Gull", "08:10", "09:55", "12 seats", "no dogs", "31.50"], ["Tern", "11:40", "13:25", "3 seats", "dogs welcome", "28.00"]].iter().map(|row| format!("<tr><td>{}</tr>", row.join("<td>"))).collect();
    let page = [
        r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Ferry</title><style>th, td { min-width: 120px; text-align: left } nav a { display: block; height: 44px }</style>"#,
        r##"<nav style="position:fixed;right:-320px;top:0;width:300px"><a href="#a">Sign in</a><a href="#b">Offers</a><a href="#c">Harbours</a><a href="#d">Lost things</a></nav>"##,
        r#"<h1>Ferry to Saltmere</h1><div style="display:flex;overflow-x:auto;gap:8px">"#, &days, r#"</div><p id="chosen"></p><h2>Fares</h2><div style="overflow-x:auto"><table><tr><th>Ferry<th>Leaves<th>Arrives<th>Free<th>Dogs<th>Price</tr>"#, &ferries, "</table></div><p>The harbour is closed at night.</p>",
        r#"<script>const note = line => localStorage.setItem("done", JSON.stringify([...JSON.parse(localStorage.getItem("done") ?? "[]"), line]))</script>"#,
    ].concat();
    let script: Script = |message| if message.contains("goes on to the right") { &[r#"tap "Day 9""#, r#"expect "It is day 9.""#, r#"done "Day 9.""#] } else { &["read down 5"] };
    let Some(went) = run_on("ferry.html", &page, "Take the ninth day.", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)), "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    let read = &went.asked[1];
    for row in [r#"the line of "Day 1" goes on to the right: button "Day 5", "Day 6""#, r#""Day 13", "Day 14""#, r#"the line of "Ferry" goes on to the right: text "Dogs", "Price""#, r#"the line of "Gull" goes on to the right: text "no dogs", "31.50""#, r#"the line of "Tern" goes on to the right: text "dogs welcome", "28.00""#] {
        assert!(read.contains(row), "no {row} in\n{read}");
    }
    assert!(["Sign in", "Offers", "Harbours", "Lost things"].iter().all(|hidden| !read.contains(hidden)), "{read}");
    assert!(went.receipt.contains("day 9") && went.receipt.matches("day").count() == 1, "{}", went.receipt);
}

/// A converter on the web put the cursor into its field by itself, and what was written there went nowhere (on the phone, 2026-12-31).
#[tokio::test]
async fn a_field_that_the_page_has_chosen_itself_is_written_into() {
    const CONVERTER: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Converter</title><h1>Converter</h1>
<button onclick="box.hidden = false; miles.focus()">Convert</button>
<label id="box" hidden>Miles <input type="number" id="miles" oninput="kilometres.textContent = `That is ${Math.round(miles.value * 1.609344)} km.`; localStorage.setItem('done', JSON.stringify([miles.value + ' miles']))"></label><p id="kilometres"></p>"#;
    let script: Script = |_| &[r#"tap "Convert""#, r#"type "Miles" "50""#, r#"expect "That is 80 km.""#, r#"done "80 km.""#];
    let Some(went) = run_on("converter.html", CONVERTER, "How many kilometres are 50 miles?", script).await else { return };
    assert!(matches!(went.outcome, Outcome::Done(_)) && went.asked.len() == 1, "{:?}\n{}", went.outcome, went.asked.join("\n---\n"));
    assert!(went.receipt.contains("50 miles"), "{}", went.receipt);
}

/// The bar of Safari lies over a line or two, and below it the page goes on. Nobody was told of what lay there, and an answer of an exam was "not on this page" (on the phone,
/// 2026-12-31).
#[tokio::test]
async fn what_a_bar_lies_over_is_read_and_pressed() {
    let answers: String = (1..=60).map(|number| format!(r#"<p><button onclick="localStorage.setItem('done', JSON.stringify([...JSON.parse(localStorage.getItem('done') ?? '[]'), 'Answer {number}'])); this.after(' Taken.')">Answer {number}</button></p>"#)).collect();
    let page = format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Answers</title><script>window.barLiesOver = true</script><h1>Answers</h1>{answers}<p style="height: 160px"></p>"#);
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    for (name, text) in [("answers.html", page.as_str()), ("receipt.html", &std::fs::read_to_string(pages().join("receipt.html")).expect("the receipt")), ("page.js", &std::fs::read_to_string(pages().join("page.js")).expect("its script"))] {
        std::fs::write(folder.join(name), text).expect("written");
    }
    let script: Script = |message| if message.contains("to its end.") { &[r#"done "Read.""#] } else { &["read down 5"] };
    let Some(went) = run_in(&folder, "answers.html", "Read all the answers.", script).await else { return };
    let told: BTreeSet<usize> = went.asked.concat().split("\"Answer ").skip(1).filter_map(|rest| rest.split('"').next()?.parse().ok()).collect();
    assert!(told.iter().copied().eq(1..=60), "never told: {:?}", (1..=60).filter(|number| !told.contains(number)).collect::<Vec<_>>());
    let seen: Vec<usize> = went.asked[0].split("\"Answer ").skip(1).filter_map(|rest| rest.split('"').next()?.parse().ok()).collect();
    let covered = (seen[0]..seen[seen.len() - 1]).find(|number| !seen.contains(number)).expect("the bar lies over one");
    // and it is pressed without anybody having read the page
    let names: &'static [&'static str] = Box::leak(Box::new([&*Box::leak(format!("tap \"Answer {covered}\"").into_boxed_str()), "done \"Done.\""]));
    let went = run_with(&folder, "answers.html", "Press it.", Box::new(move |_| names)).await.expect("the same browser");
    std::fs::remove_dir_all(&folder).expect("removed");
    assert!(went.receipt.contains(&format!("Answer {covered}")) && went.asked.len() == 1, "{covered}: {}\n{}", went.receipt, went.asked.join("\n---\n"));
}

/// What nobody who thinks may see is cut out of a page that is read at once as well.
#[tokio::test]
async fn numbers_further_down_are_hidden_when_a_page_is_read_at_once() {
    const ACCOUNT: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Account</title><h1>Account</h1><p style="height: 1500px">Your payments</p>
<p>Card 4539 1488 0343 6467</p><p>IBAN FI21 1234 5600 0007 85</p><label>Password <input type="password" value="hunter2-secret"></label><p>The rent is paid.</p>"#;
    let script: Script = |message| if message.contains("The rent is paid.") { &[r#"done "Read.""#] } else { &["read down 5"] };
    let Some(went) = run_on("account.html", ACCOUNT, "Is the rent paid?", script).await else { return };
    let told = went.asked.join("\n");
    assert!(told.contains("The rent is paid.") && told.contains("IBAN"), "{told}");
    assert!(["1488 0343", "1234 5600", "hunter2"].iter().all(|secret| !told.contains(secret)), "{told}");
}

/// A book of a library that was never made for phones is laid out 980 points wide, and Safari shows it smaller. All of its text is on the screen all the same.
#[tokio::test]
async fn a_page_that_was_not_made_for_phones_is_read_and_pressed() {
    let lines: String = (1..=120).map(|number| format!("<p>Line {number} of a page that is wider than the phone, with its middle far to the right of it.</p>")).collect();
    let page = r#"<!doctype html><meta charset="utf-8"><title>Old page</title><body style="margin: 0 180px">LINES<button onclick="localStorage.setItem('done', JSON.stringify(['Pressed at the end'])); this.after(' It is done.')">The end</button>"#;
    let script: Script = |message| if message.contains("Line 120 of") { &[r#"tap "The end""#, r#"expect "It is done.""#, r#"done "Done.""#] } else { &["read down 5"] };
    let Some(went) = run_on("old.html", &page.replace("LINES", &lines), "Read this page and press what stands at its end.", script).await else { return };
    let told = went.asked.join("\n");
    let unseen: Vec<usize> = (1..=120).filter(|line| !told.contains(&format!("Line {line} of"))).collect();
    assert!(unseen.is_empty(), "never shown: {unseen:?}");
    assert!(went.receipt.contains("Pressed at the end"), "{}", went.receipt);
}

/// With its own field out of sight, an answer was written into the field with the address, four times in 45 runs of the benchmark (2026-12-30). From there it goes to
/// a search engine.
#[tokio::test]
async fn an_answer_is_never_written_into_the_address() {
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    for name in ["page.js", "receipt.html", "style.css"] {
        std::fs::copy(pages().join(name), folder.join(name)).expect("copied");
    }
    let lines: String = (0..60).map(|number| format!("<p>Line {number}</p>")).collect();
    let page = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Question</title>LINES<label>Your answer <input oninput="localStorage.setItem('done', JSON.stringify(['Answer: ' + this.value]))"></label><p>End</p>"#;
    std::fs::write(folder.join("question.html"), page.replace("LINES", &lines)).expect("written");
    let went = run_in(&folder, "question.html", "The answer is 75.", |_| &[r#"type "Your answer" "75""#, r#"done "Done.""#]).await;
    std::fs::remove_dir_all(&folder).expect("removed");
    let Some(went) = went else { return };
    assert!(went.receipt.contains("Answer: 75"), "{}\n{}", went.receipt, went.asked.join("\n---\n"));
}

/// The button at the end of a form is often called like the heading above it. While only the heading was on the screen, a press on it was said to be done, and three thoughts
/// later the button was looked for (a return in the benchmark, 2026-12-31).
#[tokio::test]
async fn the_button_is_meant_and_not_the_heading_of_the_same_name() {
    let form = r#"<title>Order</title><h1>Order 12</h1><h2>Send back</h2><p style="height: 1400px">Possible for 30 days.</p><button onclick="note('sent back'); this.after(' It is registered.')">Send back</button>"#;
    let script: Script = |message| if message.contains("Order 12") { &[r#"tap "Send back""#, r#"expect "It is registered.""#, r#"done "Sent back.""#] } else { &[r#"done "Sent back.""#] };
    let Some(went) = run_through(&[("order.html", form)], "Send my order back.", script).await else { return };
    assert!(went.receipt.contains("sent back") && went.asked.len() == 1, "{}\n{}", went.receipt, went.asked.join("\n---\n"));
}

/// The name of a list of choices says what was sent back, too. Opened to look for the proof, it lay over the page, and whoever was asked then saw nothing but "0" and "1"
/// (a return in the benchmark, 2026-12-31).
#[tokio::test]
async fn no_list_of_choices_is_opened_to_look_for_a_proof() {
    const ORDER: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Order</title>
<h1>Order 12</h1><p>1 sent back</p><label>How many of the short cable <select><option>0</option><option>1</option></select></label>"#;
    let words = "Send one short cable back.";
    let parts = job::read(&[r#"part 1 "send one short cable back" in "Safari" proof "short cable" "Return""#.to_owned()], &|app| app == "Safari").expect("a part");
    let proof = Proof::of(&Job::new("a", words, false, parts, "2026-12-31T10:00:00".parse().expect("a time")), 1).expect("a proof");
    let folder = phone::nowhere();
    std::fs::create_dir_all(&folder).expect("a folder");
    for name in ["page.js", "receipt.html", "style.css"] {
        std::fs::copy(pages().join(name), folder.join(name)).expect("copied");
    }
    std::fs::write(folder.join("order.html"), ORDER).expect("written");
    let script: Script = |message| if message.contains("1 sent back") { &[r#"answer "1 sent back""#] } else { &[r#"fail "It is not there.""#] };
    let went = run_far(&folder, "order.html", words, Box::new(script), Duration::ZERO, Some(&proof)).await;
    std::fs::remove_dir_all(&folder).expect("removed");
    let Some(went) = went else { return };
    assert!(went.asked[0].contains(r#"text "1 sent back""#), "{}", went.asked.join("\n---\n"));
}

#[tokio::test]
async fn the_picture_is_of_the_whole_screen() {
    let Some(mut phone) = open(&pages(), "shop.html").await else { return };
    let picture = image::load_from_memory(&phone.picture().await.expect("a picture")).expect("a jpeg").into_rgb8();
    assert_eq!(picture.dimensions(), (620, 1347));
    // grey where the status bar is, white where the page begins
    assert!(picture.get_pixel(310, 20)[0] < 240 && picture.get_pixel(10, 100)[0] > 245);
}
