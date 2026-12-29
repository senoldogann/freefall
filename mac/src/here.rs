//! One request done inside the app of the phone, without a Mac (research_notes/2026-12-28-agent-in-the-app.md). The agent, its rules and its
//! questions are those of the service. The hands are the tunnel of the app, which is told a `BridgeOp` in the same words as by a Mac, and
//! what the service keeps besides, such as plans, habits and jobs, is not there.

pub mod plans;
pub mod speaking;

use std::time::Duration;

use jiff::ToSpan;
use tokio::sync::{mpsc, oneshot, watch};
use tracing::warn;

use crate::abilities::{self, Deed, Work};
use crate::agent::{Agent, AgentError, Errand, Event, OrderReply, Outcome, Start, Task};
use crate::brain::BrainError;
use crate::bridge::{BridgeDevice, BridgeOp, BridgeSender};
use crate::clock;
use crate::companion::{FromApp, ToApp};
use crate::consent::{Consent, Judge, TIME_TO_ANSWER};
use crate::core::action::{self, Action};
use crate::core::atlas::{Atlas, Told};
use crate::core::catalog::Catalog;
use crate::core::guard::{self, Limits, Mode, Rule};
use crate::core::inquiry::Inquiry;
use crate::core::job::{End, Job};
use crate::core::order;
use crate::core::prompt;
use crate::core::provider::Trouble;
use crate::core::words::fold;
use crate::jobs::{self, Book, Lasting};
use crate::ports::Mind;
use crate::serve::question::{OpenQuestion, expired};
use crate::store::{Keep, Layouts, Plans};
use crate::web::Web;

/// What the owner said, as `FromApp::Task` has it.
pub struct Wish<'a> {
    pub id: &'a str,
    pub words: &'a str,
    pub is_called: bool,
    pub by_phrase: bool,
    /// What was read while he spoke.
    pub seen: Option<speaking::Seen>,
}

/// Where it is written down what cannot be undone, and whether that is still there after iOS has ended the app.
pub struct Shelf<'a> {
    pub jobs: &'a mut dyn Keep,
    pub lasting: Lasting,
    pub planning: Planning<'a>,
}

/// What is planned on this phone.
#[derive(Default)]
pub struct Planning<'a> {
    /// `None` where nobody keeps any. Then none is taken either.
    pub plans: Option<&'a mut Plans>,
    /// He has just started a plan, and this is what it asks for. The words of the request are those with which he planned it.
    pub task: Option<&'a str>,
}

/// To the app and back. What comes in is about this request only: nobody else hears it.
pub struct Line<'a> {
    pub incoming: &'a mut mpsc::UnboundedReceiver<FromApp>,
    pub outgoing: &'a mpsc::UnboundedSender<ToApp>,
}

/// Who thinks, and who helps. Without a judge the owner is asked about every step that needs a yes, and without the web nothing is looked up.
pub struct Minds<'a, M> {
    pub mind: &'a mut M,
    pub judge: Option<&'a mut Judge<M>>,
    pub web: Option<Web>,
}

impl<'a, M> Minds<'a, M> {
    pub fn alone(mind: &'a mut M) -> Self {
        Self { mind, judge: None, web: None }
    }
}

/// Between two looks at the clock while a question is open.
const TICK: Duration = Duration::from_secs(1);

const LOCKED: &str = "Telefon kilitli. Kilidini açıp yeniden söyle.";
const BROKE_OFF: &str = "Bir aksilik oldu, iş yarım kalmış olabilir.";
const ASK_AGAIN: &str = "Bunu daha önce yapmış olabilirim. Yine de yapayım mı?";
const ASK_AGAIN_PLACE: &str = "Yarım kalan iş";
const ASK_AGAIN_YES: &str = "Yine de yap";
const REPLACED: &str = "Aynı istek yeniden yapıldı.";

/// The lines of a request that needs neither a thought nor a yes.
pub fn known(words: &str, mode: Mode, catalog: &Catalog) -> Option<Vec<String>> {
    let lines = abilities::known(words, &[], catalog).or_else(|| abilities::opening(words, &[], catalog))?;
    lines.iter().all(|line| is_free(line, mode)).then_some(lines)
}

fn is_free(line: &str, mode: Mode) -> bool {
    match action::parse(line) {
        // nothing keeps how the home screen was
        Ok(Action::Deed(Deed { work: Work::Icons(_), .. })) => false,
        Ok(Action::Deed(Deed { risk, .. })) => risk.is_none_or(|(risk, _)| guard::rule(mode, risk) == Rule::Free),
        line => line.is_ok(),
    }
}

