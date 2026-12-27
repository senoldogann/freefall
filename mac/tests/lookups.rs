//! Questions for the internet that follow each other: they are asked at the same time, and only those that may leave the Mac.

#[allow(dead_code, reason = "the jobs need more of it")]
mod phone;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::time::Duration;

use freefall::agent::{Agent, AgentError, Outcome, Start, Task};
use freefall::brain::BrainError;
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::jobs::Book;
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Layouts, Passing, Plans};
use freefall::web::Question;
use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use phone::{Fate, World, catalog};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

/// What whoever thinks does next.
#[derive(Clone, Copy)]
enum Turn {
    Says(&'static str),
    /// Says nothing for this many seconds.
    Rests(u64),
    /// The connection is gone, which is told once.
    Breaks,
    /// Going on would cost the owner money, which is told once.
    Costs,
}
use Turn::{Breaks, Costs, Rests, Says};

struct Voice {
    answers: std::vec::IntoIter<Vec<Turn>>,
    now: VecDeque<Turn>,
    /// When what he says next is there. Whoever stops listening misses nothing.
    ready: Option<Instant>,
    asked: Vec<String>,
}

impl Voice {
    fn new(answers: Vec<Vec<Turn>>) -> Self {
        Self { answers: answers.into_iter(), now: VecDeque::new(), ready: None, asked: Vec::new() }
    }
}

impl Mind for Voice {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.asked.push(message.to_owned());
        (self.now, self.ready) = (self.answers.next().unwrap_or_default().into(), None);
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        while let Some(Rests(seconds)) = self.now.front() {
            tokio::time::sleep_until(*self.ready.get_or_insert(Instant::now() + Duration::from_secs(*seconds))).await;
            self.now.pop_front();
            self.ready = None;
        }
        match self.now.pop_front() {
            Some(Says(line)) => Ok(Some(line.to_owned())),
            Some(Breaks) => Err(BrainError::Stopped("the line broke".into())),
            Some(Costs) => Err(BrainError::Costs("beyond the plan".into())),
            Some(Rests(_)) | None => Ok(None),
        }
    }
}

struct Run {
    outcome: Result<Outcome, AgentError>,
    took: Duration,
    /// Which questions left the Mac, in this order.
    left: Vec<String>,
    /// How many were looked up at once, at most.
    most: usize,
    /// What whoever thinks was told.
    asked: Vec<String>,
}

const SAID: &str = "WhatsApp'tan Ali'ye geliyorum yaz";

/// Each question says after how many seconds it is answered, and whether with nothing: "sterlin 5", "sterlin 5 yok".
async fn run(answers: Vec<Vec<Turn>>, apps: Option<Vec<String>>, stop_after: Option<Duration>) -> Run {
    let (world, fate, catalog) = (World::new(), Fate::new(&[]), catalog());
    let (mut phone, mut brain, mut jobs) = (world.phone(&fate), Voice::new(answers), Passing::default());
    // nothing that would have to be asked about is wanted
    let mut judge = Judge::new(Voice::new(vec![vec![Says("refused")]; 9]));
    let seal = Seal::new(&[7; 32]);
    let (mut plans, mut layouts) = (Plans::load_from(&phone::nowhere(), &seal).expect("no plans"), Layouts::load_from(&phone::nowhere(), &seal).expect("nothing kept"));
    let (stop, stopped) = watch::channel(false);
    let (web, mut questions) = mpsc::unbounded_channel::<Question>();
    let task = Task {
        request: SAID, words: SAID, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, known: Vec::new(), limits: Limits { may_change: true, apps },
        consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: None }, book: Book::new(&mut jobs, "a1", SAID, None), hands: None, web: Some(web), stopped,
    };
    let (left, most) = (RefCell::new(Vec::new()), Cell::new(0));
    let search = async {
        let mut searches = FuturesUnordered::new();
        loop {
            tokio::select! {
                Some(Question { text, reply }) = questions.recv() => {
                    let takes = text.split(' ').nth(1).and_then(|seconds| seconds.parse().ok()).expect("how long it takes");
                    left.borrow_mut().push(text.clone());
                    searches.push(async move {
                        tokio::time::sleep(Duration::from_secs(takes)).await;
                        // he may have gone
                        let _ = reply.send(if text.ends_with("yok") { Err("nothing found".into()) } else { Ok(format!("{text}: bulundu")) });
                    });
                    most.set(most.get().max(searches.len()));
                }
                Some(()) = searches.next() => {}
                else => std::future::pending().await,
            }
        }
    };
    let halt = async {
        if let Some(after) = stop_after {
            tokio::time::sleep(after).await;
            stop.send_replace(true);
        }
        std::future::pending().await
    };
    let start = Instant::now();
    let report = tokio::select! {
        report = Agent::run(&mut phone, &mut brain, &catalog, task, Start::Blank, &|_| ()) => report,
        () = search => unreachable!("it searches for ever"),
        () = halt => unreachable!("it only stops the other"),
    };
    Run { outcome: report.map(|report| report.outcome), took: start.elapsed(), left: left.take(), most: most.get(), asked: brain.asked }
}

