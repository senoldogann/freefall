//! What the service gives to a request beside (`super::beside`), what it has the phone do for it, and what it learns from it in the end.

use std::time::{Duration, Instant};

use tokio::sync::watch;
use tracing::info;

use super::beside::{Asked, AtHand, Beside, Course, Over, Stock, Thinking, Wanted, lend};
use super::shift::{is_about_the_answer, was_for_us};
use super::talk::take_warm;
use super::work::{Begun, Wish};
use super::{ServeError, Service, next, now};
use crate::afar::{AsksLock, Reach};
use crate::brain::{Brain, BrainError, Thinker};
use crate::bridge::{BridgeOp, BridgeReply, Takes};
use crate::companion::{Companion, FromApp, ToApp};
use crate::consent::{self, Judge};
use crate::core::catalog::Catalog;
use crate::core::habit;
use crate::core::job;
use crate::core::prompt;
use crate::handover;
use crate::here::{self, Carried, Finished};
use crate::jobs;
use crate::keeper::Keeper;
use crate::language::Language;
use crate::phone::{Phone, PhoneError};
use crate::ports::Mind;
use crate::store::{Choices, Habits};
use crate::web::{Searcher, answering};

/// A phone that could not be opened is left alone for so long.
const BEFORE_OPENING_AGAIN: Duration = Duration::from_secs(60);

/// Somebody who is there only once he is asked: each Claude Code is a program of some 200 MB. Whoever asks him first waits until he is there, a second or two.
pub(super) struct Late {
    thinker: Thinker,
    instructions: String,
    brain: Option<Brain>,
    /// When the request began for which he is to think, as long as he was not asked.
    begun: Option<Instant>,
}

impl Late {
    fn new(thinker: &Thinker, instructions: &str) -> Self {
        Self { thinker: thinker.clone(), instructions: instructions.to_owned(), brain: None, begun: None }
    }

    fn brain(&mut self) -> &mut Brain {
        if let Some(begun) = self.begun.take() {
            info!(ms = begun.elapsed().as_millis(), "a request beside asks whoever thinks");
        }
        self.brain.get_or_insert_with(|| Brain::start(&self.thinker, &self.instructions))
    }
}

impl Mind for Late {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.brain().ask(message, picture).await
    }

    async fn ask_with_pictures(&mut self, message: &str, pictures: &[&[u8]]) -> Result<(), BrainError> {
        self.brain().ask_with_pictures(message, pictures).await
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        match &mut self.brain {
            Some(brain) => brain.next_line().await,
            None => Ok(None),
        }
    }

    fn written(&self) -> Option<watch::Receiver<String>> {
        self.brain.as_ref().and_then(Brain::written)
    }
}

/// What he says about the memory or about a job that stands still no request beside can do: the service alone keeps the one, and goes on with the others.
pub(super) fn is_for_the_service(asked: &Asked, keeper: &Keeper, beside: &Beside) -> bool {
    let is_about_a_job = job::goes_on(&asked.text) && !is_about_the_answer(&asked.text, !asked.before.is_empty());
    asked.attachment.is_none() && ((asked.is_called && keeper.command(&asked.text, now().date()).is_some()) || (is_about_a_job && beside.leaves_unfinished()))
}

/// What a request beside takes along. The service may be at something while it gives this.
pub(super) struct Giving<'a> {
    pub(super) keeper: &'a Keeper,
    pub(super) habits: &'a Habits,
    pub(super) choices: &'a Choices,
    pub(super) catalog: &'a Catalog,
    /// As in `Conversation`.
    pub(super) mind: &'a Thinker,
    pub(super) thinker: &'a Thinker,
    /// Whoever is warm for the next talk.
    pub(super) spare: &'a mut Brain,
    /// In which he was told to answer.
    pub(super) language: Language,
    pub(super) searcher: Option<&'a Searcher>,
}

