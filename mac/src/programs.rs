//! Another program of this Mac hands something to the phone (`freefall mcp`). A program is not the owner, and what it asks for may come
//! from a web page it has read. So:
//!
//! 1. Whatever cannot be undone is asked, in every mode, and the question says who wants it. Without an answer it is not done.
//! 2. Nothing is done until the owner has switched this on, on this Mac (`freefall agents on`).
//! 3. A locked phone stays locked.
//! 4. It waits for nothing and nobody waits for it: while the owner is at something it hears "busy", and if he calls, it ends.
//! 5. The app shows what is done and for whom, and keeps it in the list of past requests with the name of the program.
//! 6. Only the sentence he would hear goes back.
//! 7. Nothing is learned from it, not where one of his places is either, and it neither plans nor touches the memory.
//! 8. Its words go into no log and into no file of this Mac.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, watch};
use tracing::info;

use crate::agent::{Agent, AgentError, Errand, Event, OrderReply, Outcome, Report, Start, Task};
use crate::companion::{FromApp, ToApp};
use crate::consent::Consent;
use crate::core::atlas::{Atlas, Told as ToldMaps};
use crate::core::catalog::Catalog;
use crate::core::guard::{Limits, Mode};
use crate::core::order;
use crate::core::prompt;
use crate::jobs::{self, Book};
use crate::language::{Both, both};
use crate::ports::{Device, Mind};
use crate::serve::question::{OpenQuestion, expired};
use crate::store::{Keep, Layouts, Plans, StoreError};
use crate::web::{Question, Searcher};

pub const SWITCHED_OFF: Both = both("Kapalı. Sahibi bu Mac'te “freefall agents on” yazarak açar.", "Switched off. The owner turns it on with \"freefall agents on\" on this Mac.");
pub const BUSY: Both = both("Telefon şu an meşgul ya da ulaşılamıyor. Biraz sonra yeniden dene.", "The phone is busy or out of reach right now. Try again in a while.");
pub const LOCKED: Both = both("Telefon kilitli.", "The phone is locked.");
pub const HIS_ALONE: Both = both("Hafızayla yalnızca sahibi ilgilenebilir.", "Only the owner deals with what is remembered about him.");
pub const NO_APP: Both = both("Telefonda Freefall'a ulaşamadım ya da sürümü eski. Uygulamayı güncelleyip aç.", "I couldn't reach Freefall on the phone, or it is too old for this. Update the app and open it.");
const ENDED_FOR_OWNER: Both = both("Durdurdum: telefon sahibine gerekti ya da o durdurdu.", "I stopped: the owner needed the phone or stopped it.");

/// So much of the name a program gives itself is shown.
const MOST_LETTERS: usize = 30;

/// What a program asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// What it calls itself. That is shown, and nothing is decided by it.
    pub name: String,
    /// The request in plain words.
    pub text: String,
}

/// What goes back to whoever asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Told {
    /// The service is at it. This stays on this side of the socket.
    Taken,
    Answer { text: String, is_done: bool },
}

impl Told {
    pub fn done(text: String) -> Self {
        Self::Answer { text, is_done: true }
    }

    pub fn not_done(text: String) -> Self {
        Self::Answer { text, is_done: false }
    }

    /// The same that the app is told.
    pub fn of(result: &ToApp) -> Self {
        match result {
            ToApp::Done { text } | ToApp::Answer { text } => Self::done(text.clone()),
            ToApp::Failed { text } => Self::not_done(text.clone()),
            _ => Self::not_done(ENDED_FOR_OWNER.into()),
        }
    }
}

/// A request that waits to be taken up.
pub struct Call {
    pub asked: Asked,
    /// Closed once whoever asked has gone.
    pub tell: mpsc::UnboundedSender<Told>,
}

/// What stands in the way when a program asks.
#[derive(Debug, Clone, Copy)]
pub struct Circumstances {
    pub is_on: bool,
    /// The owner speaks, a request or a job of his is under way or waits for him, or something planned is due.
    pub is_busy: bool,
    pub is_locked: bool,
    pub is_about_memory: bool,
}

/// Takes the request up, or says why not. False: nothing more is to be done.
pub fn admit(call: &Call, circumstances: Circumstances) -> bool {
    let Circumstances { is_on, is_busy, is_locked, is_about_memory } = circumstances;
    let why = match () {
        () if !is_on => Some(SWITCHED_OFF),
        () if is_locked => Some(LOCKED),
        () if is_busy => Some(BUSY),
        () if is_about_memory => Some(HIS_ALONE),
        () => None,
    };
    let told = why.map_or(Told::Taken, |why| Told::not_done(why.into()));
    // one that was given up on must not be begun
    call.tell.send(told).is_ok() && why.is_none()
}

