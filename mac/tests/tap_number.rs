//! "tap 2" goes straight to the press on a page that stands still, as "tap "Name"" does, and reads all of the page wherever something may be different from what the model saw.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use freefall::agent::Outcome;
use freefall::bridge::{BridgeDevice, BridgeReply, BridgeSender};
use phone::request::{Team, attempt, carry_out_on};
use phone::scene::Scene;
use phone::{Fate, Pace, World};
use tokio::sync::mpsc;
use tokio::time::Instant;

/// So long whoever thinks takes for each thought. What changes on a page of these tests does so in the middle of the second one, 5 s after the page was opened.
const THINKS: Duration = Duration::from_secs(3);

fn world(rows: &str, answer: u64) -> World {
    let scene = format!("== com.example.exam Exam\n# main\ntitle Exam\n{rows}\n# next\ntitle Next\nbutton Next answer -> !next\n");
    World::staged(Scene::read(&scene), &[], &[("com.example.exam", &["main"])], Pace { answer: Duration::from_millis(answer), blank: Duration::ZERO })
}

#[derive(Debug)]
struct Went {
    outcome: Outcome,
    looks: usize,
    /// What the phone asked its screen reader, and what went over the line to it, if there is one.
    questions: usize,
    calls: usize,
    takes: Duration,
    facts: Vec<String>,
    asked: Vec<String>,
}

/// Opens the page, looks at it, and says these lines, each group after a thought of its own. `line`: how long the way to the phone and back is, if it reads its pages itself.
async fn go(world: &World, thoughts: &[&[&str]], judge: &'static [&'static str], line: Option<Duration>) -> Went {
    let lines = |lines: &[&str]| -> &'static [&'static str] { lines.iter().map(|line| &*(*line).to_owned().leak()).collect::<Vec<&'static str>>().leak() };
    let mut team = Team::new(&["open \"Exam\"", "look"], judge);
    team.claude.takes = THINKS;
    thoughts.iter().for_each(|thought| team.claude.then(lines(thought)));
    team.claude.then(&["done \"Ok.\""]);
    let (start, calls) = (Instant::now(), Arc::new(AtomicUsize::new(0)));
    let mut own = world.phone(&Fate::new(&[]));
    let report = match line {
        None => carry_out_on(&mut own, "exam", Vec::new(), None, &mut team).await,
        Some(round_trip) => {
            let ((sender, mut pump), count) = (BridgeSender::new(), calls.clone());
            let there = tokio::spawn(async move {
                // two questions are on the way at once, and the phone takes one after the other
                let ((ask, mut asked), (tell, mut told)) = (mpsc::unbounded_channel(), mpsc::unbounded_channel());
                let phone = async {
                    while let Some((id, op, arrives)) = asked.recv().await {
                        tokio::time::sleep_until(arrives).await;
                        let reply = freefall::alone::perform(&mut own, op, "").await;
                        let _ = tell.send((id, reply, Instant::now() + round_trip / 2));
                    }
                };
                let mac = async {
                    let mut coming: VecDeque<(u64, BridgeReply, Instant)> = VecDeque::new();
                    loop {
                        let next = coming.front().map_or_else(|| Instant::now() + THINKS, |(.., arrives)| *arrives);
                        tokio::select! {
                            (id, op) = pump.next() => {
                                count.fetch_add(1, Ordering::Relaxed);
                                let _ = ask.send((id, op, Instant::now() + round_trip / 2));
                            }
                            Some(reply) = told.recv() => coming.push_back(reply),
                            () = tokio::time::sleep_until(next) => if let Some((id, reply, _)) = coming.pop_front() { pump.answer(id, reply) },
                        }
                    }
                };
                tokio::join!(phone, mac)
            });
            let report = carry_out_on(&mut BridgeDevice::new(sender), "exam", Vec::new(), None, &mut team).await;
            there.abort();
            report
        }
    };
    let takes = start.elapsed() - THINKS * u32::try_from(report.thoughts).expect("few thoughts");
    Went { outcome: report.outcome, looks: world.looks(), questions: world.questions(), calls: calls.load(Ordering::Relaxed), takes, facts: world.facts(), asked: team.claude.asked }
}

/// Ten answers. The heading is 1, so the first of them is 2.
fn exam() -> String {
    (1..=10).map(|answer| format!("button Answer {answer} -> pick; !answer {answer}\n")).collect()
}

