//! What the model writes behind a text is heard while the text is still being typed, and the second opinion about it is asked for at once. It
//! counts only for the very step it was asked about, and nothing is pressed before it is there. Return right behind a text goes by the page that was read when the text was there.

#[allow(dead_code, reason = "the jobs need more of it")]
mod phone;

use std::sync::Mutex;
use std::time::Duration;

use freefall::agent::{Agent, AgentError, Event, Outcome, Start, Task};
use freefall::brain::BrainError;
use freefall::bridge::{BridgeDevice, BridgeSender};
use freefall::consent::{Consent, Inquiry, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::core::numbers::Numbers;
use freefall::jobs::Book;
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Layouts, Passing, Plans};
use phone::scene::Scene;
use phone::{Fate, Fault, Moment, Pace, World, catalog, nowhere};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

/// To the first line, as measured on 2026-12-25, and from there to the one behind a text: the median of the log of the phone.
const THINKS: u64 = 880;
const NEXT: u64 = THINKS + 130;
const JUDGES: Duration = Duration::from_millis(800);
/// With this to type takes at most 1.1 s here, a little less than on the phone, where it is 1.35 s in the median (33 times in the log of 2026-12-31).
const LIKE_THE_PHONE: Pace = Pace { answer: Duration::from_millis(80), blank: Duration::ZERO };

const SAID: &str = "WhatsApp'tan Ali'ye geliyorum yaz";
const CHAT: &str = "title Ali\nfield Mesaj\nbutton Gönder -> !gitti: {Mesaj}; clear\n";
const GONE: &str = "gitti: Geliyorum";

/// A line, and so many milliseconds after the question it is written, whether anybody listens or not.
type Line = (u64, &'static str);
const BY_NAME: &[Line] = &[(THINKS, "type \"Mesaj\" \"Geliyorum\""), (NEXT, "tap \"Gönder\""), (NEXT + 100, "done \"Yazdım.\"")];
const BY_NUMBER: &[Line] = &[(THINKS, "type 2 \"Geliyorum\""), (NEXT, "tap 3"), (NEXT + 100, "done \"Yazdım.\"")];
const BY_VALUE: &[Line] = &[(THINKS, "set \"Mesaj\" \"Geliyorum\""), (NEXT, "Gönderiyorum.tap \"Gönder\""), (NEXT + 100, "done \"Yazdım.\"")];

struct Voice {
    /// One answer after another; the last one again and again.
    answers: Vec<Vec<Line>>,
    asked: Vec<(Instant, String)>,
    at: usize,
    /// Fails in place of this line of the first answer.
    breaks_at: Option<usize>,
    /// The phone, for whoever has to answer before anything is done on it, and how much had been done by then.
    world: Option<World>,
    done_before: Vec<usize>,
}

impl Voice {
    fn new(answers: &[&[Line]]) -> Self {
        Self { answers: answers.iter().map(|lines| lines.to_vec()).collect(), asked: Vec::new(), at: 0, breaks_at: None, world: None, done_before: Vec::new() }
    }
}

impl Mind for Voice {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.asked.push((Instant::now(), message.to_owned()));
        self.at = 0;
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        let turn = self.asked.len() - 1;
        let line = self.answers[turn.min(self.answers.len() - 1)].get(self.at).copied();
        if let Some((written, _)) = line {
            tokio::time::sleep_until(self.asked[turn].0 + Duration::from_millis(written)).await;
        }
        self.done_before.extend(self.world.as_ref().map(|world| world.facts().len()));
        if turn == 0 && self.breaks_at == Some(self.at) {
            return Err(BrainError::Costs("beyond the plan".into()));
        }
        self.at += 1;
        Ok(line.map(|(_, line)| line.to_owned()))
    }
}

struct Case {
    page: &'static str,
    lines: &'static [Line],
    /// What he says who judges, one question after another, and how long it takes him.
    opinions: &'static [&'static str],
    judges: Duration,
    /// So long after the beginning the owner says that it is to stop.
    stops: Option<Duration>,
    breaks_at: Option<usize>,
    faults: Vec<Fault>,
    pace: Pace,
    /// The agent is somewhere else, and so long is the way to the phone and back.
    far: Option<Duration>,
    /// What the owner says to every card.
    says_yes: bool,
}