/// The name as it is shown: one short line, whatever the program claims.
pub fn shown_name(claim: &str) -> String {
    let plain: String = claim.chars().map(|c| if c.is_control() || matches!(c, '"' | '“' | '”' | ':') { ' ' } else { c }).collect();
    let name: String = plain.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MOST_LETTERS).collect();
    if name.trim().is_empty() { say!("Bir program", "A program") } else { name.trim().to_owned() }
}

/// What the request needs of this Mac.
pub struct Desk<'a> {
    pub catalog: &'a Catalog,
    pub layouts: &'a mut Layouts,
    pub jobs: &'a mut dyn Keep,
    pub atlas: &'a Atlas,
    pub searcher: Option<&'a mut Searcher>,
}

/// The line to the app on the phone.
pub struct Line<'a> {
    pub incoming: &'a mut mpsc::UnboundedReceiver<FromApp>,
    /// Says something about the task with this number.
    pub say: &'a dyn Fn(&str, ToApp),
    /// The kinds of orders the app carries out.
    pub orders: Vec<String>,
    /// What the app says that is not about this request. The service sees to it afterwards.
    pub put_off: &'a mut VecDeque<FromApp>,
}

/// A number that the app can take for one of its own.
pub fn fresh_id() -> String {
    let bytes: [u8; 16] = rand::random();
    let hex = |range: std::ops::Range<usize>| bytes[range].iter().map(|byte| format!("{byte:02X}")).collect::<String>();
    format!("{}-{}-{}-{}-{}", hex(0..4), hex(4..6), hex(6..8), hex(8..10), hex(10..16))
}

