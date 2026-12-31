//! A page that was pushed on is looked at until it holds still: with one look less than until 2026-12-31 where that says as much, and with as many as before where it does not.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::time::Duration;

use freefall::agent::Outcome;
use freefall::ax::{Act, act};
use freefall::core::action::Direction;
use freefall::core::screen::{self, Screen};
use freefall::ports::Device;
use freefall::watch::{Until, Wait, anchor, look_until};
use phone::request::{Team, carry_out};
use phone::{Fate, Pace, SimulatedPhone, World};
use tokio::time::{Instant, sleep};

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn lines(from: usize, to: usize) -> Vec<String> {
    (from..=to).map(|number| format!("{number}. satır")).collect()
}

/// A long page of an app that answers a question after so long and slides for so long when it is pushed, open and read once.
async fn long_page(answer: u64, rolls: u64) -> (World, SimulatedPhone, Screen) {
    let world = World::paced(Pace { answer: ms(answer), blank: Duration::ZERO });
    world.publish(lines(1, 60));
    world.rolls(ms(rolls));
    let mut phone = world.phone(&Fate::new(&[]));
    phone.open("com.apple.mobilesafari", Some("https://ornek.fi/kosullar")).await.expect("the page");
    let now = phone.read_front("", &Screen::default()).await.expect("a reading");
    (world, phone, now)
}

/// What a push took and showed.
#[derive(Debug)]
struct Push {
    looks: usize,
    questions: usize,
    takes: Duration,
    /// All stood where it stays.
    is_at_rest: bool,
    screen: Screen,
}

async fn push(world: &World, phone: &mut SimulatedPhone, now: Screen, is_as_before: bool) -> Push {
    let (looks, questions, start) = (world.looks(), world.questions(), Instant::now());
    let screen = if is_as_before {
        // as it was written until 2026-12-31: the look that saw the page move was thrown away
        assert!(act(phone.eyes(), anchor(&now).expect("a line"), Act::PageDown).await.expect("an answer"));
        look_until(phone, "", &now, &Until::of(Wait::ForChange(ms(300)), &now)).await.expect("a look");
        look_until(phone, "", &now, &Until::of(Wait::ForRest(ms(1800)), &now)).await.expect("a look").screen
    } else {
        phone.read_on("", now, Direction::Down, 1, usize::MAX, None).await.expect("a page").now
    };
    let (looks, questions, takes) = (world.looks() - looks, world.questions() - questions, start.elapsed());
    sleep(ms(3000)).await;
    let later = phone.read_front("", &screen).await.expect("a reading");
    Push { looks, questions, takes, is_at_rest: screen::reads_the_same(&screen, &later) && screen::stands_the_same(&screen, &later), screen }
}

async fn both(answer: u64, rolls: u64) -> (Push, Push) {
    let (world, mut phone, now) = long_page(answer, rolls).await;
    let before = push(&world, &mut phone, now, true).await;
    let (world, mut phone, now) = long_page(answer, rolls).await;
    (before, push(&world, &mut phone, now, false).await)
}

#[tokio::test(start_paused = true)]
async fn a_page_that_is_there_at_once_takes_one_look_less() {
    for (answer, saved) in [(40, 160), (120, 480)] {
        let (before, now) = both(answer, 0).await;
        println!("{answer} ms: {} looks, {} questions, {:?} -> {} looks, {} questions, {:?}", before.looks, before.questions, before.takes, now.looks, now.questions, now.takes);
        assert_eq!((before.looks, now.looks), (3, 2));
        assert_eq!(before.takes - now.takes, ms(saved));
        // all lines of the page are in its list, also those that cannot be seen
        assert_eq!((before.questions, now.questions), (193, 129));
        assert!(now.is_at_rest && screen::reads_the_same(&before.screen, &now.screen));
    }
    // where a look is over in 48 ms, two of them say too little, and it stays as it was
    let (before, now) = both(12, 0).await;
    assert_eq!((before.looks, before.takes), (now.looks, now.takes));
}