const PLAIN: Case = Case { page: CHAT, lines: BY_NAME, opinions: &["asked"], judges: JUDGES, stops: None, breaks_at: None, faults: Vec::new(), pace: LIKE_THE_PHONE, far: None, says_yes: false };

struct Run {
    /// `None` if this Mac stopped in the middle of it.
    outcome: Option<Result<Outcome, AgentError>>,
    took: Duration,
    facts: Vec<String>,
    /// What he was asked who judges, and when.
    asked: Vec<(Duration, String)>,
    /// How much had been done whenever he said something.
    done_before: Vec<usize>,
    /// When something was pressed or written.
    moments: Vec<Moment>,
    cards: Vec<Inquiry>,
    /// How often the whole page was read, and how often the phone was asked anything: with a far one, how often something went there and back.
    looks: usize,
    questions: usize,
    /// From the end of the first step to the beginning of the next.
    between: Duration,
}

async fn carry_out(case: &Case) -> Run {
    let keys = if case.page.contains("key ") { " keys" } else { "" };
    let world = World::staged(Scene::read(&format!("== net.whatsapp.WhatsApp WhatsApp\n# sohbet{keys}\n{}", case.page)), &[], &[("net.whatsapp.WhatsApp", &["sohbet"])], case.pace);
    let answers: Vec<[Line; 1]> = case.opinions.iter().map(|opinion| [(u64::try_from(case.judges.as_millis()).expect("short"), *opinion)]).collect();
    let mut judge = Judge::new(Voice { world: Some(world.clone()), ..Voice::new(&answers.iter().map(<[Line; 1]>::as_slice).collect::<Vec<_>>()) });
    let mut claude = Voice { breaks_at: case.breaks_at, ..Voice::new(&[case.lines, &[(THINKS, "done \"Yazdım.\"")]]) };
    let (fate, catalog, seal, mut shelf) = (Fate::new(&case.faults), catalog(), Seal::new(&[7; 32]), Passing::default());
    let (mut plans, mut layouts) = (Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("nothing kept"));
    let ((stop, stopped), (ask, mut questions)) = (watch::channel(false), mpsc::unbounded_channel());
    let task = Task {
        numbers: &mut Numbers::default(),
        request: SAID, words: SAID, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: Some(ask) }, book: Book::new(&mut shelf, "a1", SAID, None), hands: None, web: None, vault: &[], stopped,
    };
    let (start, mut cards, mut phone) = (Instant::now(), Vec::new(), world.phone(&fate));
    let (ends, begins) = (Mutex::new(None), Mutex::new(None));
    let notify = |event: Event| match event {
        Event::Step { .. } => drop(ends.lock().expect("whole").get_or_insert_with(Instant::now)),
        Event::Starting { .. } if ends.lock().expect("whole").is_some() => drop(begins.lock().expect("whole").get_or_insert_with(Instant::now)),
        _ => {}
    };
    let (sender, mut pump) = BridgeSender::new();
    let (mut far, mut there, mut ways) = (BridgeDevice::new(sender), world.phone(&fate), 0);
    let outcome = {
        let work = async {
            let Some(way) = case.far else { return Agent::run(&mut phone, &mut claude, &catalog, task, Start::Blank, &notify).await };
            let hands = async {
                loop {
                    let (id, op) = pump.next().await;
                    ways += 1;
                    tokio::time::sleep(way / 2).await;
                    let reply = freefall::alone::perform(&mut there, op, phone::HOME).await;
                    tokio::time::sleep(way / 2).await;
                    pump.answer(id, reply);
                }
            };
            tokio::select! {
                report = Agent::run(&mut far, &mut claude, &catalog, task, Start::Blank, &notify) => report,
                () = hands => unreachable!("it goes on for ever"),
            }
        };
        tokio::pin!(work);
        let stops = async {
            match case.stops {
                Some(after) => tokio::time::sleep(after).await,
                None => std::future::pending().await,
            }
        };
        tokio::pin!(stops);
        let mut is_stopped = false;
        loop {
            tokio::select! {
                biased;
                () = fate.death() => break None,
                () = &mut stops, if !is_stopped => {
                    is_stopped = true;
                    stop.send_replace(true);
                }
                report = &mut work => break Some(report.map(|report| report.outcome)),
                Some((card, reply)) = questions.recv() => {
                    cards.push(card);
                    let _ = reply.send(case.says_yes);
                }
            }
        }
    };
    let at = |moment: &Mutex<Option<Instant>>| moment.lock().expect("whole").unwrap_or(start);
    let between = at(&begins).saturating_duration_since(at(&ends));
    let asked = judge.mind.asked.iter().map(|(at, question)| (*at - start, question.clone())).collect();
    Run { outcome, took: start.elapsed(), facts: world.facts(), asked, done_before: judge.mind.done_before, moments: fate.moments(), cards, looks: world.looks(), questions: if case.far.is_some() { ways } else { world.questions() }, between }
}