/// Does the request, with the app showing it and the owner there to be asked. It ends as soon as he wants the phone, or whoever asked
/// has `gone`. Nothing is kept of it but what a step that cannot be undone needs. Returns the number under which the app shows it: what
/// came of it has not been said yet.
pub async fn carry_out<D: Device, M: Mind>(asked: &Asked, gone: impl Future<Output = ()>, phone: &mut D, brain: &mut M, desk: Desk<'_>, line: Line<'_>) -> Result<(String, Result<Report, AgentError>), StoreError> {
    let (id, name) = (fresh_id(), shown_name(&asked.name));
    let Desk { catalog, layouts, jobs, atlas, mut searcher } = desk;
    let Line { incoming, say, orders, put_off } = line;
    say(&id, ToApp::Visitor { name: name.clone(), request: asked.text.clone() });
    let (stop, stopped) = watch::channel(false);
    let (steps, mut news) = mpsc::unbounded_channel();
    let notify = move |event: Event| {
        let message = match event {
            Event::Starting { what, doing } => ToApp::Working { text: what, doing },
            Event::Look { place } => ToApp::Look { text: say!("Telefona bakar mısın? {place} için yüzün gerekiyor.", "Could you look at the phone? {place} needs your face.") },
            // of the rest nothing is logged and nothing said early
            Event::Thought { .. } | Event::Step { .. } | Event::Shown { .. } | Event::Opening { .. } => return,
        };
        let _ = steps.send(message);
    };
    let (ask, mut questions) = mpsc::unbounded_channel();
    let (hands, mut errands) = mpsc::unbounded_channel();
    let (web, mut lookups) = mpsc::unbounded_channel();
    let web = searcher.is_some().then_some(web);
    let mut plans = Plans::none();
    let mut told = ToldMaps::new();
    // no judge: in this mode he is asked, and nobody's opinion about a program's words may stand in for him
    let consent: Consent<'_, M> = Consent { mode: Mode::Ask, judge: None, owner: Some(ask) };
    // the owner has said nothing, so nothing is allowed for his words: codes stay hidden, alarms stay, and links lead only where they always may
    let task = Task {
        request: &asked.text, words: "", plans: &mut plans, layouts, facts: Vec::new(), is_called: false, before: prompt::told(prompt::FROM_PROGRAM), way: String::new(),
        atlas, told: &mut told, his: Vec::new(), is_following: false, known: Vec::new(), limits: Limits { may_change: true, apps: None }, consent,
        book: Book::for_another(&mut *jobs, &id), hands: Some(hands), web, vault: &[], stopped,
    };
    let mut open_question: Option<OpenQuestion> = None;
    let mut open_order: Option<(String, OrderReply)> = None;
    let outcome = {
        let work = Agent::run(phone, brain, catalog, task, Start::Blank, &notify);
        tokio::pin!(work, gone);
        let (mut is_app_gone, mut is_stopped) = (false, false);
        loop {
            let mut ends = false;
            tokio::select! {
                // what he says comes before the next step
                biased;
                message = incoming.recv(), if !is_app_gone => match message {
                    // nobody would see what is done
                    None => (is_app_gone, ends) = (true, true),
                    Some(FromApp::Consent { about, is_given }) => match open_question.take_if(|question| question.inquiry.id() == about) {
                        Some(question) => if let Err(about) = question.answer(is_given) { say(&id, ToApp::Expired { about }) },
                        None => put_off.push_back(FromApp::Consent { about, is_given }),
                    },
                    Some(FromApp::Did { id: order, receipt }) => {
                        if let Some((_, reply)) = open_order.take_if(|(open, _)| *open == order) { let _ = reply.0.send(receipt); }
                    }
                    Some(FromApp::Stop { id: other }) if other == id => ends = true,
                    // his request goes first
                    Some(message @ (FromApp::Listening | FromApp::Hearing { .. } | FromApp::Task { .. })) => {
                        put_off.push_back(message);
                        ends = true;
                    }
                    // our app is in front because we opened it
                    Some(FromApp::StepAside) => {}
                    Some(message) => put_off.push_back(message),
                },
                () = &mut gone, if !is_stopped => ends = true,
                outcome = &mut work => break outcome,
                Some(message) = news.recv() => say(&id, message),
                Some((mut inquiry, reply)) = questions.recv() => {
                    // once it is to end nobody is asked any more, and dropped counts as not answered
                    if !is_stopped && !is_app_gone {
                        info!("the owner is asked for another program");
                        inquiry.question = say!("{name} istiyor. {}", "{name} wants this. {}", inquiry.question);
                        say(&id, ToApp::Ask { inquiry: inquiry.clone() });
                        open_question = Some(OpenQuestion { inquiry, reply });
                    }
                }
                about = expired(&mut open_question) => say(&id, ToApp::Expired { about }),
                Some(Errand { id: number, order, reply }) = errands.recv() => {
                    if is_stopped || is_app_gone {
                        drop(reply.send(Err(order::NO_APP.into())));
                    } else if !orders.iter().any(|kind| kind == order.kind()) {
                        drop(reply.send(Err(order::OLD_APP.into())));
                    } else {
                        open_order = Some((number.clone(), reply));
                        say(&id, ToApp::Order { id: number, order });
                    }
                }
                Some(Question { text, reply }) = lookups.recv() => {
                    if let Some(searcher) = &mut searcher {
                        let answer = searcher.look_up(text);
                        tokio::spawn(async move { reply.send(answer.await.map_err(|error| error.to_string())) });
                    }
                }
            }
            if ends && !is_stopped {
                is_stopped = true;
                let _ = stop.send(true);
                (open_question, open_order) = (None, None);
            }
        }
    };
    // a step that may have been done for good stays known for a while, or the same request would do it again
    jobs::give_up(jobs, &id)?;
    info!(end = outcome.as_ref().map_or("broke off", |report| report.outcome.kind()), "done for another program");
    Ok((id, outcome))
}

/// What he would hear of it, for the app and for the program alike.
pub fn result(outcome: Outcome) -> ToApp {
    let or = |text: String, otherwise: String| if text.is_empty() { otherwise } else { text };
    match outcome {
        Outcome::Done(text) => ToApp::Done { text: or(text, say!("Tamam.", "Done.")) },
        Outcome::Answer(text) => ToApp::Answer { text: or(text, say!("Tamam.", "Done.")) },
        Outcome::Failed(text) => ToApp::Failed { text: or(text, say!("Yapmadım.", "It was not done.")) },
        Outcome::Stopped => ToApp::Failed { text: ENDED_FOR_OWNER.into() },
        Outcome::Needs(gate) => ToApp::Failed { text: say!("Bundan sonrası sende: {}", "Only the owner can go on from here: {}", gate.card.content) },
        // the agent refuses part lines for another program
        Outcome::Parts(_) => ToApp::Failed { text: say!("Bunu tek seferde yapamadım.", "I couldn't do this in one go.") },
    }
}