/// The first look that sees a page move sees it on its way. The lines may read the same in the next one, too.
#[tokio::test(start_paused = true)]
async fn a_page_that_slides_is_waited_for_at_least_as_well_as_before() {
    let mut worse = Vec::new();
    let (mut at_rest_before, mut at_rest_now, mut all) = (0, 0, 0);
    for answer in [12, 20, 30, 40, 80, 120] {
        for rolls in (0..=1000).step_by(100) {
            let (before, now) = both(answer, rolls).await;
            (all, at_rest_before, at_rest_now) = (all + 1, at_rest_before + usize::from(before.is_at_rest), at_rest_now + usize::from(now.is_at_rest));
            if (before.is_at_rest && !now.is_at_rest) || now.looks > before.looks {
                worse.push(format!("{answer} ms an answer, sliding {rolls} ms: {} looks {:?} at rest {} -> {} looks {:?} at rest {}", before.looks, before.takes, before.is_at_rest, now.looks, now.takes, now.is_at_rest));
            }
        }
    }
    println!("of {all}: {at_rest_before} at rest before, {at_rest_now} now");
    assert!(worse.is_empty(), "{} worse:\n{}", worse.len(), worse.join("\n"));
}

/// The end of a page that has more for whoever comes there.
async fn at_the_end(answer: u64, growth: Vec<(Duration, bool, Vec<String>)>, is_as_before: bool) -> Push {
    let world = World::paced(Pace { answer: ms(answer), blank: Duration::ZERO });
    world.publish(lines(1, 20));
    world.grows(growth);
    let mut phone = world.phone(&Fate::new(&[]));
    phone.open("com.apple.mobilesafari", Some("https://ornek.fi/kosullar")).await.expect("the page");
    let now = phone.read_front("", &Screen::default()).await.expect("a reading");
    push(&world, &mut phone, now, is_as_before).await
}

#[tokio::test(start_paused = true)]
async fn a_page_that_says_it_is_loading_is_waited_for() {
    for answer in [12, 40, 120] {
        let came = at_the_end(answer, vec![(ms(1000), true, lines(21, 40))], false).await;
        assert!(came.screen.items.iter().any(|item| item.label == "21. satır"), "{answer} ms: {came:?}");
        assert!(!came.screen.is_loading && came.is_at_rest);
    }
}

/// Lines that come later without a word. Nobody can wait for them for ever: this is how late they may come and still be read.
async fn latest(answer: u64, is_as_before: bool) -> u64 {
    let mut latest = 0;
    for after in (0..1200).step_by(20) {
        let came = at_the_end(answer, vec![(ms(after), false, lines(21, 40))], is_as_before).await;
        if came.screen.items.iter().any(|item| item.label == "21. satır") {
            latest = after;
        }
    }
    latest
}

#[tokio::test(start_paused = true)]
async fn how_late_something_may_come_without_a_word() {
    for answer in [12, 20, 40, 120] {
        let (before, now) = (latest(answer, true).await, latest(answer, false).await);
        println!("{answer} ms an answer: up to {before} ms before, {now} ms now");
        // at least two looks of the phone itself after it was seen to move
        assert!(now >= 120.min(before), "{answer} ms an answer: {before} before, {now} now");
    }
}

/// The whole request: a list that has more for whoever comes to its end, three times, and says that it is loading. Everything of it is told, once and in its order.
#[tokio::test(start_paused = true)]
async fn a_list_that_grows_three_times_is_read_to_its_end() {
    for (answer, rolls) in [(40, 0), (40, 300), (120, 0), (120, 300)] {
        let world = World::paced(Pace { answer: ms(answer), blank: Duration::ZERO });
        world.publish(lines(1, 25));
        world.rolls(ms(rolls));
        world.grows((1..=3).map(|load| (ms(500), true, lines(load * 20 + 6, load * 20 + 25))).collect());
        let mut team = Team::new(&["open \"mobilesafari\" at \"https://ornek.fi/kosullar\"", "read down 100"], &["asked"]);
        team.claude.then(&["answer \"Hepsi bu.\""]);
        let start = Instant::now();
        let report = carry_out(&world, "ornek.fi/kosullar sayfasını sonuna kadar oku", Vec::new(), &mut team).await;
        println!("{answer} ms an answer, sliding {rolls} ms: {:?}, {} questions, {} looks", start.elapsed(), world.questions(), world.looks());
        assert_eq!((report.outcome, report.thoughts), (Outcome::Answer("Hepsi bu.".into()), 2));
        let read = team.claude.asked[1].split("<screen>").next().expect("what was read");
        let wrong: Vec<String> = lines(1, 85).into_iter().filter(|line| read.matches(&format!("\"{line}\"")).count() != 1).collect();
        assert!(wrong.is_empty() && read.contains("That is all there is."), "{answer} ms, sliding {rolls} ms, not told once: {wrong:?}");
    }
}