fn is_about_the_last(question: &str) -> bool {
    question.starts_with("The step you were asked about just before was not taken.")
}

/// The same request with a judge who needs no time shows what is waited for him: 0.8 s before, now nothing that is worth a name.
#[tokio::test(start_paused = true)]
async fn whoever_judges_thinks_while_the_text_is_typed() {
    let mut runs = Vec::new();
    for (what, lines) in [("by name", BY_NAME), ("by number", BY_NUMBER), ("set, and glued to a sentence", BY_VALUE)] {
        let (run, at_once) = (carry_out(&Case { lines, ..PLAIN }).await, carry_out(&Case { lines, judges: Duration::ZERO, ..PLAIN }).await);
        println!("{what}: {:?}, of which {:?} waited for whoever judges, asked after {:?}", run.took, run.took - at_once.took, run.asked[0].0);
        runs.push((what, run, at_once));
    }
    for (what, run, at_once) in runs {
        assert!(matches!(run.outcome, Some(Ok(Outcome::Done(_)))), "{:?}", run.outcome);
        assert_eq!((run.facts, run.asked.len(), run.done_before), (vec![GONE.to_owned()], 1, vec![0]), "{what}: {:?}", run.asked);
        assert!(run.asked[0].0 < Duration::from_millis(NEXT + 500), "{what}: {:?}", run.asked[0].0);
        assert!(run.took <= at_once.took + Duration::from_millis(100), "{what}: {:?} and {:?}", run.took, at_once.took);
    }
}

/// He writes slowly, and the text is there before the next line: then nobody is asked before it is known what is pressed, and nothing of it is lost.
#[tokio::test(start_paused = true)]
async fn a_line_that_comes_late_is_not_lost() {
    for late in (0..4000).step_by(50) {
        let lines: &'static [Line] = Box::leak(Box::new([(THINKS, "type \"Mesaj\" \"Geliyorum\""), (THINKS + late, "tap \"Gönder\""), (THINKS + late, "done \"Yazdım.\"")]));
        let run = carry_out(&Case { lines, ..PLAIN }).await;
        assert_eq!((run.facts, run.asked.len(), run.done_before), (vec![GONE.to_owned()], 1, vec![0]), "{late}: {:?}", run.outcome);
    }
}

/// The button stands there under the same name, but the text has changed the page: an opinion about the page from before is none about this one.
#[tokio::test(start_paused = true)]
async fn another_page_is_another_question() {
    const OTHER: &str = "[!Mesaj] title Ali\n[Mesaj] title Ayşe\nfield Mesaj\nbutton Gönder -> !gitti: {Mesaj}; clear\n";
    for (opinions, facts) in [(&["asked", "unasked"], vec![]), (&["asked", "asked"], vec![GONE.to_owned()])] {
        let run = carry_out(&Case { page: OTHER, opinions, ..PLAIN }).await;
        assert_eq!((run.facts, run.asked.len()), (facts, 2), "{:?}", run.asked);
        assert!(run.asked[0].1.contains("on the page \"Ali\"") && run.asked[1].1.contains("on the page \"Ayşe\"") && is_about_the_last(&run.asked[1].1), "{:?}", run.asked);
        // the second answer was waited for as well
        assert_eq!(run.done_before.last(), Some(&0));
        assert!(run.took >= run.asked[1].0 + JUDGES);
    }
}

