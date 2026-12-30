//! The conversation with whoever thinks: the one that goes on, the next one that is warm already, and the guesses that are put to it
//! before the owner has finished speaking.

use std::time::{Duration, Instant};

use tracing::info;

use super::{ServeError, Service, now};
use crate::agent;
use crate::brain::{Brain, BrainError, Thinker};
use crate::brains;
use crate::companion::Companion;
use crate::consent::{self, Judge};
use crate::core::atlas::Told;
use crate::core::catalog::Catalog;
use crate::core::prompt;
use crate::core::public;
use crate::core::screen::Screen;
use crate::language::Language;
use crate::web::{Ahead, Searcher};

/// After this long a new request starts a new conversation.
const MEMORY: Duration = Duration::from_secs(300);

/// So long what he heard last goes along with it, as on the phone (`Turn.lately`).
const TOLD: Duration = Duration::from_secs(1800);

/// So many searches are begun for one request at most: he may pause, go on and pause again.
const MOST_AHEAD: u8 = 2;

/// Nobody but Claude judges.
pub(super) fn judge(thinker: &Thinker) -> Option<Judge<Brain>> {
    thinker.is_claude().then(|| Judge::new(Brain::start(&thinker.with_claude(consent::JUDGE_MODEL), consent::JUDGE)))
}

/// The talk so far, and a fresh one that is already warm for the next.
pub(super) struct Conversation {
    pub(super) thinker: Thinker,
    pub(super) current: Brain,
    pub(super) spare: Brain,
    /// Only Claude can search the internet.
    pub(super) searcher: Option<Searcher>,
    pub(super) last_used: Option<Instant>,
    /// What the owner asked last, what he heard, and when. The phone and the internet answer without Claude, and his next words may be about it.
    pub(super) before: Option<(String, String, Instant)>,
    /// What is being said now was called for with a phrase, which iOS hears in other talk, too.
    pub(super) by_phrase: bool,
    /// The apps whose maps the current one has heard.
    pub(super) told: Told,
    /// In which everybody in here was told to answer.
    language: Language,
}

impl Conversation {
    pub(super) fn new(thinker: &Thinker) -> Self {
        let (current, spare) = (Brain::start(thinker, prompt::system()), Brain::start(thinker, prompt::system()));
        Self { thinker: thinker.clone(), current, spare, searcher: Searcher::new(thinker), last_used: None, before: None, by_phrase: false, told: Told::new(), language: Language::now() }
    }

    /// That, as long as he may still be speaking of it.
    pub(super) fn just_now(&self) -> Option<(&str, &str)> {
        self.before.as_ref().filter(|(_, _, at)| at.elapsed() < TOLD).map(|(words, answer, _)| (words.as_str(), answer.as_str()))
    }

    pub(super) fn said_before(&self) -> String {
        prompt::before(self.just_now().as_slice())
    }

    /// Whether the next request belongs to what was just talked about. If not, or if nobody is left who heard it, a new
    /// conversation begins.
    pub(super) fn goes_on(&mut self) -> bool {
        if self.language != Language::now() {
            self.renew();
            return false;
        }
        let is_there = self.current.is_there();
        match self.last_used {
            Some(last) if is_there && last.elapsed() < MEMORY => return true,
            None if is_there => {}
            _ => self.start_over(),
        }
        false
    }

    /// With nobody who was there until now: the owner may have signed in with another account since they were started, or speak another language.
    pub(super) fn renew(&mut self) {
        self.language = Language::now();
        self.spare = Brain::start(&self.thinker, prompt::system());
        self.searcher = Searcher::new(&self.thinker);
        self.start_over();
    }

    pub(super) fn start_over(&mut self) {
        if !self.spare.is_there() {
            self.spare = Brain::start(&self.thinker, prompt::system());
        }
        let allowance = self.current.allowance();
        self.current = std::mem::replace(&mut self.spare, Brain::start(&self.thinker, prompt::system()));
        self.current.keep_allowance(allowance);
        self.last_used = None;
        self.told.clear();
    }
}

/// A question that was put to the model before the owner had finished speaking.
pub(super) struct Guess {
    pub(super) words: String,
    pub(super) screen: Screen,
    pub(super) is_following: bool,
    /// A search begun beside the thought, if the sentence was surely for the web.
    pub(super) search: Option<Ahead>,
    /// How many were begun for this request, dropped ones counted.
    pub(super) searches: u8,
}

impl Service {
    /// The owner paused. If that was all, the answer is on its way before anybody knows; if not, it is thrown away.
    /// Without a screen nobody can enter the phone.
    pub(super) async fn think_ahead(&mut self, words: String, screen: Option<Screen>, last: Option<Guess>, catalog: &Catalog) -> Result<Guess, BrainError> {
        let begun = last.as_ref().map_or(0, |last| last.searches);
        self.forget(last);
        let is_following = self.talk.goes_on();
        let facts = self.keeper.tell(&words, is_following, now().date());
        // without a screen he goes nowhere
        let (maps, told) = screen.as_ref().map(|screen| agent::maps(&words, catalog, self.keeper.maps.now(), &self.talk.told, screen)).unwrap_or_default();
        self.talk.told.extend(told);
        let message = agent::first_message(&words, is_following, catalog, &self.plans, &facts, &(self.talk.said_before() + if self.talk.by_phrase { prompt::BY_PHRASE } else { "" }), &maps, screen.as_ref());
        // the same is chosen again when it is counted whether it helped
        let way = self.way_like(&words, catalog).filter(|_| screen.is_some()).map(|way| prompt::way(&way.pattern, &way.lines)).unwrap_or_default();
        // the app sends what it hears only of a sentence he has called for. While he may still speak of what was before, the thought may add out of that
        let names: Vec<String> = self.keeper.names(now().date()).into_iter().flat_map(|name| [name.said, name.means]).collect();
        let is_surely = begun < MOST_AHEAD && self.talk.just_now().is_none() && catalog.mentioned(&words).is_none() && public::surely(&words, &names);
        let search = self.talk.searcher.as_mut().filter(|_| is_surely).map(|searcher| Ahead::begin(searcher, words.clone()));
        let searches = begun + u8::from(search.is_some());
        self.talk.current.ask(&(message + &way), None).await?;
        info!("thinking ahead");
        Ok(Guess { words, screen: screen.unwrap_or_default(), is_following, search, searches })
    }

    /// A wrong guess must not become part of a new talk. In one that goes on it is just one more thing that was said.
    pub(super) fn forget(&mut self, guess: Option<Guess>) {
        if guess.is_some_and(|guess| !guess.is_following) {
            self.talk.start_over();
        }
    }

    /// Does what the owner wants on the page "Beyin". If somebody else thinks from now on, everything begins anew.
    pub(super) fn choose(&mut self, wish: brains::Wish, guess: &mut Option<Guess>, app: Option<&Companion>) -> Result<(), ServeError> {
        if self.brains.obey(wish)? {
            let thinker = self.brains.thinker();
            guess.take();
            self.talk = Conversation::new(&thinker);
            self.judge = judge(&thinker);
            self.keeper.thinker = thinker;
            self.show_notices(app);
        }
        self.show_brains(app);
        Ok(())
    }
}
