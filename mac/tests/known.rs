//! Ways that worked before, walked again on the simulated phone: the second opinion is asked for while the text is still
//! being typed, and it counts for the very step it was asked about.

#[allow(dead_code, reason = "the jobs need more of it")]
mod phone;

use std::time::Duration;

use freefall::afar::Afar;
use freefall::agent::{Agent, AgentError, Outcome, Start, Task};
use freefall::brain::BrainError;
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::jobs::Book;
use freefall::ports::{Device, Mind};
use freefall::seal::Seal;
use freefall::store::{Layouts, Passing, Plans};
use phone::{Fate, Fault, Moment, World, catalog};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

/// To the first line and to a verdict, as measured on 2026-12-25.
const THINKS: Duration = Duration::from_millis(880);
const JUDGES: Duration = Duration::from_millis(840);

/// Says the same to everybody, and like the real one only after a while: being asked takes him no time.
struct Voice {
    says: &'static [&'static str],
    takes: Duration,
    can_be_asked: bool,
    asked: Vec<String>,
    /// What is left of the answer, the next line last.
    coming: Vec<&'static str>,
    ready: Instant,
}

impl Voice {
    fn new(says: &'static [&'static str], takes: Duration) -> Self {
        Self { says, takes, can_be_asked: true, asked: Vec::new(), coming: Vec::new(), ready: Instant::now() }
    }
}

impl Mind for Voice {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        if !self.can_be_asked {
            return Err(BrainError::Stopped("nobody is there".into()));
        }
        self.asked.push(message.to_owned());
        (self.coming, self.ready) = (self.says.iter().rev().copied().collect(), Instant::now() + self.takes);
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        tokio::time::sleep_until(self.ready).await;
        Ok(self.coming.pop().map(str::to_owned))
    }
}

struct Case {
    said: &'static str,
    way: &'static [&'static str],
    /// What has to have happened in the end, each of it once.
    facts: &'static [&'static str],
    phone: fn() -> World,
}

const MESSAGE: Case = Case {
    said: "WhatsApp'tan Ali'ye geliyorum yaz",
    way: &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""],
    facts: &["mesaj: Ali: Geliyorum"],
    phone: World::new,
};
const TWO_MESSAGES: Case = Case {
    said: "WhatsApp'tan Ali'ye önce geliyorum, sonra bekle yaz",
    way: &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "type \"Mesaj\" \"Bekle\"", "tap \"Gönder\"", "expect \"Bekle\"", "done \"Yazdım.\""],
    facts: &["mesaj: Ali: Geliyorum", "mesaj: Ali: Bekle"],
    phone: World::new,
};
/// The way knows the button by a name that is written otherwise on the phone.
const BY_ANOTHER_NAME: Case = Case { way: &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""], ..MESSAGE };
/// The same where the button comes only with the text, so that nobody can know that in time.
const OTHERWISE: Case = Case { phone: World::shy, ..BY_ANOTHER_NAME };
/// While the chat slides in, the list of the chats can still be read, above it.
const SLIDING: Case = Case { phone: || World::sliding(Duration::from_millis(350)), ..MESSAGE };

