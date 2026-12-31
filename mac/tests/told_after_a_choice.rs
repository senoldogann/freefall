//! What passes between the last step of an answer that ends with `look` and the page being told. A choice on a page of the web leaves the page where it is, so that page is told as soon
//! as it holds still; wherever something may still make way it is waited for as before.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use freefall::agent::{Agent, AgentError, Event, Outcome, Report, Start, Task};
use freefall::bridge::{BridgeDevice, BridgeSender};
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::core::numbers::Numbers;
use freefall::jobs::Book;
use freefall::ports::Device;
use freefall::seal::Seal;
use freefall::store::{Layouts, Passing, Plans};
use phone::request::Voice;
use phone::scene::Scene;
use phone::{Fate, Pace, World, catalog, nowhere};
use tokio::sync::watch;
use tokio::time::Instant;

const SAFARI: &str = "com.apple.mobilesafari";

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Safari with these pages, the first of them open.
fn safari(pages: &str, answer: u64) -> World {
    let scene = Scene::read(&format!("== {SAFARI} Safari\n{pages}"));
    assert_eq!(scene.dead_ends(), Vec::<String>::new());
    let first = pages.lines().find_map(|line| line.strip_prefix("# ")).expect("a page").to_owned();
    World::staged(scene, &[], &[(SAFARI, &[first.as_str()])], Pace { answer: ms(answer), blank: Duration::ZERO })
}

struct Went {
    report: Result<Report, AgentError>,
    /// From the end of each `look` until the page was told.
    gaps: Vec<Duration>,
    /// What whoever thinks was told.
    asked: Vec<String>,
}

impl Went {
    fn gap(&self) -> Duration {
        self.gaps[0]
    }
}

async fn ask(phone: &mut impl Device, mut claude: Voice, stopped: watch::Receiver<bool>) -> Went {
    let (seal, words) = (Seal::new(&[7; 32]), "Soruları cevapla");
    let (mut plans, mut layouts) = (Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("nothing kept"));
    let (mut jobs, mut judge) = (Passing::default(), Judge::new(Voice::new(&["harmless"])));
    let task = Task {
        numbers: &mut Numbers::default(),
        request: words, words, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(),
        limits: Limits { may_change: true, apps: None }, consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: None }, book: Book::new(&mut jobs, "a1", words, None), hands: None, web: None, vault: &[], stopped,
    };
    let (looked, gaps) = (Mutex::new(None), Mutex::new(Vec::new()));
    let notify = |event: Event| match event {
        Event::Step { line, .. } => *looked.lock().expect("nobody fell") = (line == "look").then(Instant::now),
        Event::Shown { .. } => gaps.lock().expect("nobody fell").extend(looked.lock().expect("nobody fell").take().map(|at: Instant| at.elapsed())),
        _ => {}
    };
    let report = Agent::run(phone, &mut claude, &catalog(), task, Start::Blank, &notify).await;
    Went { report, gaps: gaps.into_inner().expect("nobody fell"), asked: claude.asked }
}

/// One press and a look at what came of it, by whoever thinks no longer than an instant.
async fn press(world: &World, lines: &'static [&'static str]) -> Went {
    let mut claude = Voice::new(lines);
    claude.then(&["done \"Oldu.\""]);
    let (_stop, stopped) = watch::channel(false);
    ask(&mut world.phone(&Fate::new(&[])), claude, stopped).await
}

/// A test of so many questions, as they stand on the web: the answer that was chosen is marked, and below it come what is right and the way on.
fn questions(many: usize) -> String {
    (1..=many).map(|at| format!("# soru{at}\nbutton Sayfa Menüsü\nfield Adres = ornek.fi\nbutton yenile\nwebtitle Soru {at}\nwebbutton Evet -> pick; +s{at}\nwebbutton Hayır\n[s{at}] webtext Doğru cevap.\n[s{at}] webbutton Sonraki -> soru{}\n", at + 1)).collect::<String>()
        + &format!("# soru{}\nwebtitle Sonuç\n", many + 1)
}