/// Reading the first page takes a moment, too.
fn is_after(run: &Run, seconds: u64) -> bool {
    (Duration::from_secs(seconds)..Duration::from_millis(seconds * 1000 + 500)).contains(&run.took)
}

#[tokio::test(start_paused = true)]
async fn questions_in_a_row_are_answered_in_the_time_of_the_slowest() {
    let ends = vec![Says("answer \"Tamam.\"")];
    // the first one is the slowest; what comes after a step waits for that step
    let run = run(vec![vec![Says("web \"sterlin 9\""), Says("web \"bitcoin 5\""), Says("home"), Says("web \"altın 2\""), Says("look")], ends], None, None).await;
    assert_eq!(run.left, ["sterlin 9", "bitcoin 5", "altın 2"]);
    assert!((Duration::from_secs(11)..Duration::from_secs(13)).contains(&run.took), "{:?}", run.took);
    let results = "web \"sterlin 9\": <web>sterlin 9: bulundu</web>\nweb \"bitcoin 5\": <web>bitcoin 5: bulundu</web>\nhome: ok\nweb \"altın 2\": <web>altın 2: bulundu</web>\n";
    assert!(run.asked[1].starts_with(results), "{}", run.asked[1]);
}

#[tokio::test(start_paused = true)]
async fn the_owner_hears_all_answers_in_the_order_of_the_questions() {
    let run = run(vec![vec![Says("web \"sterlin 6\""), Says("web \"bitcoin 5\"")]], None, None).await;
    assert!(matches!(&run.outcome, Ok(Outcome::Answer(text)) if text == "sterlin 6: bulundu bitcoin 5: bulundu"), "{:?}", run.outcome);
    assert!(is_after(&run, 6), "{:?}", run.took);
}

#[tokio::test(start_paused = true)]
async fn at_most_three_are_looked_up_at_once() {
    let questions = ["web \"a 9\"", "web \"b 2\"", "web \"c 2\"", "web \"d 4\"", "web \"e 4\"", "web \"f 4\""];
    let run = run(vec![questions.map(Says).to_vec()], None, None).await;
    assert_eq!((run.most, run.left.as_slice()), (3, ["a 9", "b 2", "c 2", "d 4", "e 4", "f 4"].map(str::to_owned).as_slice()));
    assert!(matches!(&run.outcome, Ok(Outcome::Answer(text)) if text.matches("bulundu").count() == 6), "{:?}", run.outcome);
    assert!(is_after(&run, 13), "{:?}", run.took);
}

#[tokio::test(start_paused = true)]
async fn a_question_whose_line_is_refused_never_leaves_the_mac() {
    let (two, ends) = (vec![Says("web \"sterlin 5\""), Says("web \"bitcoin 5\"")], vec![Says("fail \"Olmadı.\"")]);
    let in_a_closed_app = run(vec![two.clone(), ends.clone()], Some(vec!["net.whatsapp.WhatsApp".into()]), None).await;
    assert!(in_a_closed_app.left.is_empty() && in_a_closed_app.asked[1].contains("closed"), "{:?} {}", in_a_closed_app.left, in_a_closed_app.asked[1]);
    let while_parts_are_written = run(vec![[vec![Says("part 1 \"x\"")], two.clone()].concat(), ends.clone()], None, None).await;
    assert!(while_parts_are_written.left.is_empty(), "{:?}", while_parts_are_written.left);
    let sends = vec![Says("open \"WhatsApp\""), Says("tap \"Ali\""), Says("type \"Mesaj\" \"Geliyorum\""), Says("tap \"Gönder\"")];
    let after_two_refusals = run(vec![sends, vec![Says("tap \"Gönder\"")], two, ends], None, None).await;
    assert!(after_two_refusals.asked[1].contains("does not want") && after_two_refusals.asked[2].contains("does not want"), "{:?}", after_two_refusals.asked);
    assert!(after_two_refusals.left.is_empty() && matches!(after_two_refusals.outcome, Ok(Outcome::Failed(_))), "{:?}", after_two_refusals.left);
}

#[tokio::test(start_paused = true)]
async fn dur_counts_at_once_whatever_is_waited_for() {
    let at = |ms| Some(Duration::from_millis(ms));
    // while the next line is awaited, while two are looked up, and while only the second is
    let silent = run(vec![vec![Says("web \"sterlin 9\""), Rests(20), Says("look")]], None, at(1000)).await;
    let both = run(vec![vec![Says("web \"sterlin 5\""), Says("web \"bitcoin 9\""), Rests(20)]], None, at(1000)).await;
    let second = run(vec![vec![Says("web \"sterlin 5\""), Says("web \"bitcoin 9\""), Rests(20)]], None, at(6000)).await;
    for (run, ms) in [(silent, 1000), (both, 1000), (second, 6000)] {
        assert!(matches!(run.outcome, Ok(Outcome::Stopped)) && run.took == Duration::from_millis(ms), "{:?} after {:?}", run.outcome, run.took);
    }
}

