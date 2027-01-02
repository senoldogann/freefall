//! Requests beside the one at hand. The first one goes the way it always went (`work.rs`). What the owner wants while the screen is taken is done beside it, as inside the app of the phone
//! (`here::carry_out`): each has a thread, a mind and a place in the line for the screen of its own. One of them reads and presses; the others think, search the internet or have our app do something.
//!
//! The phone stays in the hands of the service. What a request beside wants of it comes to the loop of the service (`Beside::wants`), which has it done between two things of its own and goes on
//! hearing the app meanwhile. While the service does something on the phone itself it has the screen and the hands like any of them (`Beside::sits_down`). Then the others are told only what is known
//! without asking the phone (`known`).
//!
//! What the app says to a request beside is sorted out where it comes in (`Lanes::hears`), so it is heard at once, whatever the service is at. What such a request tells goes to the app the same way
//! (`Lanes::tells`).
//!
//! Pictures that he has added to a request are looked at while it stands in the line (`Beside::has_it_read`), whichever way it goes after that. Whoever does it has only the words of whoever has looked,
//! as inside the app.
//!
//! Nobody can wait here for somebody who waits for him. A request beside waits for three things. For the screen, and then it has nothing in its hands (`here::turns`). For the service to have
//! something done on the phone, for 20 s at most (`BridgeSender::call`), and the service then waits for nobody but the phone. And for the owner, the internet or whoever thinks, each of which comes to
//! an end by itself. The service waits for none of them: it takes the screen only if it is free, and hears what they want or have left when it gets to it. The lock in here is held for a few lines,
//! never while anybody waits, and no other one is taken inside of it.

use std::collections::{BTreeSet, VecDeque};
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use futures_util::FutureExt;
use futures_util::future::LocalBoxFuture;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::task::AbortHandle;
use tokio::time::Instant;
use tracing::{info, warn};

use crate::afar::AsksLock;
use crate::alone;
use crate::brain::{Brain, Thinker};
use crate::bridge::{BridgeOp, BridgeReply};
use crate::companion::{Attachment, Before, FromApp, Sorts, ToApp};
use crate::consent::Judge;
use crate::core::atlas::Atlas;
use crate::core::catalog::{App, Catalog};
use crate::core::fact::Fact;
use crate::core::guard::Mode;
use crate::core::habit::Habit;
use crate::core::inquiry::Inquiry;
use crate::core::narrate::Doing;
use crate::core::order::{self, Receipt};
use crate::core::prompt;
use crate::core::screen::HOME_SCREEN;
use crate::core::words::fold;
use crate::here::desk::Desk;
use crate::here::turns::{Leaving, Seat, Turns};
use crate::here::{self, Carried, Line, Minds, Planning, Shelf, Wish};
use crate::jobs::Lasting;
use crate::language::{Both, Language, both};
use crate::phone::PhoneError;
use crate::ports::{Device, Mind};
use crate::seal::Seal;
use crate::store::{Layouts, Plans, StoreError};
use crate::web::Web;

/// So many requests are done at once, the one at hand counted.
pub const MOST: usize = 3;
/// Of so many it is known what has come of them. An app whose line broke asks within seconds, or when it is opened the next time.
const MOST_OVER: usize = 10;
/// What was wanted of the phone longer ago than this is not begun any more. Whoever wants it gives up after twice that time (`bridge::LONGEST_CALL`).
const STILL_WANTED: Duration = Duration::from_secs(10);
/// A request that became a job runs agent after agent inside its thread, and in a test build that does not fit into what a thread has by itself.
const STACK: usize = 16 * 1024 * 1024;

const IN_LINE: Both = both("Sıraya aldım, birazdan başlıyorum", "In line, I'll start in a moment");

/// What the owner wants, as `FromApp::Task` has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub id: String,
    pub text: String,
    pub is_called: bool,
    pub by_phrase: bool,
    pub chat: Option<String>,
    pub before: Vec<Before>,
    /// When he said it. It may have stood in a line since, that of the app or the one here.
    pub said: Instant,
    /// What he has added to it. Nobody begins before its pictures were looked at (`Beside::has_it_read`).
    pub attachment: Option<Attachment>,
}

impl Asked {
    /// `None` if the app has said something else.
    pub fn of(message: &FromApp) -> Option<Self> {
        let FromApp::Task { chat, before, id, text, is_called, by_phrase, waited_ms, attachment } = message.clone() else { return None };
        let now = Instant::now();
        Some(Self { id, text, is_called, by_phrase, chat, before, said: now.checked_sub(Duration::from_millis(waited_ms)).unwrap_or(now), attachment })
    }
}

impl From<Asked> for FromApp {
    fn from(Asked { id, text, is_called, by_phrase, chat, before, said, attachment }: Asked) -> Self {
        Self::Task { chat, before, id, text, is_called, by_phrase, waited_ms: u64::try_from(said.elapsed().as_millis()).unwrap_or(u64::MAX), attachment }
    }
}