/// Does it and returns the one last line for the owner; everything before that goes over the line. Whoever thinks is asked only for what is not
/// `known`; where there is nobody yet, that is `Brain::Nobody`. `clock` has to go on while the phone sleeps, as the timers here do not:
/// an open question ends by it.
pub async fn carry_out<M: Mind>(wish: &Wish<'_>, mode: Mode, catalog: &Catalog, minds: Minds<'_, M>, shelf: Shelf<'_>, line: Line<'_>, clock: &dyn Fn() -> Duration) -> ToApp {
    let Shelf { jobs, lasting, planning } = shelf;
    // the app asks again for what it has not heard the end of
    if let Some(job) = jobs::find(jobs, wish.id) {
        return left_over(job);
    }
    let Line { incoming, outgoing } = line;
    let mut page = wish.seen.as_ref();
    // the same words again may be what was done already, before the app could hear of it
    if lasting == Lasting::Kept
        && let Some((old_id, title)) = may_have_done(jobs, wish.words)
    {
        let inquiry = Inquiry { question: ASK_AGAIN.into(), place: ASK_AGAIN_PLACE.into(), content: title.clone(), yes: ASK_AGAIN_YES.into() };
        if ask_again(wish.id, inquiry, &mut *incoming, outgoing, clock).await {
            // he may have gone anywhere while he was asked
            page = None;
            if let Err(error) = jobs::end(jobs, &old_id, REPLACED, false) {
                warn!(%error, "how it ended is not in the book");
            }
        } else {
            // the old one stays open: nothing keeps his answer, and the app may send the same line again
            return ToApp::Failed { text: not_done(&title) };
        }
    }
    let last = told(work(wish, page, mode, catalog, minds, Shelf { jobs: &mut *jobs, lasting, planning }, Line { incoming, outgoing }, clock).await);
    let ended = match &last {
        ToApp::Done { text } | ToApp::Answer { text } => jobs::end(jobs, wish.id, text, true),
        // something was done for good before that. He hears that it failed and may say it again, so the book goes on knowing of it
        ToApp::Failed { .. } if jobs::find(jobs, wish.id).is_some_and(|job| jobs::may_have_done(job).is_some()) => Ok(()),
        ToApp::Failed { text } => jobs::end(jobs, wish.id, text, false),
        _ => jobs::remove(jobs, wish.id),
    };
    // it stays open in the book then, and is not done again either
    if let Err(error) = ended {
        warn!(%error, "how it ended is not in the book");
    }
    last
}

/// The request in the book that may have done the same thing already: not ended, the same words, no older than an hour,
/// with a step in its ledger that must not happen twice.
fn may_have_done(jobs: &dyn Keep, words: &str) -> Option<(String, String)> {
    let folded = fold(words);
    let now = clock::now();
    jobs.all().iter().rev().find_map(|job| {
        let entry = jobs::may_have_done(job)?;
        (job.end.is_none() && fold(&job.words) == folded && job.since >= now.saturating_sub(jobs::ASKED_AGAIN_WITHIN.hours())).then(|| (job.id.clone(), entry.title()))
    })
}

fn not_done(title: &str) -> String {
    format!("Bunu yapmış olabilirim, bir daha yapmadım: {title}.")
}

/// Asks the owner once over the line, with the same clock and time as every other question.
async fn ask_again(wish_id: &str, inquiry: Inquiry, incoming: &mut mpsc::UnboundedReceiver<FromApp>, outgoing: &mpsc::UnboundedSender<ToApp>, clock: &dyn Fn() -> Duration) -> bool {
    let (reply, _answer) = oneshot::channel();
    let about = inquiry.id();
    let mut asked = Asked { question: Some(OpenQuestion { inquiry: inquiry.clone(), reply }), at: clock() };
    drop(outgoing.send(ToApp::Ask { inquiry }));
    loop {
        tokio::select! {
            _ = asked.over(clock), if asked.question.is_some() => {
                drop(outgoing.send(ToApp::Expired { about: about.clone() }));
                return false;
            }
            message = incoming.recv() => match message {
                None => return false,
                Some(FromApp::Consent { about: answered, is_given }) => {
                    let is_late = asked.is_late(clock);
                    if let Some(question) = asked.question.take_if(|question| question.inquiry.id() == answered) {
                        if is_late || question.answer(is_given).is_err() {
                            drop(outgoing.send(ToApp::Expired { about: answered }));
                            return false;
                        }
                        return is_given;
                    }
                }
                Some(FromApp::Stop { id }) if id == wish_id => {
                    asked.question = None;
                    return false;
                }
                Some(_) => {}
            }
        }
    }
}