#[tokio::test(start_paused = true)]
async fn what_was_found_is_kept_when_an_earlier_search_failed() {
    let run = run(vec![vec![Says("web \"sterlin 5 yok\""), Says("web \"bitcoin 2\""), Says("web \"altın 40\""), Says("look")], vec![Says("answer \"Tamam.\"")]], None, None).await;
    let results = "web \"sterlin 5 yok\": nobody could look that up (nothing found)\nweb \"bitcoin 2\": <web>bitcoin 2: bulundu</web>\n";
    assert!(run.asked[1].starts_with(results) && !run.asked[1].contains("altın"), "{}", run.asked[1]);
    // and nobody waits for one that is not there yet
    assert!(is_after(&run, 5), "{:?}", run.took);
}

#[tokio::test(start_paused = true)]
async fn the_owner_hears_what_was_found_beside_a_search_that_failed() {
    let second_found = vec![Says("web \"sterlin 5 yok\""), Says("web \"bitcoin 2\"")];
    let first_found = vec![Says("web \"bitcoin 2\""), Says("web \"sterlin 5 yok\"")];
    let (again, nothing, ends) = (vec![Says("web \"sterlin 4\"")], vec![], vec![Says("answer \"Tamam.\"")]);
    let both = "bitcoin 2: bulundu sterlin 4: bulundu";
    for (answers, heard) in [
        (vec![second_found.clone(), again.clone()], both),
        (vec![first_found, again.clone()], both),
        // whatever is asked once more is heard once, and what fails twice loses nothing
        (vec![second_found.clone(), vec![Says("web \"sterlin 4\""), Says("web \"bitcoin 2\"")]], "sterlin 4: bulundu bitcoin 2: bulundu"),
        (vec![second_found.clone(), vec![Says("web \"sterlin 3 yok\"")], again.clone()], both),
        // half of it is not taken for all of it, and what he writes himself is all there is to hear
        (vec![second_found.clone(), nothing.clone(), again.clone()], both),
        (vec![second_found.clone(), nothing, ends.clone()], "Tamam."),
        // after a step it was looked up for that step
        (vec![second_found, vec![Says("home"), Says("web \"sterlin 4\"")]], "sterlin 4: bulundu"),
    ] {
        let run = run(answers, None, None).await;
        assert!(matches!(&run.outcome, Ok(Outcome::Answer(text)) if text == heard), "{:?} instead of {heard}", run.outcome);
        assert!(run.asked[1].contains("has not heard"), "{}", run.asked[1]);
    }
    let nothing_found = run(vec![vec![Says("web \"sterlin 5 yok\"")], ends], None, None).await;
    assert!(!nothing_found.asked[1].contains("has not heard"), "{}", nothing_found.asked[1]);
}

#[tokio::test(start_paused = true)]
async fn what_ended_an_answer_meanwhile_counts_after_a_failed_search_only_if_it_costs() {
    let (first, again) = (Says("web \"sterlin 5 yok\""), vec![Says("web \"sterlin 4\"")]);
    let costs = run(vec![vec![first, Rests(1), Costs], again.clone()], None, None).await;
    assert!(matches!(costs.outcome, Err(AgentError::Brain(BrainError::Costs(_)))), "{:?}", costs.outcome);
    assert_eq!((costs.left.len(), costs.asked.len()), (1, 1), "nothing more is asked");
    let broke = run(vec![vec![first, Rests(1), Breaks], again], None, None).await;
    assert!(matches!(&broke.outcome, Ok(Outcome::Answer(text)) if text == "sterlin 4: bulundu") && is_after(&broke, 9), "{:?} after {:?}", broke.outcome, broke.took);
}

#[tokio::test(start_paused = true)]
async fn whoever_thinks_may_be_silent_or_gone_after_his_first_line() {
    let ends = vec![Says("answer \"Tamam.\"")];
    // his next line is as good as ever, and is not heard twice
    let silent = run(vec![vec![Says("web \"sterlin 5\""), Rests(7), Says("web \"bitcoin 5\""), Says("look")], ends], None, None).await;
    assert_eq!(silent.left, ["sterlin 5", "bitcoin 5"]);
    assert!(is_after(&silent, 12) && silent.asked[1].contains("bitcoin 5: bulundu"), "{:?}", silent.took);
    // that he has gone is told when his line is needed, and not taken for the end of his answer
    let gone = run(vec![vec![Says("web \"sterlin 5\""), Breaks]], None, None).await;
    assert!(matches!(gone.outcome, Err(AgentError::Brain(BrainError::Stopped(_)))) && is_after(&gone, 5), "{:?} after {:?}", gone.outcome, gone.took);
}