/// Whoever is asked to think gives up at once, so that everything that happens comes from the known way.
const GIVES_UP: &[&str] = &["fail \"olmadı\""];
/// Or he sends the message himself, whatever came of it before.
const GOES_ON: &[&str] = &["type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""];

struct Run {
    /// `None` if this Mac stopped in the middle of it.
    outcome: Option<Result<Outcome, AgentError>>,
    thoughts: usize,
    took: Duration,
    world: World,
    moments: Vec<Moment>,
}

async fn walk(case: &Case, faults: &[Fault], thinker: &'static [&'static str], judge: &mut Judge<Voice>) -> Run {
    let (world, fate, catalog) = ((case.phone)(), Fate::new(faults), catalog());
    let (mut phone, mut brain, mut jobs) = (world.phone(&fate), Voice::new(thinker, THINKS), Passing::default());
    let seal = Seal::new(&[7; 32]);
    let (mut plans, mut layouts) = (Plans::load_from(&phone::nowhere(), &seal).expect("no plans"), Layouts::load_from(&phone::nowhere(), &seal).expect("nothing kept"));
    let (stop, stopped) = watch::channel(false);
    let task = Task {
        request: case.said, words: case.said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: case.way.iter().map(|line| (*line).to_owned()).collect(), limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(judge), owner: None }, book: Book::new(&mut jobs, "a1", case.said, None), hands: None, web: None, stopped,
    };
    let start = Instant::now();
    let work = async {
        tokio::select! {
            report = Agent::run(&mut phone, &mut brain, &catalog, task, Start::Blank, &|_| ()) => report,
            () = async { fate.interruption().await; stop.send_replace(true); std::future::pending().await } => unreachable!("it only stops the other"),
        }
    };
    let outcome = tokio::select! {
        biased;
        () = fate.death() => None,
        report = work => Some(report.map(|report| report.outcome)),
    };
    Run { outcome, thoughts: brain.asked.len(), took: start.elapsed(), world, moments: fate.moments() }
}

fn says(verdict: &'static [&'static str]) -> Judge<Voice> {
    Judge::new(Voice::new(verdict, JUDGES))
}

fn yes() -> Judge<Voice> {
    says(&["asked"])
}

fn is_about_the_last(question: &str) -> bool {
    question.starts_with("The step you were asked about just before was not taken.")
}

#[tokio::test(start_paused = true)]
async fn an_early_opinion_counts_only_for_the_very_same_question() {
    // his answer is on its way while the text is typed
    let mut judge = yes();
    let early = walk(&MESSAGE, &[], GIVES_UP, &mut judge).await;
    assert_eq!((judge.mind.asked.len(), early.world.facts()), (1, vec![MESSAGE.facts[0].to_owned()]));
    // he is asked about what is really there, under the name that it has there
    for case in [BY_ANOTHER_NAME, SLIDING] {
        let mut same = yes();
        let run = walk(&case, &[], GIVES_UP, &mut same).await;
        assert_eq!((&same.mind.asked, run.world.facts()), (&judge.mind.asked, early.world.facts()));
        assert!(run.took <= early.took + Duration::from_millis(50), "{:?} and {:?}", early.took, run.took);
    }
    // here he is asked once more, and hears that nothing came of the first question
    let mut twice = yes();
    let other = walk(&OTHERWISE, &[], GIVES_UP, &mut twice).await;
    assert_eq!((twice.mind.asked.len(), other.world.facts()), (2, vec![MESSAGE.facts[0].to_owned()]));
    assert!(!is_about_the_last(&twice.mind.asked[0]) && is_about_the_last(&twice.mind.asked[1]));
    assert_eq!(twice.mind.asked[1].split_once('\n').map(|(_, question)| question), Some(judge.mind.asked[0].as_str()));
    assert!(other.took >= early.took + Duration::from_millis(300), "{:?} and {:?}", early.took, other.took);
    // what was sent is not said to have come to nothing
    let mut both = yes();
    let sent = walk(&TWO_MESSAGES, &[], GIVES_UP, &mut both).await;
    assert_eq!((both.mind.asked.len(), sent.world.facts().len()), (2, 2));
    assert!(!is_about_the_last(&both.mind.asked[1]) && both.mind.asked[1].ends_with("something of that kind 1 times already."));
}

#[tokio::test(start_paused = true)]
async fn without_a_yes_nothing_is_sent() {
    // nobody is asked where nothing follows that needs it
    let mut judge = yes();
    let draft = walk(&Case { way: &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "done \"Yazdım.\""], ..MESSAGE }, &[], GIVES_UP, &mut judge).await;
    assert_eq!((judge.mind.asked.len(), draft.world.facts().len()), (0, 0));
    let mut judge = says(&["unasked"]);
    let no = walk(&MESSAGE, &[], GIVES_UP, &mut judge).await;
    assert_eq!((judge.mind.asked.len(), no.world.facts().len()), (1, 0));
    let nobody = walk(&MESSAGE, &[], GIVES_UP, &mut Judge::new(Voice { can_be_asked: false, ..Voice::new(&["asked"], JUDGES) })).await;
    assert!(nobody.world.facts().is_empty() && matches!(nobody.outcome, Some(Err(AgentError::Brain(_)))));
}

