//! A page is at rest although a clock runs on it, and one that still changes is not.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::time::Duration;

use freefall::agent::Outcome;
use freefall::core::screen::Screen;
use freefall::watch::{Looked, Until, Wait, look_until};
use phone::request::{Team, carry_out};
use phone::scene::Scene;
use phone::{Fate, Pace, World};
use tokio::time::Instant;

const LONGEST: Duration = Duration::from_millis(1800);
const TIMER: &str = "com.example.timer";

fn world(rows: &str, answer: u64) -> World {
    World::staged(Scene::read(&format!("== {TIMER} Timer\n# main\ntitle Timer\n{rows}")), &[], &[(TIMER, &["main"])], Pace { answer: Duration::from_millis(answer), blank: Duration::ZERO })
}

/// One wait of `look_until` for a page to come to rest: what was seen, how long it took and how many questions to the phone.
async fn rest(rows: &str, answer: u64) -> (Looked, Duration, usize) {
    let world = world(rows, answer);
    let phone = world.phone(&Fate::new(&[]));
    let (start, last) = (Instant::now(), Screen::default());
    let looked = look_until(&phone, "", &last, &Until::of(Wait::ForRest(LONGEST), &last)).await.expect("a page");
    (looked, start.elapsed(), world.questions())
}

/// Shows another time at every look.
const STOPWATCH: &str = "text {every 10}\nbutton Lap\nbutton Stop\n";
const COUNTDOWN: &str = "text {every 1000}\nbutton Lap\nbutton Stop\n";
const STILL: &str = "text Ready\nbutton Lap\nbutton Stop\n";

/// Two looks are enough. Before, a stopwatch took all of the 1.8 s: 350, 105 and 35 questions.
#[tokio::test(start_paused = true)]
async fn a_page_with_a_clock_is_at_rest_after_two_looks() {
    for (answer, most) in [(12, 80), (40, 260), (120, 760)] {
        for rows in [STILL, COUNTDOWN, STOPWATCH] {
            let (looked, took, questions) = rest(rows, answer).await;
            println!("{answer} ms: {} ms, {questions} questions", took.as_millis());
            assert!(looked.is_still && took < Duration::from_millis(most) && questions == 14, "{rows}{took:?}, {questions}");
        }
    }
}

/// What runs beside it does not hide that the page is not there yet.
#[tokio::test(start_paused = true)]
async fn a_page_that_still_changes_is_waited_for() {
    // a count, the words on a button and a page that is still loading, for a second each and then no more
    for change in ["[<1] text {count 10} of 90", "[<1] button Stop {count 10}", "[<1] spinner"] {
        for (answer, latest) in [(12, 1200), (40, 1400)] {
            let (looked, took, _) = rest(&format!("{STOPWATCH}{change}\n[>0.7] button Save\n"), answer).await;
            assert!(looked.is_still && looked.screen.items.iter().any(|item| item.label == "Save"), "{change}: {:?}", looked.screen.items);
            assert!((1000..latest).contains(&took.as_millis()), "{change}: {took:?}");
        }
    }
    // and one that never ends is waited for as long as before
    let (looked, took, _) = rest(&format!("{STOPWATCH}text {{count 10}} of 90\n"), 120).await;
    assert!(!looked.is_still && took >= LONGEST, "{took:?}");
}

/// A whole request on such a page, twelve times a press and a look at what came of it.
#[tokio::test(start_paused = true)]
async fn a_request_on_a_page_with_a_clock_waits_less() {
    // with the stopwatch 23.4 s and 1335 questions before, 30.1 s and 565 over a slow network
    for (answer, longest, most) in [(40, 11, 600), (120, 14, 260)] {
        for rows in [STILL, COUNTDOWN, STOPWATCH] {
            let world = world(rows, answer);
            let mut team = Team::new(&["open \"Timer\"", "look"], &["harmless"]);
            for _ in 0..11 {
                team.claude.then(&["tap \"Lap\"", "look"]);
            }
            team.claude.then(&["done \"Ok.\""]);
            let start = Instant::now();
            let report = carry_out(&world, "timer", Vec::new(), &mut team).await;
            println!("{answer} ms: {:.1} s, {} questions, {} thoughts", start.elapsed().as_secs_f64(), world.questions(), report.thoughts);
            assert_eq!((report.outcome, report.thoughts), (Outcome::Done("Ok.".into()), 13));
            assert!(start.elapsed() < Duration::from_secs(longest) && world.questions() < most);
        }
    }
}

/// A name that is not there is looked for elsewhere as soon as on a page without a clock. In an exam against the time each took 3 s (on the phone, 2026-12-31).
#[tokio::test(start_paused = true)]
async fn a_name_that_is_missing_is_not_waited_for_because_of_a_clock() {
    let mut took = Vec::new();
    for rows in [STILL, STOPWATCH] {
        let world = world(rows, 40);
        let mut team = Team::new(&["open \"Timer\"", "look"], &["harmless"]);
        team.claude.then(&["tap \"Reset\""]);
        team.claude.then(&["fail \"Yok.\""]);
        let start = Instant::now();
        let report = carry_out(&world, "timer", Vec::new(), &mut team).await;
        assert!(matches!(report.outcome, Outcome::Failed(_)), "{:?}", report.outcome);
        took.push(start.elapsed());
    }
    assert!(took[1] < took[0] + Duration::from_millis(300), "without a clock and with one: {took:?}");
}