/// What is known when a request goes beside. What the service learns after that does not change it.
pub struct Stock {
    pub mode: Mode,
    pub catalog: Catalog,
    pub habits: Vec<Habit>,
    pub facts: Vec<Fact>,
    pub ways: Vec<Habit>,
    pub atlas: Atlas,
    /// How often something was forgotten until then (`store::Copies::forgotten`).
    pub forgotten: u64,
}

/// Who thinks for a request beside.
pub struct Thinking<M> {
    /// Makes one for the request, and a fresh one for each part of a job.
    pub mind: Box<dyn FnMut() -> Option<M> + Send>,
    pub judge: Option<Judge<M>>,
    pub listener: Option<M>,
    pub web: Option<Web>,
}

/// Something that a request beside wants of the phone.
#[derive(Debug)]
pub struct Wanted {
    /// The number of the request.
    pub lane: String,
    id: u64,
    pub op: BridgeOp,
    since: Instant,
}

/// What a request beside leaves to the service once it is over.
pub struct Over {
    pub asked: Asked,
    pub carried: Carried,
    /// What the app has said to it and it has not heard any more.
    pub left: Vec<FromApp>,
    /// As in `Stock`.
    pub forgotten: u64,
    pub took: Duration,
}

/// What a request beside does, made where that is done: what it works with cannot go from one thread to another.
pub type Work = Box<dyn FnOnce() -> LocalBoxFuture<'static, ()> + Send>;
/// Has it done. False if it cannot even be begun.
pub type Ground = fn(Work) -> bool;

/// Each has a thread of its own, and waits there for the same timers and programs as the service.
pub fn in_a_thread(work: Work) -> bool {
    let runtime = tokio::runtime::Handle::current();
    let thread = std::thread::Builder::new().name("beside".into()).stack_size(STACK).spawn(move || runtime.block_on(work()));
    thread.inspect_err(|error| warn!(%error, "a request beside has no thread")).is_ok()
}

/// The way from the app to each request beside, and back. It is there longer than any line to the app.
#[derive(Default)]
pub struct Lanes(Mutex<Hall>);

#[derive(Default)]
struct Hall {
    open: Vec<Lane>,
    /// Have come to their end, and the service has not taken over yet what they leave.
    unseen: Vec<Lane>,
    /// What the last ones have come to. An app does not say that it has heard it.
    over: VecDeque<(String, ToApp)>,
    app: Option<Reached>,
}

/// Says something to the app about a request. False if the line is known to have ended.
type Say = Box<dyn Fn(&str, ToApp) -> bool + Send>;

/// The app that came in last.
struct Reached {
    say: Say,
    /// The kinds of orders it carries out.
    orders: Vec<String>,
}

struct Lane {
    id: String,
    words: String,
    /// `None` once nothing can be done for it any more.
    hear: Option<UnboundedSender<FromApp>>,
    /// What it told last of each of these, for an app that asks again.
    job: Option<ToApp>,
    working: Option<ToApp>,
    asked: Option<Inquiry>,
}

impl Lane {
    fn hears(&self, message: FromApp) {
        if let Some(hear) = &self.hear {
            // one that is just ending does not hear it any more
            let _ = hear.send(message);
        }
    }
}

impl Hall {
    fn lane(&mut self, id: &str) -> Option<&mut Lane> {
        self.open.iter_mut().find(|lane| lane.id == id)
    }

    fn say(&self, id: &str, message: ToApp) -> bool {
        self.app.as_ref().is_some_and(|app| (app.say)(id, message))
    }

    /// The app asks for this once more because its line broke, or says that it has this job before it. True if a request beside is or was at it: then the app hears how far it is and what it asks, or what has
    /// come of it.
    fn tells_again(&self, id: &str) -> bool {
        let told: Vec<ToApp> = if let Some(lane) = self.open.iter().find(|lane| lane.id == id) {
            let asked = lane.asked.clone().map(|inquiry| ToApp::Ask { inquiry });
            [lane.job.clone(), lane.working.clone(), asked].into_iter().flatten().collect()
        } else if let Some((_, last)) = self.over.iter().rfind(|(over, _)| over == id) {
            vec![last.clone()]
        } else if let Some(lane) = self.unseen.iter().find(|lane| lane.id == id) {
            // the service has it in a moment, and tells the rest
            lane.job.iter().cloned().collect()
        } else {
            return false;
        };
        for message in told {
            self.say(id, message);
        }
        true
    }

    fn keep(&mut self, id: &str, last: ToApp) {
        self.over.push_back((id.to_owned(), last));
        if self.over.len() > MOST_OVER {
            self.over.pop_front();
        }
    }
}

