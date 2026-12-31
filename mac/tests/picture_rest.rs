//! A picture of the page that a step leads to is made while the page is looked at for the second time, and shown only if that look finds everything where the first one saw it. Until
//! 2026-12-31 it was asked for after that look, and the model waited for both.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use freefall::agent::{Agent, AgentError, Outcome, Report, Start, Task};
use freefall::bridge::{BridgeDevice, BridgeOp, BridgeReply, BridgeSender};
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::core::numbers::Numbers;
use freefall::jobs::Book;
use freefall::ports::Device;
use freefall::seal::Seal;
use freefall::store::{Layouts, Passing, Plans};
use phone::request::{Team, Voice};
use phone::scene::Scene;
use phone::{Fate, Film, Pace, World, catalog, nowhere};
use tokio::sync::watch;
use tokio::time::Instant;

/// So long iOS takes for a picture (on the phone, 2026-12-31).
const SHUTTER: Duration = Duration::from_millis(260);
const PANO: &str = "fi.pano";
const PRESS_AND_PICTURE: &[&str] = &["tap \"Sonraki\"", "picture"];
const PRESS_AND_LOOK: &[&str] = &["tap \"Sonraki\"", "look"];
/// So many of the pictures of a sliding page showed it on its way until 2026-12-31, because rest asks only what a page says and not where it
/// stands. That is still so where the page has not come to rest by the second look.
const SLIDING: usize = 50;
const READY: &[&str] = &["done \"Baktım.\""];

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// So many pages, each with a button to the next one. The last one has these lines, too.
fn world(answer: u64, pages: usize, last: &str) -> World {
    let mut scene = format!("== {PANO} Pano\n");
    for page in 0..=pages {
        let _ = write!(scene, "# p{page}\ntitle Soru {page}\ntext Şekle bak\n{}", if page == pages { last.to_owned() } else { format!("button Sonraki -> p{}\n", page + 1) });
    }
    let world = World::staged(Scene::read(&scene), &[], &[(PANO, &["p0"])], Pace { answer: ms(answer), blank: Duration::ZERO });
    world.exposes(SHUTTER);
    world
}

fn asks(first: &'static [&'static str], times: usize) -> Team {
    let mut team = Team::new(first, &["harmless"]);
    (1..times).for_each(|_| team.claude.then(first));
    team.claude.then(READY);
    team
}

/// One request, which may be stopped or cut off meanwhile.
async fn request(phone: &mut impl Device, team: &mut Team, stopped: watch::Receiver<bool>) -> Result<Report, AgentError> {
    let (seal, mut jobs) = (Seal::new(&[7; 32]), Passing::default());
    let mut plans = Plans::load_from(&nowhere(), &seal).expect("no plans");
    let Team { claude, judge, layouts, .. } = team;
    let (layouts, judge): (&mut Layouts, &mut Judge<Voice>) = (layouts, judge);
    let said = "ornek.fi/kosullar sayfasındaki şekillere bak";
    let task = Task {
        numbers: &mut Numbers::default(),
        request: said, words: said, plans: &mut plans, layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(judge), owner: None }, book: Book::new(&mut jobs, "a1", said, None), hands: None, web: None, vault: &[], stopped,
    };
    Agent::run(phone, claude, &catalog(), task, Start::Blank, &|_| {}).await
}

/// How far the phone is, and who reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Every question of a reading goes there and back.
    Asked,
    /// Our app reads for itself, at 12 ms a question, and answers over a line. One thing after the other, as `route` does it.
    Itself { line: Duration },
}

#[derive(Debug)]
struct Went {
    took: Duration,
    outcome: Outcome,
    questions: usize,
    /// What was sent over the line.
    ops: Vec<&'static str>,
}