/// A sum that comes with the text is the owner's to agree to, whatever was said of the page without it.
#[tokio::test(start_paused = true)]
async fn a_sum_that_comes_with_the_text_goes_to_the_owner() {
    const SUM: &str = "title Ali\nfield Mesaj\n[Mesaj] text Toplam: 340 TL\nbutton Öde -> !gitti: {Mesaj}; clear\n";
    const PAYS: &[Line] = &[(THINKS, "type \"Mesaj\" \"Geliyorum\""), (NEXT, "tap \"Öde\"")];
    let run = carry_out(&Case { page: SUM, lines: PAYS, ..PLAIN }).await;
    assert!(run.facts.is_empty() && run.cards.len() == 1 && run.cards[0].content.contains("340 TL"), "{:?}, {:?}, {:?}", run.facts, run.cards, run.asked);
}

/// iOS or the app puts a question over the page whose button is called the same.
#[tokio::test(start_paused = true)]
async fn a_question_that_comes_over_the_page_is_judged_as_what_it_is() {
    const ALERT: &str = "[!Mesaj] title Ali\n[Mesaj] title Tüm gruba gönderilsin mi?\nfield Mesaj\n[!Mesaj] button Gönder\n[Mesaj] button Vazgeç\n[Mesaj] button Gönder -> !gitti: herkese\n";
    let run = carry_out(&Case { page: ALERT, opinions: &["asked", "unasked"], ..PLAIN }).await;
    assert_eq!((run.facts.len(), run.asked.len()), (0, 2), "{:?}", run.asked);
    assert!(run.asked[1].1.contains("Tüm gruba"), "{:?}", run.asked);
}

#[tokio::test(start_paused = true)]
async fn without_a_yes_nothing_is_pressed() {
    let run = carry_out(&Case { opinions: &["unasked"], ..PLAIN }).await;
    assert_eq!((run.facts.len(), run.asked.len()), (0, 1), "{:?}", run.outcome);
    // whoever is not sure leaves it to the owner, and he says no
    let run = carry_out(&Case { opinions: &["unsure"], ..PLAIN }).await;
    assert_eq!((run.facts.len(), run.asked.len(), run.cards.len()), (0, 1, 1), "{:?}", run.outcome);
}

#[tokio::test(start_paused = true)]
async fn whoever_judges_slowly_is_waited_for() {
    for judges in [1500, 3000, 9000].map(Duration::from_millis) {
        let run = carry_out(&Case { judges, ..PLAIN }).await;
        assert_eq!((run.facts, run.asked.len(), run.done_before), (vec![GONE.to_owned()], 1, vec![0]));
        assert!(run.took >= run.asked[0].0 + judges, "{:?}", run.took);
    }
}

/// By its button and by the Return key. A step that has begun is finished, and Return is one that reads the page before anybody is asked about it: so long at most.
const BOTH_WAYS: [(fn() -> Case, Duration); 2] = [(|| PLAIN, Duration::ZERO), (returns, Duration::from_millis(600))];

/// At every moment from the first word to the end.
#[tokio::test(start_paused = true)]
async fn once_he_has_stopped_it_nobody_is_asked_and_nothing_is_pressed() {
    for (case, reads) in BOTH_WAYS {
        let calm = carry_out(&case()).await;
        let answered = calm.asked[0].0 + JUDGES;
        let mut stopped_while_judging = 0;
        for after in (0..calm.took.as_millis()).step_by(20).map(|after| Duration::from_millis(after as u64)) {
            let run = carry_out(&Case { stops: Some(after), ..case() }).await;
            assert!(run.facts.is_empty() || after >= answered, "stopped after {after:?}: {:?}", run.facts);
            assert!(run.asked.iter().all(|(at, _)| *at <= after + reads), "asked although it was stopped after {after:?}: {:?}", run.asked);
            if run.facts.is_empty() {
                assert!(matches!(run.outcome, Some(Ok(Outcome::Stopped))), "{after:?}: {:?}", run.outcome);
            }
            stopped_while_judging += usize::from(!run.asked.is_empty() && after < answered);
        }
        assert!(stopped_while_judging > 10, "{stopped_while_judging}");
    }
}