impl Lanes {
    fn hall(&self) -> MutexGuard<'_, Hall> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes what the app says to a request beside. What is for the service comes back.
    pub fn hears(&self, message: FromApp) -> Option<FromApp> {
        let mut hall = self.hall();
        match &message {
            // it has only the number of the order, and two requests can have given the same one (`jobs::of_this_order`). Whoever does not wait for it passes over it
            FromApp::Did { .. } => {
                hall.open.iter().for_each(|lane| lane.hears(message.clone()));
                Some(message)
            }
            FromApp::Task { id, .. } => if hall.tells_again(id) { None } else { Some(message) },
            FromApp::Say { id, .. } | FromApp::Stop { id } | FromApp::Consent { id: Some(id), .. } => {
                let Some(lane) = hall.lane(id) else { return Some(message) };
                if let FromApp::Consent { about, .. } = &message {
                    lane.asked.take_if(|asked| asked.id() == *about);
                }
                lane.hears(message);
                None
            }
            _ => Some(message),
        }
    }

    pub fn answers(&self, wanted: &Wanted, reply: BridgeReply) {
        if let Some(lane) = self.hall().lane(&wanted.lane) {
            lane.hears(FromApp::BridgeResult { id: wanted.id, reply: Box::new(reply) });
        }
    }

    /// Tells the app what a request beside has to say.
    fn tells(&self, id: &str, message: ToApp) {
        let mut hall = self.hall();
        if let ToApp::Order { id: number, order } = &message {
            let why = match &hall.app {
                Some(app) if !app.orders.iter().any(|kind| kind == order.kind()) => order::OLD_APP,
                _ if hall.say(id, message.clone()) => return,
                _ => order::NO_APP,
            };
            // it was not sent just now. If it was sent before, nobody knows what came of that
            let receipt = Receipt { is_done: false, text: why.into(), prior_unknown: true };
            let number = number.clone();
            if let Some(lane) = hall.lane(id) {
                lane.hears(FromApp::Did { id: number, receipt });
            }
            return;
        }
        if let Some(lane) = hall.lane(id) {
            match &message {
                ToApp::Working { .. } => lane.working = Some(message.clone()),
                ToApp::Job { .. } => lane.job = Some(message.clone()),
                ToApp::Ask { inquiry } => lane.asked = Some(inquiry.clone()),
                ToApp::Expired { about } => drop(lane.asked.take_if(|asked| asked.id() == *about)),
                _ => {}
            }
        }
        hall.say(id, message);
    }

    fn begins(&self, id: &str, words: &str) -> UnboundedReceiver<FromApp> {
        let (hear, incoming) = mpsc::unbounded_channel();
        self.hall().open.push(Lane { id: id.to_owned(), words: words.to_owned(), hear: Some(hear), job: None, working: None, asked: None });
        incoming
    }

    /// From now on what the app says about this number is for the service, but for the question what has come of it.
    fn ends(&self, id: &str, last: Option<ToApp>) {
        let mut hall = self.hall();
        let Some(at) = hall.open.iter().position(|lane| lane.id == id) else { return };
        let lane = hall.open.remove(at);
        if let Some(last) = last {
            hall.keep(id, last);
        }
        hall.unseen.push(lane);
    }

    fn count(&self) -> usize {
        self.hall().open.len()
    }

    fn has_words(&self, words: &str) -> bool {
        let words = fold(words);
        self.hall().open.iter().any(|lane| fold(&lane.words) == words)
    }
}

/// The service has the screen and the hands of the phone for as long as this is there.
pub struct AtHand {
    seat: Seat,
    _leaving: Leaving,
}

impl AtHand {
    /// Leaves the page that is in front to him, for this job.
    pub fn keeps_the_page(&self, job: &str, time: Duration) {
        self.seat.keeps_it(job, time);
    }
}

/// Which way a request goes.
pub enum Course {
    /// The one of the service itself.
    AtHand(AtHand),
    Beside,
    /// Three are under way, or only the service can do it and the screen is taken.
    Later,
}

struct InLine {
    asked: Asked,
    is_for_the_service: bool,
    /// He reads that it waits.
    is_told: bool,
    /// Somebody looks at what he has added to it. Until that is over it cannot begin.
    reading: Option<Reading>,
}

/// Nobody looks any more once this is gone.
struct Reading(AbortHandle);