/// What the owner hears about a request that is in the book already. It is not done again.
fn left_over(job: &Job) -> ToApp {
    match &job.end {
        Some(End { text, has_worked: true }) => ToApp::Done { text: text.clone() },
        Some(End { text, has_worked: false }) => ToApp::Failed { text: text.clone() },
        None => {
            let open = job.ledger.iter().rfind(|entry| entry.is_open());
            ToApp::Failed { text: open.map_or_else(|| BROKE_OFF.to_owned(), |entry| format!("Yarıda kaldım. Bunu yapmış olabilirim, bir daha yapmadım: {}.", entry.title())) }
        }
    }
}

fn told(outcome: Result<Outcome, AgentError>) -> ToApp {
    match outcome {
        Ok(Outcome::Done(text)) => ToApp::Done { text },
        Ok(Outcome::Answer(text)) => ToApp::Answer { text },
        Ok(Outcome::Failed(text)) => ToApp::Failed { text },
        Ok(Outcome::Stopped) => ToApp::Failed { text: "Durdurdum.".into() },
        Ok(Outcome::Parts(_)) => ToApp::Failed { text: "Bu iş birkaç ayrı adım istiyor, telefon tek başına henüz hepsini birden yapamıyor. Adımları tek tek söyle.".into() },
        Ok(Outcome::Needs(gate)) => ToApp::Failed { text: format!("Buradan sonrası sende: {}. Ben arkasından devam edemiyorum, bitince yeniden söyle.", gate.card.content.trim_end_matches('.')) },
        Err(AgentError::Brain(error)) => {
            warn!(%error, "whoever thinks failed");
            ToApp::Failed { text: silent(&error).into() }
        }
        Err(error) => {
            warn!(%error, "a request broke off");
            ToApp::Failed { text: BROKE_OFF.into() }
        }
    }
}

fn silent(error: &BrainError) -> &'static str {
    match error.trouble() {
        Trouble::Absent => "Bunun için düşünmem gerekiyor, telefon tek başına henüz düşünemiyor.",
        #[cfg(feature = "direct")]
        Trouble::Spent(span) => crate::core::provider::spent(span),
        #[cfg(feature = "direct")]
        Trouble::NotKept => crate::core::provider::NOT_KEPT,
        Trouble::Status(401 | 403) => "Anahtarın kabul edilmedi. Ayarlar'da Beyin sayfasından yenile.",
        Trouble::Status(404) => "Seçtiğin model tanınmadı. Ayarlar'da Beyin sayfasından başka bir model seç.",
        Trouble::NoCredit => "Anahtarının hesabında bakiye kalmamış, düşünemiyorum.",
        Trouble::Limit { .. } => "Anahtarının hesabındaki sınır dolmuş, düşünemiyorum.",
        Trouble::Declined => "Düşünen model kendi güvenlik kuralı yüzünden buna cevap vermedi. Başka sözlerle yeniden söyle.",
        _ => "Düşünürken yanıt alamadım, işi tamamlayamadım.",
    }
}

/// What the owner sees while it is done.
fn shown(event: Event) -> Option<ToApp> {
    match event {
        Event::Starting { what, doing } => Some(ToApp::Working { text: what, doing }),
        Event::Look { place } => Some(ToApp::Look { text: format!("Telefona bakar mısın? {place} için yüzün gerekiyor.") }),
        Event::Thought { .. } | Event::Step { .. } | Event::Shown { .. } => None,
    }
}

/// A question that the owner has before him, and what the clock said when he got it.
struct Asked {
    question: Option<OpenQuestion>,
    at: Duration,
}

impl Asked {
    fn is_late(&self, clock: &dyn Fn() -> Duration) -> bool {
        clock().saturating_sub(self.at) >= TIME_TO_ANSWER
    }