async fn go(world: &World, way: Way, team: &mut Team) -> Went {
    let (_stop, stopped) = watch::channel(false);
    let (mut own, start) = (world.phone(&Fate::new(&[])), Instant::now());
    let ops = Arc::new(Mutex::new(Vec::new()));
    let report = match way {
        Way::Asked => request(&mut own, team, stopped).await,
        Way::Itself { line } => {
            let (sender, mut pump) = BridgeSender::new();
            let noted = ops.clone();
            let there = async move {
                let (mut lines, mut home) = (tokio::task::JoinSet::new(), tokio::task::JoinSet::new());
                let (send, mut come) = tokio::sync::mpsc::unbounded_channel();
                loop {
                    tokio::select! {
                        (id, op) = pump.next() => {
                            noted.lock().expect("nobody fell").push(op.name());
                            let (send, at) = (send.clone(), Instant::now() + line / 2);
                            lines.spawn(async move { tokio::time::sleep_until(at).await; let _ = send.send((id, op)); });
                        }
                        Some((id, op)) = come.recv() => {
                            let reply = match op {
                                BridgeOp::Picture => match own.picture().await {
                                    Ok(picture) => BridgeReply::Picture { image_b64: base64::Engine::encode(&base64::engine::general_purpose::STANDARD, picture) },
                                    Err(error) => BridgeReply::Error { text: error.to_string() },
                                },
                                op => freefall::alone::perform(&mut own, op, "").await,
                            };
                            home.spawn(async move { tokio::time::sleep(line / 2).await; (id, reply) });
                        }
                        Some(Ok((id, reply))) = home.join_next() => pump.answer(id, reply),
                    }
                }
            };
            let mut far = BridgeDevice::new(sender);
            tokio::select! {
                report = request(&mut far, team, stopped) => report,
                () = there => unreachable!("the phone never ends"),
            }
        }
    };
    let ops = ops.lock().expect("nobody fell").clone();
    Went { took: start.elapsed(), outcome: report.expect("the phone is there").outcome, questions: world.questions(), ops }
}

const WAYS: [Way; 5] = [Way::Asked, Way::Asked, Way::Itself { line: Duration::ZERO }, Way::Itself { line: Duration::from_millis(40) }, Way::Itself { line: Duration::from_millis(120) }];
const ANSWERS: [u64; 5] = [40, 120, 12, 12, 12];