impl Reading {
    /// Asks whoever thinks, beside whatever else goes on.
    fn begin(asked: &Asked, added: Attachment, thinker: Thinker, tell: UnboundedSender<Read>) -> Self {
        let (id, question, begun) = (asked.id.clone(), prompt::inspection(&asked.text), Instant::now());
        let looks = async move {
            if !added.is_sound() {
                return here::looked_at(Ok(String::new()), String::new());
            }
            here::looked_at(Brain::start(&thinker, prompt::INSPECT).inspect(&question, added.pictures).await, added.text)
        };
        let reading = tokio::spawn(Language::now().during(async move {
            // one that breaks off in the middle ends like any other, or the request would stand in the line for ever
            let read = AssertUnwindSafe(looks).catch_unwind().await.unwrap_or_else(|_| Err(here::BROKE_OFF.into()));
            info!(ms = begun.elapsed().as_millis(), is_read = read.is_ok(), "what he has added was looked at");
            let _ = tell.send((id, read));
        }));
        Self(reading.abort_handle())
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// What the pictures of the request with this number show, together with the rest of what he has added. `Err`: nothing, and this is what he hears.
pub type Read = (String, Result<String, String>);

/// All requests beside, for the service.
pub struct Beside {
    pub lanes: Arc<Lanes>,
    /// Whose turn it is at the screen, the service among them.
    pub turns: Arc<Turns>,
    desk: Arc<Desk>,
    /// Where the plans and the home screens are kept.
    place: (PathBuf, Seal),
    ground: Ground,
    /// So many requests may be open on the line that is there. `None`: the app is one from before, for which the next one ends the one at hand.
    at_once: Option<usize>,
    wanted: UnboundedSender<Wanted>,
    pub wants: UnboundedReceiver<Wanted>,
    /// Was wanted while the phone was at something for another one, and comes next.
    pub postponed: VecDeque<Wanted>,
    over: UnboundedSender<Over>,
    pub overs: UnboundedReceiver<Over>,
    /// Came to their end while the service was at something itself, and nobody has looked at that yet.
    pub ended: VecDeque<Over>,
    line: VecDeque<InLine>,
    read: UnboundedSender<Read>,
    pub reads: UnboundedReceiver<Read>,
    /// When the phone was locked last and could not be opened for one of them.
    pub stayed_shut: Option<Instant>,
    /// The jobs of the service itself that the app has before it, each with its request. Each comes to an end there, also one that ended while the line was gone.
    pub shown: BTreeSet<String>,
}

impl Beside {
    /// With the book that lies on this desk.
    pub fn new(desk: &Arc<Desk>, place: (PathBuf, Seal), ground: Ground) -> Self {
        let start = Instant::now();
        let ((wanted, wants), (over, overs), (read, reads)) = (mpsc::unbounded_channel(), mpsc::unbounded_channel(), mpsc::unbounded_channel());
        Self {
            lanes: Arc::default(), turns: Turns::new(Box::new(move || start.elapsed())), desk: desk.clone(), place, ground, at_once: None,
            wanted, wants, postponed: VecDeque::new(), over, overs, ended: VecDeque::new(), line: VecDeque::new(), read, reads, stayed_shut: None, shown: BTreeSet::new(),
        }
    }

    /// For each line to the app.
    pub fn sorts(&self) -> Sorts {
        let lanes = self.lanes.clone();
        Arc::new(move |message| lanes.hears(message))
    }

    /// An app has come in. From now on it hears what the requests beside tell. `at_once`: so many requests it may have open, if it knows what that is.
    pub fn is_heard_by(&mut self, say: impl Fn(&str, ToApp) -> bool + Send + 'static, orders: Vec<String>, at_once: Option<usize>) {
        self.at_once = at_once;
        self.lanes.hall().app = Some(Reached { say: Box::new(say), orders });
    }

    /// Whether for the app that is there nothing new ends what is under way. It says each time which request or job it means.
    pub fn tells_them_apart(&self) -> bool {
        self.at_once.is_some()
    }

    /// Whether it goes on with one request while it begins another one.
    pub fn goes_on_beside(&self) -> bool {
        self.at_once.is_some_and(|count| count > 1)
    }

    /// Whether nothing is under way, waits for its turn or is still to be taken over.
    pub fn is_empty(&self) -> bool {
        let hall = self.lanes.hall();
        hall.open.is_empty() && hall.unseen.is_empty() && self.line.is_empty()
    }

    /// The service has taken over what this one has left.
    pub fn is_seen_out(&self, id: &str) {
        self.lanes.hall().unseen.retain(|lane| lane.id != id);
    }

    /// `at_hand`: so many things the service is at itself.
    fn has_room(&self, at_hand: usize) -> bool {
        self.lanes.count() + at_hand < self.at_once.unwrap_or(1)
    }

    /// Whether the service may go on with something that was begun before or planned: this job, or none.
    pub fn is_free_for(&self, job: &str) -> bool {
        self.has_room(0) && self.turns.is_free_for(job)
    }

    /// For whatever the service does on the phone itself. `None`: a request beside has the screen or waits for it.
    pub fn sits_down(&self, job: &str) -> Option<AtHand> {
        Self::takes_all(Seat::new(&self.turns, job))
    }

    fn takes_all((seat, leaving): (Seat, Leaving)) -> Option<AtHand> {
        seat.takes_all().then_some(AtHand { seat, _leaving: leaving })
    }

    pub fn course_of(&self, asked: &Asked, is_for_the_service: bool) -> Course {
        if !self.has_room(0) {
            return Course::Later;
        }
        // whether the same words are to do it once more he is asked only beside (`here::may_have_done`)
        if (is_for_the_service || !self.lanes.has_words(&asked.text))
            && let Some(at_hand) = Self::takes_all(Seat::waited(&self.turns, &asked.id, asked.said.elapsed()))
        {
            return Course::AtHand(at_hand);
        }
        if is_for_the_service || !self.goes_on_beside() { Course::Later } else { Course::Beside }
    }

    // The line

    /// It is begun as soon as it can be.
    pub fn lines_up(&mut self, asked: Asked, is_for_the_service: bool) {
        // an app whose line broke asks for it once more. What he has added to it since stands only here
        let asked = self.drops(&asked.id).unwrap_or(asked);
        self.line.push_back(InLine { asked, is_for_the_service, is_told: false, reading: None });
    }

    /// Has somebody look at the pictures that he has added to it, once. It stands in the line meanwhile, where he can add to it and stop it, and begins like any other after that. False: there is nothing
    /// to look at, or not any more.
    pub fn has_it_read(&mut self, asked: &Asked, thinker: &Thinker) -> bool {
        match self.line.iter().find(|waits| waits.asked.id == asked.id) {
            Some(waits) if waits.reading.is_none() => return false,
            // an app whose line broke asks for it once more
            Some(_) => {}
            None => {
                // what is not sound comes to its end there as well
                let Some(added) = asked.attachment.clone().filter(|added| !(added.pictures.is_empty() && added.is_sound())) else { return false };
                let reading = Reading::begin(asked, added, thinker.clone(), self.read.clone());
                self.line.push_back(InLine { asked: asked.clone(), is_for_the_service: false, is_told: false, reading: Some(reading) });
            }
        }
        self.lanes.hall().say(&asked.id, here::looks());
        true
    }

    /// Nobody needs the pictures from now on. What could not be read comes to its end here.
    pub fn has_read(&mut self, (id, read): Read) {
        // he may have stopped it in that moment
        let Some(at) = self.line.iter().position(|waits| waits.asked.id == id && waits.reading.is_some()) else { return };
        match read {
            Ok(text) => {
                let waits = &mut self.line[at];
                (waits.reading, waits.asked.attachment) = (None, Some(Attachment { pictures: Vec::new(), text }));
            }
            Err(text) => {
                self.line.remove(at);
                let last = ToApp::Failed { text };
                self.keeps(&id, last.clone());
                self.lanes.hall().say(&id, last);
            }
        }
    }

    /// He has something more to say about one that waits here, and it is begun with that. False: none with this number does.
    pub fn adds(&mut self, id: &str, words: &str) -> bool {
        let Some(waits) = self.line.iter_mut().find(|waits| waits.asked.id == id) else { return false };
        waits.asked.text.push_str(&format!("\n{words}"));
        self.has_heard(id, 1);
        true
    }

    /// So much of what he has added to this request is known here now.
    pub fn has_heard(&self, id: &str, count: usize) {
        self.lanes.hall().say(id, ToApp::Heard { count });
    }

    /// The first that can begin now, whichever way it goes.
    pub fn comes_up(&mut self) -> Option<Asked> {
        let turns = self.turns.clone();
        self.leaves_the_line(0, |waits| !waits.is_for_the_service || turns.is_free_for(""))
    }

    /// The same while the service is at something itself.
    pub fn comes_up_beside(&mut self) -> Option<Asked> {
        self.leaves_the_line(1, |waits| !waits.is_for_the_service)
    }

    fn leaves_the_line(&mut self, at_hand: usize, can_begin: impl Fn(&InLine) -> bool) -> Option<Asked> {
        if let Some(at) = self.line.iter().position(|waits| waits.reading.is_none() && can_begin(waits)).filter(|_| self.has_room(at_hand)) {
            return self.line.remove(at).map(|waits| waits.asked);
        }
        for waits in self.line.iter_mut().filter(|waits| waits.reading.is_none() && !waits.is_told) {
            info!(is_for_the_service = waits.is_for_the_service, "a request has to wait");
            self.lanes.hall().say(&waits.asked.id, ToApp::Working { text: IN_LINE.into(), doing: Doing::Waiting });
            waits.is_told = true;
        }
        None
    }

    /// It does not wait here any more.
    pub fn drops(&mut self, id: &str) -> Option<Asked> {
        let at = self.line.iter().position(|waits| waits.asked.id == id)?;
        self.line.remove(at).map(|waits| waits.asked)
    }

    /// All that were not begun, for whoever tells him that they will not be.
    pub fn empties_the_line(&mut self) -> Vec<Asked> {
        self.line.drain(..).map(|waits| waits.asked).collect()
    }

    // The requests themselves

    /// Begins it. What it wants and what it leaves comes by itself.
    pub fn begin<M: Mind + Send + 'static>(&mut self, asked: Asked, stock: Stock, thinking: Thinking<M>) {
        let (id, language) = (asked.id.clone(), Language::now());
        let is_begun = match self.papers() {
            Ok((plans, layouts)) => {
                let (lanes, turns, desk, wanted, over) = (self.lanes.clone(), self.turns.clone(), self.desk.clone(), self.wanted.clone(), self.over.clone());
                let incoming = lanes.begins(&asked.id, &asked.text);
                info!(open = lanes.count(), "a request goes beside");
                let lane = Running { asked, stock, thinking, plans, layouts, lanes, turns, desk, wanted, over, incoming };
                (self.ground)(Box::new(move || Box::pin(language.during(lane.run()))))
            }
            Err(error) => {
                warn!(%error, "a request beside is not begun");
                false
            }
        };
        if !is_begun {
            let last = ToApp::Failed { text: here::BROKE_OFF.into() };
            self.lanes.ends(&id, Some(last.clone()));
            self.is_seen_out(&id);
            self.lanes.hall().say(&id, last);
        }
    }

    /// Its own ones, because the service may be changing those that it has in memory.
    fn papers(&self) -> Result<(Plans, Layouts), StoreError> {
        let (folder, seal) = &self.place;
        Ok((Plans::load_from(folder, seal)?.beside_others(&self.desk), Layouts::load_from(folder, seal)?.beside_others(&self.desk)))
    }

    /// As `Hall::tells_again`.
    pub fn tells_again(&self, id: &str) -> bool {
        self.lanes.hall().tells_again(id)
    }

    /// Whether something is known of this number already. The service looks that up, which it can only between two things of its own.
    pub fn is_written_down(&self, id: &str) -> bool {
        self.desk.turn().has(id)
    }

    /// Whether the service has something to go on with.
    pub fn leaves_unfinished(&self) -> bool {
        self.desk.turn().has_unfinished()
    }

    /// Whether this is still to be done. The phone may have been away since, and whoever has given up must not find it done long after.
    pub fn is_awaited(&self, wanted: &Wanted) -> bool {
        wanted.since.elapsed() < STILL_WANTED && self.lanes.hall().lane(&wanted.lane).is_some()
    }

    pub fn answers(&self, wanted: &Wanted, reply: BridgeReply) {
        self.lanes.answers(wanted, reply);
    }

    /// The phone is at something for one of them, and another one wants something. What is known that one hears at once: whoever begins asks whether the phone is locked, and would not even think before
    /// he knows.
    pub fn puts_off(&mut self, other: Wanted, apps: &[App]) {
        match other.op {
            BridgeOp::IsLocked | BridgeOp::Apps => self.answers(&other, known(&other.op, apps)),
            _ => self.postponed.push_back(other),
        }
    }

    /// The service is at something itself, perhaps for minutes, and he may have put the phone away since. Nobody waits here for what the phone says.
    pub fn hears_of_the_lock(&self, wanted: Wanted, asks_lock: &AsksLock) {
        let (lanes, is_locked) = (self.lanes.clone(), asks_lock());
        tokio::spawn(async move {
            let reply = is_locked.await.map_or_else(|error| BridgeReply::Error { text: error.to_string() }, |value| BridgeReply::Bool { value });
            lanes.answers(&wanted, reply);
        });
    }

    /// Whether it has become a job of several parts, or one that waits for him.
    pub fn is_at_a_job(&self, lane: &str) -> bool {
        self.lanes.hall().lane(lane).is_some_and(|lane| lane.job.is_some())
    }

    /// Whether the app is shown a job by one of them. One that is left to the service counts until the service has it: it would say that there is none, and the app would take that for its end.
    pub fn shows_a_job(&self) -> bool {
        let hall = self.lanes.hall();
        hall.open.iter().chain(&hall.unseen).any(|lane| lane.job.is_some())
    }

    /// Nobody has anything done on the phone for this one any more. It comes to an honest end, and what it has written down stays.
    pub fn hangs_up_on(&self, lane: &str) {
        if let Some(lane) = self.lanes.hall().lane(lane) {
            lane.hear = None;
        }
    }

    /// An app that asks for this hears that. The service was at it itself, or this Mac stopped in the middle of it.
    pub fn keeps(&self, id: &str, last: ToApp) {
        self.lanes.hall().keep(id, last);
    }
}

/// A request beside, as it is handed to its thread.
struct Running<M> {
    asked: Asked,
    stock: Stock,
    thinking: Thinking<M>,
    plans: Plans,
    layouts: Layouts,
    lanes: Arc<Lanes>,
    turns: Arc<Turns>,
    desk: Arc<Desk>,
    wanted: UnboundedSender<Wanted>,
    over: UnboundedSender<Over>,
    incoming: UnboundedReceiver<FromApp>,
}

impl<M: Mind> Running<M> {
    async fn run(self) {
        let Self { asked, stock, mut thinking, mut plans, mut layouts, lanes, turns, desk, wanted, over, mut incoming } = self;
        let Stock { mode, catalog, habits, facts, ways, atlas, forgotten } = stock;
        let begun = Instant::now();
        let (clock, id) = (|| begun.elapsed(), asked.id.as_str());
        let tell = |message: ToApp| match message {
            // the service that takes it is there for as long as this program runs
            ToApp::Bridge { id: number, op } => drop(wanted.send(Wanted { lane: id.to_owned(), id: number, op, since: Instant::now() })),
            message => lanes.tells(id, message),
        };
        let mut carried = {
            let (outgoing, mut lines) = mpsc::unbounded_channel();
            let before = asked.before.iter().map(|before| (before.words.clone(), before.answer.clone())).collect();
            let wish = Wish { id, words: &asked.text, is_called: asked.is_called, by_phrase: asked.by_phrase, seen: None, before, chat: asked.chat.as_deref(), is_following: false, answer: None, attachment: asked.attachment.as_ref().map(|added| added.text.as_str()), waited: asked.said.elapsed() };
            let minds = Minds { mind: &mut *thinking.mind, judge: thinking.judge.as_mut(), listener: thinking.listener.as_mut(), web: thinking.web.take(), vault: &[], heard: None };
            let mut page = desk.page(id);
            let work = async {
                let Some(jobs) = &mut page else { return Carried { last: ToApp::Failed { text: here::BROKE_OFF.into() }, finished: None } };
                let planning = Planning { plans: Some(&mut plans), task: None };
                let shelf = Shelf { jobs, lasting: Lasting::OnTheMac, planning, layouts: Some(&mut layouts), habits: &habits, facts: &facts, ways: &ways, atlas: &atlas, memory: None };
                here::carry_out(&wish, mode, &catalog, minds, shelf, Line { incoming: &mut incoming, outgoing: &outgoing, turns: &turns }, &clock).await
            };
            // one that breaks off in the middle ends like any other, or the app would wait for it for ever
            let mut work = Box::pin(AssertUnwindSafe(work).catch_unwind());
            let carried = loop {
                tokio::select! {
                    biased;
                    Some(message) = lines.recv() => tell(message),
                    carried = &mut work => break carried,
                }
            };
            while let Ok(message) = lines.try_recv() {
                tell(message);
            }
            carried.unwrap_or_else(|_| Carried { last: ToApp::Failed { text: here::BROKE_OFF.into() }, finished: None })
            // its jobs are at rest from here on, and the screen is free
        };
        // The service goes on with whatever stands there unfinished, also where nobody could be asked or the phone went away. So that is no end, and he hears of one from the service
        if desk.turn().stands(id) {
            carried.last = ToApp::Rests;
        }
        let last = Some(carried.last.clone()).filter(|last| *last != ToApp::Rests);
        lanes.ends(id, last.clone());
        incoming.close();
        let left = std::iter::from_fn(|| incoming.try_recv().ok()).filter(|message| !matches!(message, FromApp::BridgeResult { .. } | FromApp::Did { .. })).collect();
        // the service has what it leaves before he can ask for anything that rests on it. A job that waits for him is shown by the service from now on
        let _ = over.send(Over { took: begun.elapsed(), carried, left, forgotten, asked: asked.clone() });
        if let Some(last) = last {
            lanes.hall().say(id, last);
        }
    }
}

/// Has the phone do what a request beside wants of it. What `alone::perform` does not do needs nothing but the phone either.
pub async fn lend<D: Device>(phone: &mut D, op: BridgeOp) -> BridgeReply {
    let failed = |error: PhoneError| BridgeReply::Error { text: error.to_string() };
    match op {
        BridgeOp::Picture => phone.picture().await.map_or_else(failed, |jpeg| BridgeReply::Picture { image_b64: base64::engine::general_purpose::STANDARD.encode(jpeg) }),
        BridgeOp::Apps => phone.apps().await.map_or_else(failed, |apps| BridgeReply::Apps { apps }),
        BridgeOp::Hack { deed } => phone.hack(&deed).await.map_or_else(failed, |text| BridgeReply::Told { text }),
        // which app was there before only the app itself asks for
        op => alone::perform(phone, op, HOME_SCREEN).await,
    }
}

/// What is wanted of the phone next. Nothing is lost if somebody stops waiting for it.
pub async fn next_wanted(postponed: &mut VecDeque<Wanted>, wants: &mut UnboundedReceiver<Wanted>) -> Option<Wanted> {
    match postponed.pop_front() {
        Some(wanted) => Some(wanted),
        None => wants.recv().await,
    }
}

/// What a request beside hears while the phone is at something else, if he allows that it is opened for whatever he wants.
pub fn known(op: &BridgeOp, apps: &[App]) -> BridgeReply {
    match op {
        BridgeOp::IsLocked => BridgeReply::Bool { value: false },
        BridgeOp::Apps => BridgeReply::Apps { apps: apps.to_vec() },
        // for everything else it waits until the service is done. This was sent in the moment in which the service began
        _ => BridgeReply::Error { text: "another request is at the phone now".into() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companion::JobLine;
    use crate::store::Passing;

    /// A job stays open while the phone is away, and tries again when it is back. What it wanted before that it has given up, and a press that comes after all would do it twice.
    #[tokio::test(start_paused = true)]
    async fn what_was_wanted_of_a_phone_that_was_away_is_not_done_late() {
        let desk = Arc::new(Desk::default());
        desk.turn().lay_out(Passing::default());
        let beside = Beside::new(&desk, (PathBuf::new(), Seal::new(&[7; 32])), |_| false);
        let _incoming = beside.lanes.begins("job", "iki iş");
        let wanted = |lane: &str| Wanted { lane: lane.into(), id: 1, op: BridgeOp::PressReturn, since: Instant::now() };
        let (press, of_one_that_is_over) = (wanted("job"), wanted("over"));
        assert!(beside.is_awaited(&press) && !beside.is_awaited(&of_one_that_is_over));
        tokio::time::sleep(STILL_WANTED).await;
        assert!(!beside.is_awaited(&press) && beside.is_awaited(&wanted("job")));
    }

    /// Its card stands before him while the service is at something else. Would the service say then that there is no job any more, the app would stop this one.
    #[tokio::test]
    async fn a_job_counts_as_shown_until_the_service_has_taken_it_over() {
        let desk = Arc::new(Desk::default());
        desk.turn().lay_out(Passing::default());
        let beside = Beside::new(&desk, (PathBuf::new(), Seal::new(&[7; 32])), |_| false);
        let _incoming = beside.lanes.begins("pay", "Siparişimi tamamla");
        beside.lanes.tells("pay", ToApp::Job { job: Some(JobLine { id: "pay".into(), request: "Siparişimi tamamla".into(), steps: Vec::new(), progress: None, need: None }) });
        beside.lanes.ends("pay", None);
        assert!(beside.shows_a_job() && !beside.is_empty());
        beside.is_seen_out("pay");
        assert!(!beside.shows_a_job() && beside.is_empty());
    }

    /// Just then the app says that it has it before it. It would take it for over if it heard that nobody knows it.
    #[tokio::test]
    async fn a_job_on_its_way_to_the_service_is_known() {
        let desk = Arc::new(Desk::default());
        desk.turn().lay_out(Passing::default());
        let mut beside = Beside::new(&desk, (PathBuf::new(), Seal::new(&[7; 32])), |_| false);
        let _incoming = ["pay", "done"].map(|id| beside.lanes.begins(id, id));
        let line = ToApp::Job { job: Some(JobLine { id: "pay".into(), request: "pay".into(), steps: Vec::new(), progress: None, need: None }) };
        beside.lanes.tells("pay", line.clone());
        beside.lanes.ends("pay", None);
        let end = ToApp::Done { text: "Bitti.".into() };
        beside.lanes.ends("done", Some(end.clone()));
        let (tell, mut told) = mpsc::unbounded_channel();
        beside.is_heard_by(move |id, message| tell.send((id.to_owned(), message)).is_ok(), Vec::new(), Some(MOST));
        assert!(beside.tells_again("pay") && beside.tells_again("done"));
        assert_eq!(std::iter::from_fn(|| told.try_recv().ok()).collect::<Vec<_>>(), [("pay".to_owned(), line), ("done".to_owned(), end)]);
        beside.is_seen_out("pay");
        assert!(!beside.tells_again("pay"), "from then on the service knows it");
    }

    /// Or the app would wait for it for ever.
    #[tokio::test]
    async fn a_request_without_a_thread_ends_at_once() {
        let desk = Arc::new(Desk::default());
        desk.turn().lay_out(Passing::default());
        let folder = std::env::temp_dir().join(format!("freefall-test-{:016x}", rand::random::<u64>()));
        let mut beside = Beside::new(&desk, (folder, Seal::new(&[7; 32])), |_| false);
        let (tell, mut told) = mpsc::unbounded_channel();
        beside.is_heard_by(move |id, message| tell.send((id.to_owned(), message)).is_ok(), Vec::new(), Some(MOST));
        let asked = Asked { id: "1".into(), text: "Maçı araştır".into(), is_called: true, by_phrase: false, chat: None, before: Vec::new(), said: Instant::now(), attachment: None };
        let stock = Stock { mode: Mode::Ask, catalog: Catalog::default(), habits: Vec::new(), facts: Vec::new(), ways: Vec::new(), atlas: Atlas::default(), forgotten: 0 };
        beside.begin(asked, stock, Thinking::<crate::brain::Brain> { mind: Box::new(|| None), judge: None, listener: None, web: None });
        assert_eq!(told.try_recv().ok(), Some(("1".to_owned(), ToApp::Failed { text: here::BROKE_OFF.into() })));
        assert!(beside.is_empty());
    }
}