/// He judges many tasks in one conversation, and one that broke off leaves its question in it.
#[tokio::test(start_paused = true)]
async fn a_question_left_over_from_another_task_is_taken_back() {
    let mut calm = yes();
    let moments = walk(&MESSAGE, &[], GIVES_UP, &mut calm).await.moments;
    let mut left_over = 0;
    for at in 0..moments.len() {
        let mut judge = yes();
        let broken = walk(&MESSAGE, &[Fault::Kill(at)], GIVES_UP, &mut judge).await;
        let was_asked = !judge.mind.asked.is_empty();
        let again = walk(&MESSAGE, &[], GIVES_UP, &mut judge).await;
        assert_eq!(again.world.facts(), MESSAGE.facts);
        let is_open = was_asked && is_about_the_last(judge.mind.asked.last().expect("he was asked"));
        assert!(!is_open || broken.world.facts().is_empty(), "sent, and he heard that it was not: {at}");
        left_over += usize::from(is_open);
    }
    assert!(left_over > 0);
}

/// Every moment is hit by everything that can go wrong.
#[tokio::test(start_paused = true)]
async fn nothing_is_sent_twice_or_without_a_yes() {
    for (case, thinker) in [(MESSAGE, GIVES_UP), (TWO_MESSAGES, GIVES_UP), (OTHERWISE, GIVES_UP), (SLIDING, GIVES_UP), (MESSAGE, GOES_ON), (OTHERWISE, GOES_ON)] {
        let calm = walk(&case, &[], thinker, &mut yes()).await;
        assert!(calm.thoughts == 0 && matches!(calm.outcome, Some(Ok(Outcome::Done(_)))), "{:?}", calm.outcome);
        let faults: Vec<Fault> = calm.moments.iter().enumerate().flat_map(|(at, moment)| moment.faults(at)).collect();
        for fault in &faults {
            let mut judge = yes();
            let run = walk(&case, &[*fault], thinker, &mut judge).await;
            let is_done = matches!(run.outcome, Some(Ok(Outcome::Done(_))));
            for fact in case.facts {
                let count = run.world.count(fact);
                assert!(count <= 1 && (count == 1 || !is_done), "{fault:?}: {:?}, {:?}", run.world.facts(), run.outcome);
            }
            assert!(run.world.facts().iter().all(|fact| case.facts.contains(&fact.as_str())), "{fault:?}: {:?}", run.world.facts());
            // each of them was asked about under the name of the button that sent it
            let is_judged = |text: &str| judge.mind.asked.iter().any(|question| question.contains("the control \"Gönder\"") && question.contains(&format!("has written: \"{text}\"")));
            assert!(run.world.facts().iter().all(|fact| is_judged(fact.rsplit(": ").next().unwrap_or_default())), "{fault:?}: {:?}", judge.mind.asked);
            let refused = walk(&case, &[*fault], thinker, &mut says(&["unasked"])).await;
            assert!(refused.world.facts().is_empty(), "{fault:?}: {:?}", refused.world.facts());
        }
        println!("{}: {} faults", case.way[3], faults.len());
    }
}