/// Everything that can go wrong at every moment: it goes at most once, and never before the answer.
#[tokio::test(start_paused = true)]
async fn whatever_goes_wrong_nothing_is_pressed_twice_or_unasked() {
    for (case, _) in BOTH_WAYS {
        let calm = carry_out(&case()).await;
        let faults: Vec<Fault> = calm.moments.iter().enumerate().flat_map(|(at, moment)| moment.faults(at)).collect();
        assert!(faults.len() >= 16, "{faults:?}");
        for fault in faults {
            let run = carry_out(&Case { faults: vec![fault], ..case() }).await;
            assert!(run.facts.len() <= 1 && run.done_before.iter().all(|done| *done == 0) && (run.facts.is_empty() || !run.asked.is_empty()), "{fault:?}: {:?}, {:?}", run.facts, run.asked);
            assert!(!matches!((fault, &run.outcome), (Fault::Cut(_), Some(Ok(_)))), "{fault:?}: {:?}", run.outcome);
            let refused = carry_out(&Case { faults: vec![fault], opinions: &["unasked"], ..case() }).await;
            assert!(refused.facts.is_empty(), "{fault:?}: {:?}", refused.facts);
        }
    }
}

/// What went wrong with whoever thinks while a text was typed is not forgotten, also if the text did not arrive: it may be that he would have to be paid for.
#[tokio::test(start_paused = true)]
async fn what_breaks_off_meanwhile_is_told() {
    // neither the first try to write it nor the second one comes to anything
    let in_vain = (0..8).step_by(2).map(Fault::Ignore).collect();
    for faults in [Vec::new(), in_vain] {
        let run = carry_out(&Case { breaks_at: Some(1), faults, ..PLAIN }).await;
        assert!(matches!(run.outcome, Some(Err(AgentError::Brain(BrainError::Costs(_))))) && run.facts.is_empty() && run.asked.is_empty(), "{:?}", run.outcome);
    }
}

// Return right behind a text

const WITH_KEYS: &str = "title Ali\nfield Mesaj\nkey Gönder -> !gitti: {Mesaj}; clear\n";
const RETURNS: &[Line] = &[(THINKS, "type \"Mesaj\" \"Geliyorum\""), (NEXT, "enter"), (NEXT + 100, "done \"Yazdım.\"")];
/// The same with a line between them that leaves the page as it is, so that Return stands behind no text any more.
const NOT_RIGHT_BEHIND: &[Line] = &[(THINKS, "type \"Mesaj\" \"Geliyorum\""), (NEXT, "expect \"Geliyorum\""), (NEXT, "enter"), (NEXT + 100, "done \"Yazdım.\"")];

fn returns() -> Case {
    Case { page: WITH_KEYS, lines: RETURNS, ..PLAIN }
}

/// The page was read twice in a row, once when the text was there and once more for the key. All of these phones are asked the same but for that.
#[tokio::test(start_paused = true)]
async fn return_right_behind_a_text_reads_the_page_once() {
    let mut runs = Vec::new();
    for answer in [40, 120].map(Duration::from_millis) {
        for far in [None, Some(answer)] {
            let pace = Pace { answer: if far.is_some() { Duration::from_millis(12) } else { answer }, blank: Duration::ZERO };
            let run = carry_out(&Case { pace, far, ..returns() }).await;
            let twice = carry_out(&Case { pace, far, lines: NOT_RIGHT_BEHIND, ..returns() }).await;
            println!("{answer:?} each, {}: {:?}, {} looks, {} questions; read twice {:?}, {} looks, {} questions", if far.is_some() { "far" } else { "here" }, run.took, run.looks, run.questions, twice.took, twice.looks, twice.questions);
            runs.push((answer, run, twice));
        }
    }
    for (answer, run, twice) in runs {
        for run in [&run, &twice] {
            assert!(matches!(run.outcome, Some(Ok(Outcome::Done(_)))), "{:?}", run.outcome);
            assert_eq!((&run.facts, run.asked.len(), &run.done_before), (&vec![GONE.to_owned()], 1, &vec![0]), "{:?}", run.asked);
        }
        assert_eq!(run.looks + 1, twice.looks, "one look less");
        assert!(run.questions < twice.questions && run.took + answer <= twice.took, "{:?} and {:?}", run.took, twice.took);
    }
}