impl Giving<'_> {
    pub(super) fn to(self, asked: &Asked) -> (Stock, Thinking<Late>) {
        let Self { keeper, habits, choices, catalog, mind, thinker, spare, language, searcher } = self;
        let about = keeper.about(&asked.text, now().date());
        let stock = Stock {
            mode: choices.now().mode(now()),
            catalog: catalog.clone(),
            habits: habits.all().iter().filter(|habit| !habit::is_wrong_for(&about, &asked.text, &habit.pattern, &habit.lines)).cloned().collect(),
            facts: keeper.facts().to_vec(),
            ways: keeper.ways.all().to_vec(),
            atlas: keeper.maps.now().clone(),
            forgotten: keeper.copies.forgotten(),
        };
        // for what is known already nobody is asked
        let before = asked.before.last().map(|before| (before.words.as_str(), before.answer.as_str()));
        let is_known = asked.is_called && here::known_with(&stock.habits, &asked.text, stock.mode, catalog, before).is_some();
        let brain = (!is_known).then(|| take_warm(spare, mind, language));
        let mut first = Some(Late { brain, begun: Some(Instant::now()), ..Late::new(mind, prompt::system()) });
        let thinking = Thinking {
            judge: thinker.is_claude().then(|| Judge::giving_way_to_the_owner(Late::new(&thinker.with_claude(consent::JUDGE_MODEL), consent::JUDGE))),
            listener: Some(Late::new(thinker, &prompt::told(handover::LISTENER))),
            web: searcher.cloned().map(answering),
            mind: {
                let mind = mind.clone();
                Box::new(move || Some(first.take().unwrap_or_else(|| Late::new(&mind, prompt::system()))))
            },
        };
        (stock, thinking)
    }
}

impl Service {
    /// Whether the service does this itself, and with that it has the screen. If not it is begun beside, or as soon as it can be.
    pub(super) fn takes_itself(&mut self, asked: &mut Asked, catalog: &Catalog) -> Option<AtHand> {
        if self.beside.has_it_read(asked, &self.talk.thinker) {
            return None;
        }
        // it may wait already, and an app whose line broke asks for it once more. What he has added to it since stands only here
        if let Some(waits) = self.beside.drops(&asked.id) {
            *asked = waits;
        }
        let is_for_the_service = is_for_the_service(asked, &self.keeper, &self.beside);
        match self.beside.course_of(asked, is_for_the_service) {
            Course::AtHand(at_hand) => return Some(at_hand),
            Course::Beside => {
                // he has it in his hand
                self.opened = None;
                let giving = Giving { keeper: &self.keeper, habits: &self.habits, choices: &self.choices, catalog, mind: &self.talk.mind, thinker: &self.talk.thinker, spare: &mut self.talk.spare, language: self.talk.language, searcher: self.talk.searcher.as_ref() };
                let (stock, thinking) = giving.to(asked);
                self.beside.begin(asked.clone(), stock, thinking);
            }
            Course::Later => self.beside.lines_up(asked.clone(), is_for_the_service),
        }
        None
    }

    /// What has come of a request of its own, for an app that asks again. Where several are under way the next one may be over before that.
    pub(super) fn remembers(&mut self, id: &str, result: ToApp) {
        if self.beside.tells_them_apart() {
            self.beside.keeps(id, result.clone());
        }
        self.last = Some(Begun { id: id.to_owned(), result });
    }

    /// The service leaves the screen. A page at which he has something to do for this job, and that is lost when anything else is opened, is kept for him for a while (`Job::holds`). What waits for the
    /// screen need not be known here: it may stand in the line of the app. Whatever he says from now on lifts it.
    pub(super) fn leaves_the_screen(&self, at_hand: &AtHand, job: &str) {
        if let Some(time) = jobs::find(&self.jobs, job).and_then(|job| job.holds(now())) {
            at_hand.keeps_the_page(job, time);
        }
    }