    /// Resolves with the id of the question once nobody waits for the answer any more, or once its time is over by the clock. It is closed then.
    async fn over(&mut self, clock: &dyn Fn() -> Duration) -> String {
        loop {
            tokio::select! {
                about = expired(&mut self.question) => return about,
                () = tokio::time::sleep(TICK) => {}
            }
            if self.is_late(clock)
                && let Some(question) = self.question.take()
            {
                return question.inquiry.id();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn work<M: Mind>(wish: &Wish<'_>, seen: Option<&speaking::Seen>, mode: Mode, catalog: &Catalog, minds: Minds<'_, M>, shelf: Shelf<'_>, line: Line<'_>, clock: &dyn Fn() -> Duration) -> Result<Outcome, AgentError> {
    let Minds { mind, judge, web } = minds;
    let Shelf { jobs, lasting, planning } = shelf;
    let Line { incoming, outgoing } = line;
    let (sender, mut pump) = BridgeSender::new();
    let mut device = BridgeDevice::new(sender.clone());
    let (stop, stopped) = watch::channel(false);
    let (ask, mut questions) = mpsc::unbounded_channel();
    let (hands, mut orders) = mpsc::unbounded_channel();
    let (mut nowhere, mut layouts, mut heard) = (Plans::none(), Layouts::none(), Told::new());
    let request = planning.task.unwrap_or(wish.words);
    // an app that does not listen any more has closed `incoming` as well, and that is attended to
    let tell = |message: ToApp| drop(outgoing.send(message));
    let notify = |event: Event| if let Some(message) = shown(event) { tell(message) };
    // as in `serve::work`: nobody can judge by the words alone whether they were said to somebody else
    let mode = if wish.is_called { mode } else { Mode::Ask };
    let before = match (wish.is_called, wish.by_phrase) {
        (false, _) => prompt::NOT_CALLED,
        (true, true) => prompt::BY_PHRASE,
        (true, false) => "",
    };
    let before = format!("{}{}{before}", prompt::NOT_KEPT, if planning.plans.is_some() { prompt::PLANS_KEPT } else { "" });
    let task = Task {
        request, words: wish.words, plans: planning.plans.unwrap_or(&mut nowhere), layouts: &mut layouts, facts: Vec::new(), is_called: wish.is_called, before, way: String::new(), atlas: &Atlas::default(), told: &mut heard, his: Vec::new(), is_following: false,
        known: if wish.is_called { known(request, mode, catalog).unwrap_or_default() } else { Vec::new() },
        limits: Limits { may_change: true, apps: None },
        // what nobody called for is always asked about, however harmless it looks
        consent: Consent { mode, judge: judge.filter(|_| wish.is_called), owner: Some(ask) },
        book: Book::here(jobs, wish.id, wish.words, lasting), hands: Some(hands), web, stopped,
    };
    let mut asked = Asked { question: None, at: Duration::ZERO };
    let mut open_order: Option<(String, OrderReply)> = None;
    let mut is_heard = true;
    let outcome = {
        let work = async {
            if device.is_locked().await? {
                return Ok(Outcome::Failed(LOCKED.into()));
            }
            let start = match seen.and_then(|seen| Some((seen, seen.page(wish.words)?))) {
                Some((seen, page)) => {
                    device.saw(&seen.reply);
                    Start::Seen(page.clone())
                }
                None => Start::Blank,
            };
            Agent::run(&mut device, mind, catalog, task, start, &notify).await.map(|report| report.outcome)
        };
        tokio::pin!(work);
        loop {
            tokio::select! {
                outcome = &mut work => break outcome,
                (id, op) = pump.next() => if is_heard { tell(ToApp::Bridge { id, op }) } else { pump.hang_up() },
                // without an app `reply` is dropped, and whoever asks hears at once that there is nobody
                Some((inquiry, reply)) = questions.recv() => if is_heard {
                    asked = Asked { question: Some(OpenQuestion { inquiry: inquiry.clone(), reply }), at: clock() };
                    tell(ToApp::Ask { inquiry });
                },
                about = asked.over(clock), if asked.question.is_some() => tell(ToApp::Expired { about }),
                Some(Errand { id, order, reply }) = orders.recv() => if is_heard {
                    open_order = Some((id.clone(), reply));
                    tell(ToApp::Order { id, order });
                } else {
                    drop(reply.send(Err(order::NO_APP.into())));
                },
                message = incoming.recv(), if is_heard => match message {
                    // nobody is there to press, to answer or to hear of it
                    None => {
                        is_heard = false;
                        pump.hang_up();
                        (asked.question, open_order) = (None, None);
                    }
                    Some(FromApp::BridgeResult { id, reply }) => pump.answer(id, *reply),
                    Some(FromApp::Did { id, receipt }) => if let Some((_, reply)) = open_order.take_if(|(open, _)| *open == id) { drop(reply.0.send(receipt)) },
                    Some(FromApp::Consent { about, is_given }) => {
                        // the phone may have slept since, and the clock is looked at only now
                        let is_late = asked.is_late(clock);
                        if let Some(question) = asked.question.take_if(|question| question.inquiry.id() == about)
                            && (is_late || question.answer(is_given).is_err())
                        {
                            tell(ToApp::Expired { about });
                        }
                    }
                    Some(FromApp::Stop { id }) if id == wish.id => {
                        asked.question = None;
                        stop.send_replace(true);
                    }
                    Some(_) => {}
                },
            }
        }
    };
    // our keyboard, if it is still there, would hide that of iOS from him. Nobody waits for the answer
    tokio::select! {
        biased;
        _ = sender.call(BridgeOp::LetGo) => {}
        (id, op) = pump.next() => tell(ToApp::Bridge { id, op }),
    }
    outcome
}