/// Before, each number cost one reading of the page more than a name: with twelve things on it three round trips on a direct line, and 61 to 208 ms on the phone itself.
#[tokio::test(start_paused = true)]
async fn a_number_costs_no_reading_of_the_page() {
    for (answer, taps) in [(40, 1), (40, 10), (120, 1), (120, 10)] {
        let lines = |by_number: bool| (1..=taps).map(|at| if by_number { format!("tap {}", at + 1) } else { format!("tap \"Answer {at}\"") }).collect::<Vec<_>>();
        let mut went = Vec::new();
        for by_number in [true, false] {
            let (world, lines) = (world(&exam(), answer), lines(by_number));
            let thoughts: Vec<Vec<&str>> = lines.iter().map(|line| vec![line.as_str(), "look"]).collect();
            let thoughts: Vec<&[&str]> = thoughts.iter().map(Vec::as_slice).collect();
            went.push(go(&world, &thoughts, &["harmless"], None).await);
        }
        let (number, name) = (&went[0], &went[1]);
        println!("{answer} ms an answer, {taps} taps: by number {} looks, {} questions, {} ms; by name {}, {}, {} ms", number.looks, number.questions, number.takes.as_millis(), name.looks, name.questions, name.takes.as_millis());
        assert_eq!((&number.outcome, &number.facts), (&Outcome::Done("Ok.".into()), &(1..=taps).map(|at| format!("answer {at}")).collect::<Vec<_>>()));
        assert_eq!(number.looks, name.looks);
        // whether it still stands there, and whether its app is still in front, are asked together
        assert_eq!(number.questions, name.questions + 2 * taps);
        assert_eq!(number.takes, name.takes + Duration::from_millis(answer) * u32::try_from(taps).expect("few"));
    }
}

/// Where the phone reads its pages itself nothing has to change on it: an app of any age answers these questions.
#[tokio::test(start_paused = true)]
async fn a_phone_that_reads_by_itself_reads_no_page_for_a_number() {
    for round_trip in [40, 120] {
        let mut went = Vec::new();
        for line in ["tap 3", "tap \"Answer 2\""] {
            // a page takes the phone itself 60 ms
            went.push(go(&world(&exam(), 20), &[&[line, "look"]], &["harmless"], Some(Duration::from_millis(round_trip))).await);
        }
        let (number, name) = (&went[0], &went[1]);
        println!("{round_trip} ms to the phone: by number {} looks, {} calls, {} questions, {} ms; by name {}, {}, {}, {} ms", number.looks, number.calls, number.questions, number.takes.as_millis(), name.looks, name.calls, name.questions, name.takes.as_millis());
        assert_eq!((&number.outcome, &number.facts), (&Outcome::Done("Ok.".into()), &vec!["answer 2".to_owned()]));
        assert_eq!((number.looks, number.questions), (name.looks, name.questions + 2));
    }
}

/// What the page has written anew since the model saw it is not pressed for what it was, and what has gone is not pressed at all.
#[tokio::test(start_paused = true)]
async fn what_is_another_thing_by_now_is_looked_for_on_the_whole_page() {
    for (what, rows) in [
        ("another name", "button Row {count 5000} -> !pressed\ntext End"),
        ("gone", "[<5] button Row -> !pressed\ntext End"),
    ] {
        let went = go(&world(rows, 40), &[&["tap 2", "look"]], &["harmless"], None).await;
        assert_eq!(went.facts, Vec::<String>::new(), "{what}");
        assert!(went.asked[2].contains("item 2 is gone"), "{what}: {}", went.asked[2]);
    }
    // under the same number and name it cannot be pressed any more
    let went = go(&world("[<5] button Row -> !pressed\n[>5] off Row -> !pressed\ntext End", 40), &[&["tap 2", "look"]], &["harmless"], None).await;
    assert!(went.facts.is_empty() && went.asked[2].contains("\"Row\" is disabled"), "{}", went.asked[2]);
    // a text that is a wheel by now is read like one that always was: what sets something is read with its page
    let (was_text, was_wheel) = (world("[<5] text Row\n[>5] wheel Row = 3\ntext End", 40), world("wheel Row = 3\ntext End", 40));
    for world in [&was_text, &was_wheel] {
        go(world, &[&["tap 2", "look"]], &["harmless"], None).await;
    }
    assert_eq!(was_text.looks(), was_wheel.looks());
    // a button that stands further down
    assert!(more_readings("[>5] text New\nbutton Row -> !pressed\ntext End", &[&["tap 2", "look"]], &[&["tap \"Row\"", "look"]]).await > 0);
}

/// So many readings more than by its name.
async fn more_readings(rows: &str, by_number: &[&[&str]], by_name: &[&[&str]]) -> usize {
    let (number, name) = (go(&world(rows, 40), by_number, &["harmless"], None).await, go(&world(rows, 40), by_name, &["harmless"], None).await);
    assert_eq!((&number.outcome, &number.facts), (&name.outcome, &name.facts), "{by_number:?}: {:?}", number.asked);
    number.looks - name.looks
}