    /// Whether the phone is open, or was opened for a request beside just now as for any other.
    async fn is_open_for(&mut self, lane: &str, phone: &mut Phone) -> Result<bool, PhoneError> {
        if !phone.is_locked().await? {
            return Ok(true);
        }
        // a job that waits for that asks every second
        if !self.choices.now().opens_when_asked || self.beside.stayed_shut.is_some_and(|since| since.elapsed() < BEFORE_OPENING_AGAIN) {
            return Ok(false);
        }
        let is_open = self.open_up(&mut Reach::Here(phone)).await?.is_ok();
        self.beside.stayed_shut = (!is_open).then(tokio::time::Instant::now);
        if is_open && self.beside.is_at_a_job(lane) {
            // he may have put it away long ago
            self.opened = Some(Instant::now());
        }
        Ok(is_open)
    }

    /// Has the phone do what a request beside wants of it, and goes on hearing the app meanwhile. `came` is `Some(None)` afterwards if the app has gone.
    pub(super) async fn lend_a_hand(&mut self, wanted: Wanted, phone: &mut Phone, catalog: &Catalog, app: Option<&mut Companion>, came: &mut Option<Option<FromApp>>) -> Result<(), ServeError> {
        if !self.beside.is_awaited(&wanted) {
            return Ok(());
        }
        // these two are answered on a locked phone as well, and nobody opens it for them
        let is_open = matches!(wanted.op, BridgeOp::Apps | BridgeOp::LetGo) || self.is_open_for(&wanted.lane, phone).await?;
        if wanted.op == BridgeOp::IsLocked || !is_open {
            let reply = if wanted.op == BridgeOp::IsLocked { BridgeReply::Bool { value: !is_open } } else { BridgeReply::Error { text: "the phone is locked".into() } };
            self.beside.answers(&wanted, reply);
            return Ok(());
        }
        let takes_the_screen = wanted.op.takes() == Takes::TheScreen;
        if takes_the_screen {
            // whatever page he was brought to for a job is not in front any more
            self.runner.make_way(&mut self.jobs)?;
        }
        if let BridgeOp::Open { bundle_id, .. } | BridgeOp::GoTo { bundle_id, .. } = &wanted.op {
            self.keeper.opened(bundle_id);
        }
        let (begun, asks_lock) = (Instant::now(), Reach::Here(&mut *phone).asks_lock());
        let reply = self.hears_until(lend(phone, wanted.op.clone()), &asks_lock, catalog, app, came).await;
        if takes_the_screen {
            // what came to the front was not his doing
            self.keeper.worked(begun);
        }
        self.beside.answers(&wanted, reply);
        Ok(())
    }

    /// The phone is at this for one of them, and the app and the others are heard meanwhile.
    pub(super) async fn hears_until(&mut self, work: impl Future<Output = BridgeReply>, asks_lock: &AsksLock, catalog: &Catalog, mut app: Option<&mut Companion>, came: &mut Option<Option<FromApp>>) -> BridgeReply {
        tokio::pin!(work);
        loop {
            tokio::select! {
                biased;
                reply = &mut work => return reply,
                message = next(app.as_deref_mut()), if came.is_none() => match message {
                    Some(message) => self.hears_meanwhile(message, catalog),
                    None => *came = Some(None),
                },
                Some(other) = self.beside.wants.recv() => match other.op {
                    // he may have put it away since this was begun
                    BridgeOp::IsLocked if !self.choices.now().opens_when_asked => self.beside.hears_of_the_lock(other, asks_lock),
                    _ => self.beside.puts_off(other, self.apps.all()),
                },
            }
        }
    }

    /// One more request does not wait until the phone is done with something for another one. Everything else comes next.
    fn hears_meanwhile(&mut self, message: FromApp, catalog: &Catalog) {
        let is_begun = self.beside.goes_on_beside()
            && self.beside.turns.is_taken()
            && Asked::of(&message).is_some_and(|mut asked| !self.beside.is_written_down(&asked.id) && self.takes_itself(&mut asked, catalog).is_none());
        if !is_begun {
            self.put_off.push_back(message);
        }
    }