/// What a picture costs beside a look at the same page: until 2026-12-31 all of the 260 ms and, over a line, the way there and back. Now it is what of the 260 ms is left when that look is
/// over, which asks three questions one after the other here.
#[tokio::test(start_paused = true)]
async fn a_picture_is_made_while_the_page_comes_to_rest() {
    const TIMES: usize = 12;
    let mut wrong = Vec::new();
    for (way, answer) in WAYS.into_iter().zip(ANSWERS) {
        let (seen, looked) = (world(answer, TIMES, "text Son\n"), world(answer, TIMES, "text Son\n"));
        let (mut team, mut other) = (asks(PRESS_AND_PICTURE, TIMES), asks(PRESS_AND_LOOK, TIMES));
        let (went, without) = (go(&seen, way, &mut team).await, go(&looked, way, &mut other).await);
        assert_eq!((&went.outcome, &without.outcome), (&Outcome::Done("Baktım.".into()), &Outcome::Done("Baktım.".into())));
        let each = (went.took.saturating_sub(without.took)) / TIMES as u32;
        println!("{way:?}, {answer} ms an answer: {TIMES} pictures in {:.2} s, {:.2} s without them, {each:?} each, {} pictures made, {} questions, {} ops", went.took.as_secs_f64(), without.took.as_secs_f64(), seen.shots().len(), went.questions, went.ops.len());
        // each is of the page it was asked for, there is one of each, and no question more than for a look
        let shots: Vec<String> = seen.shots().into_iter().map(|rows| rows[1].clone()).collect();
        assert_eq!(shots, (1..=TIMES).map(|page| format!("Soru {page}")).collect::<Vec<_>>());
        assert_eq!((team.claude.pictures.iter().filter(|was_there| **was_there).count(), went.questions), (TIMES, without.questions));
        let left = SHUTTER.saturating_sub(ms(3 * answer));
        if each != left {
            wrong.push(format!("{way:?}, {answer} ms an answer: a picture takes {each:?} more than a look, and not {left:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The button changes the page at once, and something else comes after so many milliseconds. What the model sees on the picture is what it reads beside it.
#[tokio::test(start_paused = true)]
async fn a_picture_of_a_page_that_went_on_is_thrown_away() {
    let (mut all, mut again, mut sooner, mut later, mut latest) = (0, 0, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    for (way, answer) in WAYS.into_iter().zip(ANSWERS) {
        for after in (0..1000).step_by(20) {
            let at = f64::from(after) / 1000.0;
            let page = format!("[<{at}] text Bir\n[>{at}] text İki\n[>{at}] text Üç\n");
            let world = self::world(answer, 1, &page);
            let mut team = asks(PRESS_AND_PICTURE, 1);
            let went = go(&world, way, &mut team).await;
            // as long as it took when the picture was asked for after the last look
            let before = go(&self::world(answer, 1, &page), way, &mut asks(PRESS_AND_LOOK, 1)).await.took + SHUTTER + if let Way::Itself { line } = way { line } else { Duration::ZERO };
            (sooner, later) = (sooner + before.saturating_sub(went.took), later + went.took.saturating_sub(before));
            latest = latest.max(went.took.saturating_sub(before));
            assert_eq!(went.outcome, Outcome::Done("Baktım.".into()));
            let picture = world.shown_on(team.claude.shown.last().expect("a picture"));
            let told = team.claude.asked.last().expect("a question");
            for line in ["Bir", "İki", "Üç"] {
                assert_eq!(told.contains(&format!("\"{line}\"")), picture.iter().any(|row| row == line), "{way:?}, {answer} ms an answer, something new after {after} ms: {picture:?}\n{told}");
            }
            assert!((1..=2).contains(&world.shots().len()), "{after} ms: {:?}", world.shots());
            (all, again) = (all + 1, again + usize::from(world.shots().len() == 2));
        }
    }
    println!("of {all}: {again} made twice; {sooner:?} sooner in all, and {later:?} later, {latest:?} at most");
    // the time of a picture that was made for nothing, less the look that has shown it
    assert!(latest < SHUTTER && later * 10 < sooner, "{later:?} later, {latest:?} at most");
}

/// A page that slides reads the same while it is on its way, so it has to stand where it stood as well. No picture that is made early may show a page elsewhere than where it stays.
#[tokio::test(start_paused = true)]
async fn a_picture_shows_a_page_where_it_stays() {
    let (mut all, mut elsewhere, mut worst) = (0, 0, 0.0_f64);
    for (way, answer) in WAYS.into_iter().zip(ANSWERS) {
        for rolls in (0..=1000).step_by(50) {
            let world = world(answer, 1, "text Son\n");
            world.publish((1..=60).map(|number| format!("{number}. satır")).collect());
            world.rolls(ms(rolls));
            let mut team = asks(&["open \"mobilesafari\" at \"https://ornek.fi/kosullar\"", "scroll down", "picture"], 1);
            go(&world, way, &mut team).await;
            assert!(team.claude.pictures[1] && (1..=2).contains(&world.shots().len()), "{way:?} {rolls} ms: {}", world.shots().len());
            let top = |shown: Vec<String>| shown[0].parse::<f64>().expect("the row at the top");
            let shown = top(world.shown_on(team.claude.shown.last().expect("a picture")));
            tokio::time::sleep(ms(3000)).await;
            world.phone(&Fate::new(&[])).picture().await.expect("a picture");
            let away = (top(world.shots().pop().expect("a picture")) - shown).abs();
            (all, elsewhere, worst) = (all + 1, elsewhere + usize::from(away > 0.05), worst.max(away));
        }
    }
    println!("of {all} pictures of a page that slides {elsewhere} show it on its way, by {worst:.2} rows at most");
    assert!(elsewhere <= SLIDING, "{elsewhere} of {all}");
}

#[tokio::test(start_paused = true)]
async fn nothing_is_pictured_while_a_page_loads() {
    for (way, answer) in WAYS.into_iter().zip(ANSWERS) {
        let world = world(answer, 1, "[<0.7] spinner\n[>0.7] text Geldi\n");
        let mut team = asks(PRESS_AND_PICTURE, 1);
        go(&world, way, &mut team).await;
        let shots = world.shots();
        assert!(shots.len() == 1 && shots[0].contains(&"Geldi".to_owned()), "{way:?}: {shots:?}");
        assert!(team.claude.pictures[1]);
    }
}

/// Not even one that nobody is shown: where the first look sees such a thing none is made, and where the second one does, none is handed on.
#[tokio::test(start_paused = true)]
async fn what_must_not_be_seen_is_not_pictured() {
    for (way, answer) in WAYS.into_iter().zip(ANSWERS) {
        for hidden in ["text IBAN: FI21 1234 5600 0007 85", "text Kart 4242 4242 4242 4242", "text Doğrulama kodunuz 482913", "password Parola"] {
            let world = world(answer, 1, &format!("{hidden}\n"));
            let mut team = asks(PRESS_AND_PICTURE, 1);
            go(&world, way, &mut team).await;
            assert_eq!((world.shots().len(), &team.claude.pictures[..]), (0, &[false, false][..]), "{way:?} {hidden}");
            for after in (20..=600).step_by(20) {
                let world = self::world(answer, 1, &format!("[>{}] {hidden}\n", f64::from(after) / 1000.0));
                let mut team = asks(PRESS_AND_PICTURE, 1);
                go(&world, way, &mut team).await;
                let is_known = team.claude.asked[1].contains("cannot be looked at");
                assert!(!team.claude.pictures[1] || !is_known, "{way:?} {hidden} after {after} ms");
                if let Some(picture) = team.claude.shown.last() {
                    let shown = world.shown_on(picture);
                    assert!(!shown.iter().any(|row| hidden.ends_with(row.as_str())), "{way:?} after {after} ms: {shown:?}");
                }
            }
        }
    }
}

/// One that was not made, or of which nobody hears any more, is asked for once more, and a request does not end without it.
#[tokio::test(start_paused = true)]
async fn a_picture_that_fails_ends_nothing() {
    for (way, answer) in WAYS.into_iter().zip(ANSWERS) {
        for (films, is_given) in [(&[Film::Broken][..], true), (&[Film::Broken, Film::Broken][..], false), (&[Film::Lost][..], true)] {
            let world = world(answer, 1, "text Son\n");
            world.spoils(films);
            let mut team = asks(PRESS_AND_PICTURE, 1);
            let went = tokio::time::timeout(Duration::from_secs(60), go(&world, way, &mut team)).await.expect("an end");
            assert_eq!(went.outcome, Outcome::Done("Baktım.".into()));
            assert_eq!((team.claude.pictures[1], team.claude.asked[1].contains("no picture can be taken now")), (is_given, !is_given), "{way:?} {films:?}");
            assert!(world.shots().len() <= 2 && went.took < Duration::from_secs(15), "{way:?} {films:?}: {:?}", went.took);
        }
    }
}

/// Whatever moment it is: he says stop, or the phone goes away.
#[tokio::test(start_paused = true)]
async fn a_stop_and_a_line_that_breaks_end_it_cleanly() {
    for answer in [12, 40, 120] {
        for after in (0..2400).step_by(20) {
            let world = world(answer, 3, "text Son\n");
            let (stop, stopped) = watch::channel(false);
            let mut team = asks(PRESS_AND_PICTURE, 3);
            team.claude.takes = ms(50);
            let (mut own, start) = (world.phone(&Fate::new(&[])), Instant::now());
            let (report, ()) = tokio::join!(request(&mut own, &mut team, stopped), async {
                tokio::time::sleep(ms(after)).await;
                stop.send_replace(true);
            });
            let outcome = report.expect("the phone is there").outcome;
            let presses = world.presses();
            assert!(outcome == Outcome::Stopped || presses == 3, "{after} ms: {outcome:?} after {presses} presses");
            assert!(start.elapsed() < ms(after + 2000), "{after} ms: {:?}", start.elapsed());

            let world = self::world(answer, 3, "text Son\n");
            let (_stop, stopped) = watch::channel(false);
            let mut team = asks(PRESS_AND_PICTURE, 3);
            team.claude.takes = ms(50);
            let fate = Fate::new(&[]);
            let (mut own, start) = (world.phone(&fate), Instant::now());
            let (report, ()) = tokio::join!(request(&mut own, &mut team, stopped), async {
                tokio::time::sleep(ms(after)).await;
                fate.cut();
            });
            assert!(start.elapsed() < Duration::from_secs(20) && world.presses() <= 3, "{after} ms: {:?}", start.elapsed());
            assert!(report.is_err() || team.claude.asked.len() == 4, "{after} ms: {report:?}");
        }
    }
}