/// The answers one after another, each with a look, on the phone here or over a line: how long it took, what the phone was asked and what went over the line.
async fn answered(many: usize, answer: u64, line: Option<u64>) -> (Duration, usize, usize, Vec<Duration>) {
    let world = safari(&questions(many), answer);
    let mut claude = Voice::new(&["tap \"Evet\"", "look"]);
    claude.then(&["tap \"Sonraki\"", "look"]);
    for _ in 1..many {
        claude.then(&["tap \"Evet\"", "look"]);
        claude.then(&["tap \"Sonraki\"", "look"]);
    }
    claude.then(&["done \"Bitti.\""]);
    let (_stop, stopped) = watch::channel(false);
    let (start, sent) = (Instant::now(), Arc::new(AtomicUsize::new(0)));
    let went = match line {
        None => ask(&mut world.phone(&Fate::new(&[])), claude, stopped).await,
        Some(round_trip) => {
            let (sender, mut pump) = BridgeSender::new();
            let (mut own, noted) = (world.phone(&Fate::new(&[])), sent.clone());
            let there = tokio::spawn(async move {
                loop {
                    let (id, op) = pump.next().await;
                    noted.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(ms(round_trip / 2)).await;
                    let reply = freefall::alone::perform(&mut own, op, "").await;
                    tokio::time::sleep(ms(round_trip / 2)).await;
                    pump.answer(id, reply);
                }
            });
            let went = ask(&mut BridgeDevice::new(sender), claude, stopped).await;
            there.abort();
            went
        }
    };
    let report = went.report.expect("the phone is there");
    assert_eq!((report.outcome, report.thoughts, world.page()), (Outcome::Done("Bitti.".into()), 2 * many + 1, format!("soru{}", many + 1)));
    // each choice is told with what came below it
    let told = went.asked.iter().filter(|message| message.contains("Doğru cevap.") && message.contains("\"Sonraki\"") && message.contains("selected")).count();
    assert_eq!(told, many);
    (start.elapsed(), world.questions(), sent.load(Ordering::SeqCst), went.gaps)
}

/// The page was held back until 0.65 s after the press, as if another one were sliding over it, and read again and again meanwhile.
#[tokio::test(start_paused = true)]
async fn a_page_on_which_something_was_chosen_is_told_as_soon_as_it_holds_still() {
    // how long one answer of the phone takes, the way over the line if there is one, and the most that may pass
    for (answer, line, most) in [(12, None, 330), (40, None, 330), (120, None, 500), (12, Some(40), 330), (12, Some(120), 330)] {
        let (_, _, _, gaps) = answered(1, answer, line).await;
        println!("{answer} ms an answer, line {line:?}: {gaps:?}");
        assert!(gaps[0] < ms(most), "{answer} ms an answer, line {line:?}: {:?}", gaps[0]);
    }
}

#[tokio::test(start_paused = true)]
async fn a_test_of_twelve_questions_is_done_sooner_and_with_fewer_questions_to_the_phone() {
    // before: 9.40 s and 2747 questions, 12.60 s and 1031, 20.52 s and 503 (there the looks alone take as long), 10.53 s, 1174 and 158 over the line, 15.44 s, 635 and 109
    for (answer, line, longest, most, most_sent) in [(12, None, 4300, 1200, 0), (40, None, 8400, 640, 0), (120, None, 20600, 510, 0), (12, Some(40), 6900, 640, 110), (12, Some(120), 13700, 510, 100)] {
        let (took, questions, sent, gaps) = answered(12, answer, line).await;
        assert!(took < ms(longest) && questions <= most && sent <= most_sent, "{answer} ms an answer, line {line:?}: {took:?}, {questions} questions, {sent} over the line");
        println!("{answer} ms an answer, line {line:?}: {:.2} s, {questions} questions, {sent} over the line, choices {:?}, pages {:?}", took.as_secs_f64(), gaps[0], gaps[1]);
    }
}

/// "Gönderiliyor" says that another page is on its way, and nothing was chosen: whoever was told of this one would think about it for nothing.
#[tokio::test(start_paused = true)]
async fn a_page_that_is_sending_something_is_waited_for_as_before() {
    for answer in [12, 40, 120] {
        for later in [100, 200, 300, 400, 500] {
            let world = safari(&format!("# form\nwebtitle Form\nwebbutton Gönder -> say Gönderiliyor; later {later} son\n# son\nwebtitle Ulaştı\n"), answer);
            let went = press(&world, &["tap \"Gönder\"", "look"]).await;
            assert!(went.asked[1].contains("Ulaştı"), "{answer} ms an answer, after {later} ms: {}", went.asked[1]);
        }
    }
}

