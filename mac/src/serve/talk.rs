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
use crate::core::screen::Screen;
use crate::web::Searcher;

/// After this long a new request starts a new conversation.
const MEMORY: Duration = Duration::from_secs(180);
/// So many letters of an answer are enough to know what "oraya" or "ikincisi" is.
const LONGEST_ANSWER: usize = 600;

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
    /// The apps whose maps the current one has heard.
    pub(super) told: Told,
}

impl Conversation {
    pub(super) fn new(thinker: &Thinker) -> Self {
        Self { thinker: thinker.clone(), current: Brain::start(thinker, &prompt::SYSTEM), spare: Brain::start(thinker, &prompt::SYSTEM), searcher: Searcher::new(thinker), last_used: None, before: None, told: Told::new() }
    }

    /// That, as it is said to him, as long as he may still be speaking of it.
    fn just_now(&self) -> Option<String> {
        let (words, answer, _) = self.before.as_ref().filter(|(_, _, at)| at.elapsed() < MEMORY)?;
        let quoted = |text: &str| format!("\"{}\"", text.replace(['"', '\n'], " ").chars().take(LONGEST_ANSWER).collect::<String>());
        Some(format!("Az önce {} dedin ve şu cevabı aldın: {}. Şimdi söylediğin bununla ilgili olabilir.", quoted(words), quoted(answer)))
    }

    /// Whether the next request belongs to what was just talked about. If not, or if nobody is left who heard it, a new
    /// conversation begins.
    pub(super) fn goes_on(&mut self) -> bool {
        let is_there = self.current.is_there();
        match self.last_used {
            Some(last) if is_there && last.elapsed() < MEMORY => return true,
            None if is_there => {}
            _ => self.start_over(),
        }
        false
    }

    /// With nobody who was there until now: the owner may have signed in with another account since they were started.
    pub(super) fn renew(&mut self) {
        self.spare = Brain::start(&self.thinker, &prompt::SYSTEM);
        self.searcher = Searcher::new(&self.thinker);
        self.start_over();
    }

    pub(super) fn start_over(&mut self) {
        if !self.spare.is_there() {
            self.spare = Brain::start(&self.thinker, &prompt::SYSTEM);
        }
        let allowance = self.current.allowance();
        self.current = std::mem::replace(&mut self.spare, Brain::start(&self.thinker, &prompt::SYSTEM));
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
}

impl Service {
    /// What Claude has to know for this: what is remembered of the owner, and what he has just heard.
    pub(super) fn known_now(&mut self, words: &str, is_following: bool) -> Vec<String> {
        self.keeper.tell(words, is_following, now().date()).into_iter().chain(self.talk.just_now()).collect()
    }

    /// The owner paused. If that was all, the answer is on its way before anybody knows; if not, it is thrown away.
    /// Without a screen nobody can enter the phone.
    pub(super) async fn think_ahead(&mut self, words: String, screen: Option<Screen>, last: Option<Guess>, catalog: &Catalog) -> Result<Guess, BrainError> {
        if let Some(last) = last {
            self.forget(&last);
        }
        let is_following = self.talk.goes_on();
        let facts = self.known_now(&words, is_following);
        // without a screen he goes nowhere
        let (maps, told) = screen.as_ref().map(|screen| agent::maps(&words, catalog, self.keeper.maps.now(), &self.talk.told, screen)).unwrap_or_default();
        self.talk.told.extend(told);
        let message = agent::first_message(&words, is_following, catalog, &self.plans, &facts, &maps, screen.as_ref());
        self.talk.current.ask(&message, None).await?;
        info!("thinking ahead");
        Ok(Guess { words, screen: screen.unwrap_or_default(), is_following })
    }

    /// A wrong guess must not become part of a new talk. In one that goes on it is just one more thing that was said.
    pub(super) fn forget(&mut self, guess: &Guess) {
        if !guess.is_following {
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