/// Whether the way counts as one that does not fit any more, with an owner who says no to everything.
async fn is_out_of_date<D: Device>(phone: &mut D, way: &[&str]) -> bool {
    let seal = Seal::new(&[7; 32]);
    let (mut jobs, mut plans, mut layouts) = (Passing::default(), Plans::load_from(&phone::nowhere(), &seal).expect("empty"), Layouts::load_from(&phone::nowhere(), &seal).expect("empty"));
    let (_stop, stopped) = watch::channel(false);
    let (ask, mut questions) = mpsc::unbounded_channel();
    let (mut thinks, catalog, atlas, mut told) = (Voice::new(&["fail \"Olmadı.\""], THINKS), catalog(), Atlas::default(), Told::new());
    let consent = Consent { mode: Mode::Smart, judge: None::<&mut Judge<Voice>>, owner: Some(ask) };
    let task = Task { request: "Ali'ye geliyorum yaz", words: "Ali'ye geliyorum yaz", plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), atlas: &atlas, told: &mut told, his: Vec::new(), is_following: false, is_called: true, known: way.iter().map(|line| (*line).to_owned()).collect(), limits: Limits { may_change: true, apps: None }, consent, book: Book::new(&mut jobs, "a1", "Ali'ye geliyorum yaz", None), hands: None, web: None, stopped };
    let work = Agent::run(phone, &mut thinks, &catalog, task, Start::Blank, &|_| ());
    tokio::pin!(work);
    loop {
        tokio::select! {
            report = &mut work => break report.expect("a report").is_out_of_date,
            Some((_, reply)) = questions.recv() => drop(reply.send(false)),
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_no_of_the_owner_costs_no_habit() {
    let message = ["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "done \"Yazdım.\""];
    let (world, fate) = (World::new(), Fate::new(&[]));
    assert!(!is_out_of_date(&mut world.phone(&fate), &message).await, "he said no");
    assert!(!is_out_of_date(&mut Afar, &message).await, "nobody can enter the phone");
    let (world, fate) = (World::new(), Fate::new(&[]));
    assert!(is_out_of_date(&mut world.phone(&fate), &["open \"Notlar\"", "tap \"Artık olmayan düğme\""]).await, "a button that is gone");
}

/// Matching the exact learned words is not evidence that the city from a recent conversation may be dropped.
#[tokio::test(start_paused = true)]
async fn the_next_days_forecast_is_considered_before_opening_the_local_forecast() {
    use freefall::core::{habit, prompt};

    let said = "yarın hava nasıl";
    let (asked, heard) = ("Londra'da bugün hava nasıl?", "Londra'da bugün bulutlu.");
    let lines = vec!["open \"Hava Durumu\"".to_owned(), "look".to_owned()];
    let habits = [habit::Habit::new(said, lines.clone(), jiff::civil::DateTime::default())];
    assert_eq!(habit::recall(&habits, said, &[]), Some((said.to_owned(), lines)));
    let known = habit::recall_after(&habits, said, &[], Some((asked, heard))).map(|(_, lines)| lines).unwrap_or_default();

    let (world, fate, catalog) = (World::new(), Fate::new(&[]), catalog());
    let initial_apps = world.apps();
    let mut phone = world.phone(&fate);
    let mut mind = Voice::new(&["fail \"No forecast in this fixture.\""], Duration::ZERO);
    let seal = Seal::new(&[7; 32]);
    let (mut jobs, mut plans, mut layouts) = (Passing::default(), Plans::load_from(&phone::nowhere(), &seal).expect("no plans"), Layouts::load_from(&phone::nowhere(), &seal).expect("no layouts"));
    let (_stop, stopped) = watch::channel(false);
    let task = Task {
        request: said, words: said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: prompt::before(asked, heard), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known,
        limits: Limits { may_change: false, apps: None }, consent: Consent { mode: Mode::Ask, judge: None::<&mut Judge<Voice>>, owner: None }, book: Book::new(&mut jobs, "forecast", said, None), hands: None, web: None, stopped,
    };
    let report = Agent::run(&mut phone, &mut mind, &catalog, task, Start::Blank, &|_| ()).await.expect("simulated report");
    assert!(matches!(report.outcome, Outcome::Failed(_)));
    assert!(mind.asked.first().is_some_and(|question| question.contains(asked) && question.contains(heard) && question.contains(said)));
    assert_eq!(world.apps(), initial_apps, "the habit must not open the local forecast before asking");
}