/// What may be for good, or takes its meaning from the page, is pressed on the page as it is now.
#[tokio::test(start_paused = true)]
async fn what_may_be_for_good_is_read_with_its_page() {
    for name in ["Sil", "Gönder", "Satın al", "Öde", "Tamam", "Onayla", "Evet"] {
        let rows = format!("text 1.250 TL\nbutton {name} -> !pressed; next\n");
        assert_eq!(more_readings(&rows, &[&["tap 3", "look"]], &[&[&format!("tap \"{name}\""), "look"]]).await, 1, "{name}");
    }
    assert_eq!(more_readings("switch Row = 0\n", &[&["tap 2", "look"]], &[&["tap \"Row\"", "look"]]).await, 1);
    // of what has no name nobody can tell whether it is still the same
    let went = [go(&world("button  -> !pressed\n", 40), &[&["tap 2", "look"]], &["harmless"], None).await, go(&world("button Row -> !pressed\n", 40), &[&["tap \"Row\"", "look"]], &["harmless"], None).await];
    assert_eq!((went[0].facts.len(), went[0].looks), (1, went[1].looks + 1));
    // nor is anything read past what hides a secret
    assert_eq!(more_readings("password Parola\nbutton Row -> !pressed\n", &[&["tap 3", "look"]], &[&["tap \"Row\"", "look"]]).await, 1);
}

#[tokio::test(start_paused = true)]
async fn a_page_that_moves_or_was_pressed_for_good_is_read() {
    const ROWS: &str = "button First -> !first; say One\nbutton Second -> !second; say Two\nbutton Sil -> !deleted; say Three\n";
    // the first press still shows its effect when the second one comes, so the page is read before it, and just as often as if somebody had looked at it in between
    assert_eq!(more_readings(ROWS, &[&["tap 2", "tap 3", "look"]], &[&["tap 2", "look"], &["tap 3", "look"]]).await, 0);
    // an app may say only now that it did not work
    let taps = |last: &'static str| [vec!["tap \"Sil\"", "look"], vec![last, "look"]];
    let (number, name) = (taps("tap 2"), taps("tap \"First\""));
    assert_eq!(more_readings(ROWS, &[&number[0], &number[1]], &[&name[0], &name[1]]).await, 1);
}

/// What lies over the app stands in no list, so all of it is asked for as before, and nothing of the app below it is pressed.
#[tokio::test(start_paused = true)]
async fn a_panel_is_read_as_before() {
    let mut asked = Vec::new();
    for line in ["tap 2", "tap \"Takvim, Dişçi, 15:00\""] {
        let world = world(&exam(), 40);
        let went = go(&world, &[&["show notifications", "look"], &[line, "look"]], &["harmless"], None).await;
        assert!(went.facts.is_empty() && went.asked[2].contains("2 button \"Takvim, Dişçi, 15:00\""), "{:?} {}", went.facts, went.asked[2]);
        asked.push(went.questions);
    }
    assert!(asked[0] > asked[1] + 10, "{asked:?}");
}

/// While the model was thinking the owner has gone somewhere else, or iOS asks something over the app, whose things still answer then.
#[tokio::test(start_paused = true)]
async fn nothing_is_pressed_in_an_app_that_is_not_in_front() {
    for happens in [World::look_elsewhere, World::ask_over_it] {
        let world = world(&exam(), 40);
        let elsewhere = world.clone();
        tokio::spawn(async move {
            tokio::time::sleep(THINKS + Duration::from_secs(2)).await;
            happens(&elsewhere);
        });
        let went = go(&world, &[&["tap 2", "look"]], &["harmless"], None).await;
        assert_eq!(went.facts, Vec::<String>::new());
        assert!(went.asked[2].contains("item 2 is gone"), "{}", went.asked[2]);
    }
}

/// The line breaks before the number is said, and in the middle of the question about it: the request ends with an error, and nothing was pressed.
#[tokio::test(start_paused = true)]
async fn a_line_that_breaks_ends_it_cleanly() {
    for after in [Duration::from_secs(2), Duration::from_millis(3400)] {
        let (world, fate) = (world(&exam(), 120), Fate::new(&[]));
        let mut team = Team::new(&["open \"Exam\"", "look"], &["harmless"]);
        team.claude.takes = THINKS;
        team.claude.then(&["tap 2", "look"]);
        let (line, watched) = (fate.clone(), world.clone());
        tokio::spawn(async move {
            // from the moment at which the model has seen the page
            while watched.looks() < 2 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            tokio::time::sleep(after).await;
            line.cut();
        });
        let report = attempt(&mut world.phone(&fate), "exam", Vec::new(), None, &mut team).await;
        assert!(report.is_err(), "{after:?}: {report:?}");
        assert_eq!((world.facts(), world.presses()), (Vec::<String>::new(), 0), "{after:?}");
    }
}

/// While the model thought, the clock ran on. That is no effect of the press, and the page that comes a moment after it is still waited for.
#[tokio::test(start_paused = true)]
async fn a_clock_is_not_taken_for_what_came_of_the_press() {
    for clock in ["text {every 1000}", "text {count 1000} left"] {
        for answer in [12, 40, 120] {
            let world = world(&format!("{clock}\nbutton Further -> later 450 next\n"), answer);
            let went = go(&world, &[&["tap 3", "look"]], &["harmless"], None).await;
            assert!(went.asked[2].contains("Next answer"), "{clock}, {answer} ms: {}", went.asked[2]);
        }
    }
}
