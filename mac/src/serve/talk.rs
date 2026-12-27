//! The conversation with whoever thinks: the one that goes on, the next one that is warm already, and the guesses that are put to it
//! before the owner has finished speaking.

use std::time::{Duration, Instant};

use tracing::{info, warn};

use super::{ServeError, Service, now};
use crate::agent;
use crate::brain::{Brain, Thinker};
use crate::brains;
use crate::companion::Companion;
use crate::consent::{self, Judge};
use crate::core::atlas::Told;
use crate::core::catalog::Catalog;
use crate::core::prompt;
use crate::core::public;
use crate::core::screen::Screen;
use crate::core::words::fold;
use crate::web::{Ahead, Searcher};

/// After this long a new request starts a new conversation.
const MEMORY: Duration = Duration::from_secs(180);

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
    /// The apps whose maps the current one has heard.
    pub(super) told: Told,
}

impl Conversation {
    pub(super) fn new(thinker: &Thinker) -> Self {
        Self { thinker: thinker.clone(), current: Brain::start(thinker, &prompt::SYSTEM), spare: Brain::start(thinker, &prompt::SYSTEM), searcher: Searcher::new(thinker), last_used: None, before: None, told: Told::new() }
    }

    /// That, as long as he may still be speaking of it.
    pub(super) fn just_now(&self) -> Option<(&str, &str)> {
        self.before.as_ref().filter(|(_, _, at)| at.elapsed() < MEMORY).map(|(words, answer, _)| (words.as_str(), answer.as_str()))
    }

    pub(super) fn said_before(&self) -> String {
        self.just_now().map(|(words, answer)| prompt::before(words, answer)).unwrap_or_default()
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
    /// `None`: it was about the wrong page, and what was searched for is all that is left.
    pub(super) thought: Option<Thought>,
    /// A search begun beside the thought, if the sentence was surely for the web.
    pub(super) search: Option<Ahead>,
    /// How many were begun for this request, dropped ones counted.
    pub(super) searches: u8,
}

/// Whether a pause after these words is worth a look at the page: a single word may be the beginning of anything, and what was asked already is
/// not asked again.
pub(super) fn may_be_all(words: &str, last: Option<&Guess>) -> bool {
    words.split_whitespace().count() >= 2 && last.is_none_or(|last| last.thought.is_none() || fold(&last.words) != fold(words))
}

/// The page that was thought about, and whether that went on with the talk from before.
pub(super) struct Thought {
    pub(super) screen: Screen,
    pub(super) is_following: bool,
}

impl Guess {
    /// Another page is in front than the one that was thought about. A search has nothing to do with the page and goes on.
    pub(super) fn without_thought(self) -> Option<Self> {
        (self.searches > 0).then_some(Self { thought: None, ..self })
    }

    /// How many searches were begun, and the one for these words. Any other ends here.
    pub(super) fn search_for(self, words: &str) -> (u8, Option<Ahead>) {
        (self.searches, self.search.filter(|ahead| fold(&ahead.words) == fold(words)))
    }
}

impl Service {
    /// The owner paused. If that was all, the answer is on its way before anybody knows; if not, it is thrown away.
    /// Without a screen nobody can enter the phone.
    pub(super) async fn think_ahead(&mut self, words: String, screen: Option<Screen>, last: Option<Guess>, catalog: &Catalog) -> Option<Guess> {
        if let Some(last) = &last {
            self.forget(last);
        }
        let (begun, running) = last.map_or((0, None), |last| last.search_for(&words));
        let is_following = self.talk.goes_on();
        let facts = self.keeper.tell(&words, is_following, now().date());
        // without a screen he goes nowhere
        let (maps, told) = screen.as_ref().map(|screen| agent::maps(&words, catalog, self.keeper.maps.now(), &self.talk.told, screen)).unwrap_or_default();
        self.talk.told.extend(told);
        let message = agent::first_message(&words, is_following, catalog, &self.plans, &facts, &self.talk.said_before(), &maps, screen.as_ref());
        // the app sends what it hears only of a sentence he has called for. While he may still speak of what was before, the thought may add out of that
        let names: Vec<String> = self.keeper.names(now().date()).into_iter().flat_map(|name| [name.said, name.means]).collect();
        let is_surely = running.is_none() && begun < MOST_AHEAD && self.talk.just_now().is_none() && catalog.mentioned(&words).is_none() && public::surely(&words, &names);
        let new = self.talk.searcher.as_mut().filter(|_| is_surely).map(|searcher| Ahead::begin(searcher, words.clone()));
        let searches = begun + u8::from(new.is_some());
        let search = running.or(new);
        if let Err(error) = self.talk.current.ask(&message, None).await {
            // it was only a guess: the sentence itself gets a fresh conversation
            warn!(%error, "thinking ahead failed");
            self.talk.start_over();
            return None;
        }
        info!("thinking ahead");
        Some(Guess { words, thought: Some(Thought { screen: screen.unwrap_or_default(), is_following }), search, searches })
    }

    /// A wrong guess must not become part of a new talk. In one that goes on it is just one more thing that was said.
    pub(super) fn forget(&mut self, guess: &Guess) {
        if guess.thought.as_ref().is_some_and(|thought| !thought.is_following) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_counts_after_two_words_that_nobody_was_asked_about() {
        assert!(may_be_all("Devam'a bas", None));
        assert!(!may_be_all("Devam", None), "he may go on with \"eden siparişi göster\"");
        let last = Guess { words: "Devam'a bas".into(), thought: Some(Thought { screen: Screen::default(), is_following: false }), search: None, searches: 0 };
        assert!(!may_be_all("devam'a bas", Some(&last)));
        assert!(may_be_all("Devam'a bas sonra geri dön", Some(&last)), "more came after the pause");
    }
}