/// A page that was read a tenth of a second ago may be another one by now: his Return waits for whoever writes slowly, and then it is read again.
#[tokio::test(start_paused = true)]
async fn return_that_comes_later_reads_the_page_again() {
    let mut read_once = 0;
    for late in (0..2000).step_by(20) {
        let line = THINKS + late;
        let behind: &'static [Line] = Box::leak(Box::new([(THINKS, "type \"Mesaj\" \"Geliyorum\""), (line, "enter"), (line, "done \"Yazdım.\"")]));
        let twice: &'static [Line] = Box::leak(Box::new([(THINKS, "type \"Mesaj\" \"Geliyorum\""), (line, "expect \"Geliyorum\""), (line, "enter"), (line, "done \"Yazdım.\"")]));
        let (run, twice) = (carry_out(&Case { lines: behind, ..returns() }).await, carry_out(&Case { lines: twice, ..returns() }).await);
        assert_eq!((&run.facts, run.asked.len()), (&vec![GONE.to_owned()], 1), "{late}");
        assert_eq!(twice.looks - run.looks, usize::from(run.between < Duration::from_millis(100)), "{late}: {:?} between", run.between);
        read_once += twice.looks - run.looks;
    }
    assert!((10..90).contains(&read_once), "{read_once}");
}

/// The keyboard of iOS comes back only when ours is gone. As long as its Return key was not there to be read, the page is read again, whenever it comes.
#[tokio::test(start_paused = true)]
async fn return_whose_key_was_not_there_yet_reads_the_page_again() {
    let mut seen = Vec::new();
    for tenths in 0..40 {
        let page: &'static str = Box::leak(format!("title Ali\nfield Mesaj\n[>{}.{}] key Gönder -> !gitti: {{Mesaj}}; clear\n", tenths / 10, tenths % 10).into_boxed_str());
        let (run, twice) = (carry_out(&Case { page, ..returns() }).await, carry_out(&Case { page, lines: NOT_RIGHT_BEHIND, ..returns() }).await);
        assert_eq!((&run.facts, &run.asked.len(), &run.cards.len()), (&twice.facts, &twice.asked.len(), &twice.cards.len()), "{tenths}");
        assert!(run.done_before.iter().all(|done| *done == 0), "{tenths}");
        // without a key nothing comes of it, and the end is another one
        seen.push((if run.facts.is_empty() { 0 } else { twice.looks - run.looks }, run.facts.len()));
    }
    // read once, then read again and pressed all the same, and at last there is no key that could be pressed
    seen.dedup();
    assert_eq!(seen, [(1, 1), (0, 1), (0, 0)]);
}

/// Return that stands behind no text reads the page, as it always did.
#[tokio::test(start_paused = true)]
async fn return_alone_reads_the_page() {
    const ALONE: &[Line] = &[(THINKS, "tap \"Mesaj\""), (THINKS, "enter"), (THINKS, "done \"Yazdım.\"")];
    let run = carry_out(&Case { lines: ALONE, ..returns() }).await;
    assert!(run.between < Duration::from_millis(100), "{:?}", run.between);
    // as many as before a page that was just read could count, and one whether the key still stands there before it sends
    assert_eq!((run.looks, run.questions), (7, 50));
}

/// Whoever judges and the owner are asked the very same about a page that was read once, and without their yes nothing is pressed.
#[tokio::test(start_paused = true)]
async fn return_right_behind_a_text_asks_what_it_always_asked() {
    const PAYS: &str = "title Ali\nfield Mesaj\n[Mesaj] text Toplam: 340 TL\nkey Öde -> !gitti: {Mesaj}; clear\n";
    for (page, opinions, says_yes, is_done) in [
        (WITH_KEYS, &["asked"], false, true), (WITH_KEYS, &["unasked"], false, false), (WITH_KEYS, &["unsure"], false, false), (WITH_KEYS, &["unsure"], true, true),
        (PAYS, &["asked"], false, false), (PAYS, &["asked"], true, true),
    ] {
        let case = |lines| Case { page, opinions, says_yes, lines, ..returns() };
        let (run, twice) = (carry_out(&case(RETURNS)).await, carry_out(&case(NOT_RIGHT_BEHIND)).await);
        let heard = |run: &Run| (run.facts.clone(), run.asked.iter().map(|(_, question)| question.clone()).collect::<Vec<_>>(), format!("{:?}", run.cards), run.done_before.clone());
        assert_eq!(heard(&run), heard(&twice));
        assert_eq!((run.facts.len(), run.looks + 1), (usize::from(is_done), twice.looks), "{page}, {opinions:?}, {says_yes}");
        assert!(run.asked.len() + run.cards.len() > 0);
        if page == PAYS {
            assert!(run.cards.len() == 1 && run.cards[0].content.contains("340 TL"), "{:?}", run.cards);
        }
    }
}