/// In an app two pages can be read while one slides over the other, also where a row was selected first.
#[tokio::test(start_paused = true)]
async fn a_page_of_an_app_is_waited_for_as_before() {
    let scene = Scene::read("== com.example.app App\n# liste\ntitle Liste\nbutton Bir -> pick; +geliyor\n[geliyor] text Ayrıntı\n");
    let world = World::staged(scene, &[], &[("com.example.app", &["liste"])], Pace { answer: ms(40), blank: Duration::ZERO });
    let went = press(&world, &["tap \"Bir\"", "look"]).await;
    assert!(went.gap() > ms(330), "{:?}", went.gap());
}

/// What says that it is loading, and what goes on changing, is waited for after a choice, too.
#[tokio::test(start_paused = true)]
async fn a_choice_that_is_still_loading_is_waited_for() {
    for (busy, answer) in [("spinner", 12), ("spinner", 40), ("webtext {count 10} kaldı", 12), ("webtext {count 10} kaldı", 40)] {
        let world = safari(&format!("# soru\nwebbutton Evet -> pick; +s\n[s, !bitti] {busy}\n[hazır] webtext Doğru cevap.\n"), answer);
        let there = world.clone();
        tokio::spawn(async move {
            tokio::time::sleep(ms(1300)).await;
            there.raise("hazır");
            // what was awaited stands there before the page says that it has come
            tokio::time::sleep(ms(50)).await;
            there.raise("bitti");
        });
        let went = press(&world, &["tap \"Evet\"", "look"]).await;
        println!("{busy}, {answer} ms an answer: {:?}", went.gap());
        assert!(went.asked[1].contains("Doğru cevap."), "{busy}, {answer} ms an answer: {}", went.asked[1]);
    }
}

/// The bars of Safari are there before the page, and they hold still.
#[tokio::test(start_paused = true)]
async fn the_bars_of_safari_are_no_page() {
    for (answer, comes) in [(12, 0.5), (12, 1.2), (40, 0.5), (40, 1.2)] {
        let world = safari(&format!("# sayfa at sayfa.example\nbutton Sayfa Menüsü\nfield Adres = sayfa.example\n[<{comes}] button Kapat\n[>{comes}] button yenile\n[>{comes}] webtitle Haberler\n"), answer);
        let went = press(&world, &["open \"Safari\" at \"https://sayfa.example\"", "look"]).await;
        assert!(went.asked[1].contains("Haberler"), "{answer} ms an answer, after {comes} s: {}", went.asked[1]);
    }
}

/// A choice that the phone shows only so long after the press, with what comes below it so much later still.
async fn chosen_on_the_phone(shows: u64, below: u64) -> Went {
    let world = safari("# soru\nwebtitle Soru\n[!s] webbutton Evet -> +basıldı\n[s] *webbutton Evet\nwebbutton Hayır\n[s] webtext Kaydedildi.\n[doğru] webtext Doğru cevap.\n", 12);
    let there = world.clone();
    tokio::spawn(async move {
        while there.presses() == 0 {
            tokio::time::sleep(ms(1)).await;
        }
        tokio::time::sleep(ms(shows)).await;
        there.raise("s");
        tokio::time::sleep(ms(below)).await;
        there.raise("doğru");
    });
    press(&world, &["tap \"Evet\"", "look"]).await
}

/// On the phone a page changes 0.27 s after the press (research_notes/2026-12-29-faster-hands.md), so of the 0.65 s less was left to wait for.
#[tokio::test(start_paused = true)]
async fn at_the_pace_of_the_phone_a_choice_is_told_a_quarter_of_a_second_sooner() {
    let went = chosen_on_the_phone(270, 5000).await;
    println!("shown after 270 ms: {:?}", went.gap());
    // before: 0.40 s
    assert!(went.gap() < ms(120) && went.asked[1].contains("Kaydedildi.") && went.asked[1].contains("selected"), "{:?}: {}", went.gap(), went.asked[1]);
}

