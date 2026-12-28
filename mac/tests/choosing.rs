//! Choosing things on a page that stays in place: the next name waits only a moment for a safe control, and the old wait for one that cannot be undone.

#[allow(dead_code, reason = "the jobs need more of it")]
mod phone;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use freefall::agent::{Agent, Event, Outcome, Report, Start, Task};
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::jobs::Book;
use freefall::seal::Seal;
use freefall::store::{Layouts, Passing, Plans};
use phone::request::Voice;
use phone::scene::Scene;
use phone::{Fate, Pace, World, catalog, nowhere};
use tokio::sync::watch;

const ALARM: &str = "
== com.apple.mobiletimer Saat
# alarm duzenle
title Alarmı Düzenle
text 07:00
button Pazartesi -> pick
button Salı -> pick
button Çarşamba -> pick
button Perşembe -> pick
button Cuma -> pick
";

const RISKY: &str = "
== com.apple.mobiletimer Saat
# alarm duzenle
title Alarmı Düzenle
text 07:00
button Pazartesi -> pick
button Gönder -> pick
";

const SAFE: &str = "
== com.apple.mobiletimer Saat
# alarm duzenle
title Alarmı Düzenle
text 07:00
button Pazartesi -> pick
button Salı -> pick
";

const LATER: &str = "
== com.apple.mobiletimer Saat
# alarm duzenle
title Alarmı Düzenle
text 07:00
button Pazartesi -> pick; later 200 detail
button Aday -> !old; pick
# detail
title Ayrıntı
button Aday -> !new; pick
";

struct Run {
    report: Report,
    steps: Vec<(String, f64, Option<String>)>,
    moves: usize,
    facts: Vec<String>,
    page: String,
}

fn alarm_phone(scene: &str) -> World {
    World::staged(Scene::read(scene), &[], &[("com.apple.mobiletimer", &["alarm duzenle"])], Pace { answer: Duration::from_millis(12), blank: Duration::ZERO })
}

async fn walk(world: World, lines: &'static [&'static str]) -> Run {
    let fate = Fate::new(&[]);
    let mut phone = world.phone(&fate);
    let mut claude = Voice::new(&["fail \"olmadı\""]);
    let mut judge = Judge::new(Voice::new(&["asked"]));
    let seal = Seal::new(&[7; 32]);
    let (mut jobs, mut plans, mut layouts) = (Passing::default(), Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("no layouts"));
    let (_stop, stopped) = watch::channel(false);
    let atlas = Atlas::default();
    let mut told = Told::new();
    let task = Task {
        request: "Alarm kur", words: "Alarm kur", plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), atlas: &atlas, told: &mut told, his: Vec::new(), is_following: false, is_called: true,
        known: lines.iter().map(|line| (*line).to_owned()).collect(), limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: None }, book: Book::new(&mut jobs, "a1", "Alarm kur", None), hands: None, web: None, stopped,
    };
    let steps = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&steps);
    let notify = move |event: Event| {
        if let Event::Step { line, ms, problem, .. } = event {
            seen.lock().expect("steps").push((line, ms, problem));
        }
    };
    let catalog = catalog();
    let report = Agent::run(&mut phone, &mut claude, &catalog, task, Start::Blank, &notify).await.expect("the phone is there");
    let steps = steps.lock().expect("steps").clone();
    Run { report, steps, moves: world.moves(), facts: world.facts(), page: world.page() }
}

fn tap_times(run: &Run) -> Vec<f64> {
    run.steps.iter().filter(|(line, ..)| line.starts_with("tap ")).map(|(_, ms, _)| *ms).collect()
}

#[tokio::test(start_paused = true)]
async fn choosing_five_weekdays_in_place_does_not_wait_for_quiet_each_time() {
    const LINES: &[&str] = &[
        "tap \"Pazartesi\"",
        "tap \"Salı\"",
        "tap \"Çarşamba\"",
        "tap \"Perşembe\"",
        "tap \"Cuma\"",
        "done \"Tamam.\"",
    ];
    let run = walk(alarm_phone(ALARM), LINES).await;
    assert!(matches!(run.report.outcome, Outcome::Done(_)), "{:?}", run.report.outcome);
    let times = tap_times(&run);
    assert_eq!(times.len(), 5, "{:?}", run.steps);
    assert!(run.report.page.lines().any(|line| line.contains("\"Cuma\"") && line.contains("selected")), "{}", run.report.page);
    for (index, ms) in times.iter().enumerate().skip(1) {
        assert!(*ms < 500.0, "tap {index} took {ms} ms; all taps: {times:?}");
    }
    assert_eq!(run.moves, 0, "the page did not move; taps: {times:?}");
    println!("five weekdays: taps {times:?}, moves {}, presses {}", run.moves, times.len());
}

#[tokio::test(start_paused = true)]
async fn a_risky_button_in_place_keeps_the_full_wait() {
    const RISKY_LINES: &[&str] = &["tap \"Pazartesi\"", "tap \"Gönder\"", "expect \"Gönder\"", "done \"Tamam.\""];
    const SAFE_LINES: &[&str] = &["tap \"Pazartesi\"", "tap \"Salı\"", "done \"Tamam.\""];
    let risky = walk(alarm_phone(RISKY), RISKY_LINES).await;
    let safe = walk(alarm_phone(SAFE), SAFE_LINES).await;
    assert!(matches!(risky.report.outcome, Outcome::Done(_)), "{:?}; steps {:?}", risky.report.outcome, risky.steps);
    assert!(matches!(safe.report.outcome, Outcome::Done(_)), "{:?}; steps {:?}", safe.report.outcome, safe.steps);
    let risky_ms = tap_times(&risky)[1];
    let safe_ms = tap_times(&safe)[1];
    println!("risky taps {:?}, safe taps {:?}", tap_times(&risky), tap_times(&safe));
    assert!(risky_ms >= 600.0, "the risky tap took {risky_ms} ms; all taps: {:?}", tap_times(&risky));
    assert!(safe_ms < 500.0, "the safe tap took {safe_ms} ms; all taps: {:?}", tap_times(&safe));
}

#[tokio::test(start_paused = true)]
async fn a_page_that_comes_later_presses_its_own_row_not_the_old_one() {
    const LINES: &[&str] = &["tap \"Pazartesi\"", "tap \"Aday\"", "done \"Tamam.\""];
    let scene = Scene::read(LATER);
    assert!(scene.dead_ends().is_empty(), "{:?}", scene.dead_ends());
    let run = walk(alarm_phone(LATER), LINES).await;
    assert!(matches!(run.report.outcome, Outcome::Done(_)), "{:?}; steps {:?}", run.report.outcome, run.steps);
    assert_eq!(run.page, "detail", "steps {:?}", run.steps);
    assert!(run.facts.contains(&"new".to_owned()) && !run.facts.contains(&"old".to_owned()), "{:?}", run.facts);
    println!("later: taps {:?}, moves {}, page {}, facts {:?}", tap_times(&run), run.moves, run.page, run.facts);
}