    /// A request beside is over, and the app has heard what came of it. What it leaves is taken over here and not in its thread, because all of that is kept in memory as well.
    pub(super) fn sees_out(&mut self, over: Over, app: Option<&Companion>) -> Result<(), ServeError> {
        let Over { asked, carried: Carried { last, finished }, left, forgotten, took } = over;
        let (thoughts, has_habit) = finished.as_ref().map_or((0, false), |finished| (finished.report.thoughts, finished.pattern.is_some()));
        info!(ms = took.as_millis(), end = kind(&last), thoughts, has_habit, "a request beside is over");
        // it may have been an answer to the card on which it ended
        self.put_off.extend(left);
        self.jobs.look_again();
        self.beside.is_seen_out(&asked.id);
        self.plans.look_again()?;
        self.layouts.look_again()?;
        if last == ToApp::Rests {
            self.runner.turns_to(&asked.id);
            // from afar it may have to wait for the phone, and he has heard no end of it
            self.say_that_it_waits(app);
        } else {
            self.told_at = Some(Instant::now());
            // he looks at what it has brought up
            self.runner.step_aside(now());
        }
        // what he wanted forgotten since may be in it
        if let Some(finished) = finished.filter(|_| forgotten == self.keeper.copies.forgotten()) {
            self.learn_from(&asked, &last, finished)?;
        }
        self.show_all(app);
        Ok(())
    }

    /// As after a request of the service (`Service::have_it_done`).
    fn learn_from(&mut self, asked: &Asked, last: &ToApp, finished: Finished) -> Result<(), ServeError> {
        let Finished { said, report, pattern, way, is_heard, turn, heard_before, .. } = finished;
        if let Some(apps) = &report.apps {
            self.knows_apps(apps.clone())?;
        }
        self.keeper.walked(&report, now().date());
        // what he has added on the way is in the words, and nobody says it like that again
        if said == asked.text {
            let heard = Some(heard_before.as_str()).filter(|heard| !heard.is_empty());
            self.draw_lesson(&said, pattern.as_deref(), &report, is_heard, heard)?;
            if asked.is_called && is_heard {
                self.keep_way(&said, way.as_ref(), &report, &turn.approved, heard)?;
            }
        }
        let wish = Wish { id: &asked.id, is_watched: true, request: &said, words: &said, is_called: asked.is_called, page: None, attachment: None, share: None };
        if was_for_us(&wish, asked.by_phrase, last) {
            self.keeper.hear(turn, now().date());
        }
        Ok(())
    }
}

/// For the log, which tells nothing of what was said.
fn kind(last: &ToApp) -> &'static str {
    match last {
        ToApp::Done { .. } => "done",
        ToApp::Answer { .. } => "answer",
        ToApp::Rests => "rests",
        _ => "failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::Endpoint;
    use crate::core::provider::Effort;
    use crate::seal::Seal;

    #[tokio::test]
    async fn whoever_does_a_request_beside_thinks_as_much_as_he_has_chosen_and_whoever_listens_does_not() {
        let (folder, seal) = (std::env::temp_dir().join(format!("freefall-test-{:016x}", rand::random::<u64>())), Seal::new(&[7; 32]));
        let [mind, thinker] = [Effort::High, Effort::Low].map(|effort| Thinker::Other(Endpoint { base: "http://127.0.0.1:9".into(), key: None, model: "some".into(), effort: Some(effort) }));
        let (keeper, habits, choices) = (Keeper::at(&folder, &seal, thinker.clone()).expect("empty"), Habits::load_from(&folder, &seal).expect("none"), Choices::load_from(&folder).expect("none"));
        let mut spare = Brain::Nobody { why: String::new() };
        let giving = Giving { keeper: &keeper, habits: &habits, choices: &choices, catalog: &Catalog::default(), mind: &mind, thinker: &thinker, spare: &mut spare, language: Language::now(), searcher: None };
        let asked = Asked { id: "1".into(), text: "İki notuma da bak".into(), is_called: true, by_phrase: false, chat: None, before: Vec::new(), said: tokio::time::Instant::now(), attachment: None };
        let (_, mut thinking) = giving.to(&asked);
        // for the request, and for each part if it becomes a job
        for _ in 0..3 {
            assert_eq!((thinking.mind)().expect("somebody").thinker, mind);
        }
        assert_eq!(thinking.listener.expect("somebody").thinker, thinker);
    }
}