/// What comes below a choice without a word, how late it may come and still be told. Whoever thinks looks again for what comes later, as he had to after 0.65 s.
#[tokio::test(start_paused = true)]
async fn how_late_something_may_come_below_a_choice() {
    for shows in [0, 270] {
        let mut latest = 0;
        for below in (0..800).step_by(20) {
            if chosen_on_the_phone(shows, below).await.asked[1].contains("Doğru cevap.") {
                latest = below;
            }
        }
        println!("shown after {shows} ms: what comes up to {latest} ms later is told");
        // a look less than `QUIET_IN_PLACE` after the press; before it was a look less than 0.65 s
        assert!(shows + latest >= 200, "{latest} ms");
    }
}

/// Safari loads a page anew now and then, and all of its numbers are others then. If that comes after a choice was told, a number of the page from before presses nothing, and the
/// name presses what is there now.
#[tokio::test(start_paused = true)]
async fn a_page_that_is_loaded_anew_after_a_choice_is_never_pressed_wrongly() {
    for later in [100, 200, 300, 500, 800] {
        for (line, does) in [("tap 3", false), ("tap \"Hayır\"", true)] {
            let world = safari(&format!("# soru\nwebtitle Soru\nwebbutton Evet -> pick; +s; later {later} anew\nwebbutton Hayır -> !eski\n[s] webtext Kaydedildi.\n# anew\nwebtitle Soru\nwebtext Kaydedildi.\nwebbutton Hayır -> !yeni\nwebbutton Evet -> !yanlış\n"), 12);
            let mut claude = Voice::new(&["tap \"Evet\"", "look"]);
            claude.takes = ms(1000);
            claude.then(if does { &["tap \"Hayır\"", "look"] } else { &["tap 3", "look"] });
            claude.then(&["done \"Oldu.\""]);
            let (_stop, stopped) = watch::channel(false);
            let went = ask(&mut world.phone(&Fate::new(&[])), claude, stopped).await;
            let facts = world.facts();
            assert!(!facts.iter().any(|fact| fact == "yanlış" || fact == "eski"), "after {later} ms, {line}: {facts:?}\n{}", went.asked.join("\n---\n"));
            assert!(!does || facts == ["yeni"], "after {later} ms, {line}: {facts:?}");
        }
    }
}

/// A look that no step comes before reads the page as it is now.
#[tokio::test(start_paused = true)]
async fn a_look_by_itself_reads_the_page_anew() {
    let world = safari("# soru\nwebtitle Soru\n[>1] webtext Yeni\n", 40);
    let mut claude = Voice::new(&["look"]);
    claude.takes = ms(1500);
    claude.then(&["done \"Oldu.\""]);
    let (_stop, stopped) = watch::channel(false);
    let went = ask(&mut world.phone(&Fate::new(&[])), claude, stopped).await;
    assert!(!went.asked[0].contains("Yeni") && went.asked[1].contains("Yeni"), "{}", went.asked[1]);
}

/// While the page comes to rest he says "dur", or the phone goes away.
#[tokio::test(start_paused = true)]
async fn his_stop_and_a_broken_line_end_it() {
    let world = safari(&questions(1), 40);
    let (stop, stopped) = watch::channel(false);
    let after = async {
        while world.presses() == 0 {
            tokio::time::sleep(ms(5)).await;
        }
        tokio::time::sleep(ms(250)).await;
        stop.send_replace(true);
        std::future::pending::<()>().await;
    };
    let mut claude = Voice::new(&["tap \"Evet\"", "look"]);
    claude.then(&["tap \"Sonraki\"", "done \"Bitti.\""]);
    let mut phone = world.phone(&Fate::new(&[]));
    let went = tokio::select! { went = ask(&mut phone, claude, stopped) => went, () = after => unreachable!() };
    assert_eq!((went.report.expect("the phone is there").outcome, world.presses()), (Outcome::Stopped, 1));

    let (world, fate) = (safari(&questions(1), 40), Fate::new(&[]));
    let (_stop, stopped) = watch::channel(false);
    let after = async {
        while world.presses() == 0 {
            tokio::time::sleep(ms(5)).await;
        }
        tokio::time::sleep(ms(250)).await;
        fate.cut();
        std::future::pending::<()>().await;
    };
    let mut phone = world.phone(&fate);
    let went = tokio::select! { went = ask(&mut phone, Voice::new(&["tap \"Evet\"", "look"]), stopped) => went, () = after => unreachable!() };
    assert!(went.report.is_err() && world.presses() == 1);
}
