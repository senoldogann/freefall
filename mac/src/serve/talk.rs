//! The conversation with whoever thinks: the one that goes on, the next one that is warm already, and the guesses that are put to it
//! before the owner has finished speaking.

use std::collections::VecDeque;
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
use crate::core::words::fold;
use crate::language::Language;
use crate::web::{Ahead, Searcher};

/// After this long a new request starts a new conversation.
const MEMORY: Duration = Duration::from_secs(300);

/// So long what he heard goes along with it, and so much of it, as on the phone (`Turn.lately`).
const TOLD: Duration = Duration::from_secs(1800);
const MOST_TOLD: usize = 6;

/// What nobody called for and is longer than this is mostly a television, and nobody thinks about that before it pauses for good.
const MOST_OVERHEARD: usize = 30;

/// So many searches are begun for one request at most: he may pause, go on and pause again.
const MOST_AHEAD: u8 = 2;

/// Nobody but Claude judges.
pub(super) fn judge(thinker: &Thinker) -> Option<Judge<Brain>> {
    thinker.is_claude().then(|| Judge::new(Brain::start(&thinker.with_claude(consent::JUDGE_MODEL), consent::JUDGE)))
}

/// Something he asked, and what he heard.
struct Exchange {
    words: String,
    answer: String,
    at: Instant,
    /// Whoever thinks now knows of it already.
    is_told: bool,
}

/// What he asked and heard lately, the last at the end. The phone, the internet and a way that is known answer without Claude, a job ends long after
/// Claude has gone, and his next words may be about any of it.
#[derive(Default)]
pub(super) struct Lately {
    exchanges: VecDeque<Exchange>,
    /// Whoever speaks to a locked phone may be somebody else, so nobody hears of it then. Its owner has opened it when it comes back.
    pub(super) is_locked: bool,
}

impl Lately {
    /// `answer`: also why something did not work. "O zaman şöyle dene" is about that.
    pub(super) fn heard(&mut self, words: &str, answer: &str, at: Instant) {
        if words.is_empty() || answer.is_empty() {
            return;
        }
        self.exchanges.push_back(Exchange { words: words.to_owned(), answer: answer.to_owned(), at, is_told: false });
        while self.exchanges.len() > MOST_TOLD {
            self.exchanges.pop_front();
        }
    }

    fn now(&self, now: Instant) -> impl DoubleEndedIterator<Item = &Exchange> {
        self.exchanges.iter().filter(move |said| !self.is_locked && now.saturating_duration_since(said.at) < TOLD)
    }

    fn last(&self, now: Instant) -> Option<(&str, &str)> {
        self.now(now).next_back().map(|said| (said.words.as_str(), said.answer.as_str()))
    }

    /// What whoever thinks now has not heard.
    fn untold(&self, now: Instant) -> Vec<(&str, &str)> {
        self.now(now).filter(|said| !said.is_told).map(|said| (said.words.as_str(), said.answer.as_str())).collect()
    }

    /// Whether whoever thinks knows all of it: he does once he was asked, and whoever takes his place does not.
    pub(super) fn told(&mut self, is_told: bool) {
        for said in &mut self.exchanges {
            said.is_told = is_told;
        }
    }

    pub(super) fn clear(&mut self) { self.exchanges.clear(); }
}

/// Whether it pays to think about these words before he has said that they are all. A single one is hardly ever a request.
fn is_worth_a_guess(words: &str, is_called: bool) -> bool {
    let count = words.split_whitespace().count();
    count > 1 && (is_called || count <= MOST_OVERHEARD)
}

/// The talk so far, and a fresh one that is already warm for the next.
pub(super) struct Conversation {
    pub(super) thinker: Thinker,
    pub(super) current: Brain,
    pub(super) spare: Brain,
    /// Only Claude can search the internet.
    pub(super) searcher: Option<Searcher>,
    pub(super) last_used: Option<Instant>,
    pub(super) lately: Lately,
    /// What is being said now was called for with a phrase, which iOS hears in other talk, too.
    pub(super) by_phrase: bool,
    /// He has called for it at all. Otherwise the microphone was still open after an answer.
    pub(super) is_called: bool,
    /// The apps whose maps the current one has heard.
    pub(super) told: Told,
    /// In which everybody in here was told to answer.
    language: Language,
}

impl Conversation {
    pub(super) fn new(thinker: &Thinker) -> Self {
        let (current, spare) = (Brain::start(thinker, prompt::system()), Brain::start(thinker, prompt::system()));
        Self { thinker: thinker.clone(), current, spare, searcher: Searcher::new(thinker), last_used: None, lately: Lately::default(), by_phrase: false, is_called: true, told: Told::new(), language: Language::now() }
    }

    /// What he heard last, as long as he may still be speaking of it.
    pub(super) fn just_now(&self) -> Option<(&str, &str)> { self.lately.last(Instant::now()) }

    /// What whoever thinks has to be told of the talk so far.
    pub(super) fn said_before(&self) -> String { prompt::before(&self.lately.untold(Instant::now())) }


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
        self.lately.told(false);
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
    /// Whether somebody is to think about these words now. The same ones are not thought about twice.
    pub(super) fn is_to_be_guessed(&self, words: &str, last: Option<&Guess>) -> bool {
        is_worth_a_guess(words, self.talk.is_called) && !last.is_some_and(|last| fold(&last.words) == fold(words))
    }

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
        let doubt = prompt::doubt(self.talk.is_called, self.talk.by_phrase);
        let message = agent::first_message(&words, is_following, catalog, &self.plans, &facts, &(self.talk.said_before() + doubt), &maps, screen.as_ref());
        // the same is chosen again when it is counted whether it helped
        let way = self.way_like(&words, catalog).filter(|_| screen.is_some() && self.talk.is_called).map(|way| prompt::way(&way.pattern, &way.lines)).unwrap_or_default();
        // what others say in the room is not searched for. If he means something out of the talk before, the thought writes a question of its own, and
        // this search was for nothing
        let names: Vec<String> = self.keeper.names(now().date()).into_iter().flat_map(|name| [name.said, name.means]).collect();
        let is_surely = begun < MOST_AHEAD && self.talk.is_called && catalog.mentioned(&words).is_none() && public::surely(&words, &names);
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
            // whoever thinks from now on is told what was talked about
            let lately = std::mem::take(&mut self.talk.lately);
            self.talk = Conversation::new(&thinker);
            self.talk.lately = lately;
            self.talk.lately.told(false);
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

    fn at(minutes: u64) -> Instant { Instant::now() + Duration::from_secs(60 * minutes) }

    #[test]
    fn what_he_asked_and_heard_lately_goes_along_until_whoever_thinks_knows_it() {
        let mut lately = Lately::default();
        lately.heard("en yakın eczane nerede", "Örnek Eczanesi, 300 metre.", at(0));
        lately.heard("aşağı kaydır", "", at(1));
        lately.heard("yediye alarm kur", "Alarm kuruldu: 07.00.", at(2));
        let both = [("en yakın eczane nerede", "Örnek Eczanesi, 300 metre."), ("yediye alarm kur", "Alarm kuruldu: 07.00.")];
        assert_eq!(lately.untold(at(3)), both, "a page that moved is no answer, and takes none away");
        lately.told(true);
        lately.heard("Ada'ya yaz", "Ada'yı bulamadım.", at(4));
        assert_eq!(lately.untold(at(5)), [("Ada'ya yaz", "Ada'yı bulamadım.")]);
        assert_eq!(lately.last(at(5)), Some(("Ada'ya yaz", "Ada'yı bulamadım.")));
        // somebody else thinks from now on
        lately.told(false);
        assert_eq!(lately.untold(at(5)).len(), 3);
    }

    #[test]
    fn a_talk_is_over_after_half_an_hour_and_keeps_six_things() {
        let mut lately = Lately::default();
        for minute in 0..8 {
            lately.heard("saat kaç", &format!("14.{minute:02}"), at(minute * 5));
        }
        assert_eq!(lately.untold(at(36)).first(), Some(&("saat kaç", "14.02")));
        assert_eq!(lately.untold(at(51)).iter().map(|(_, heard)| *heard).collect::<Vec<_>>(), ["14.05", "14.06", "14.07"]);
        assert_eq!(lately.last(at(70)), None);
    }

    #[test]
    fn nobody_thinks_ahead_about_a_television() {
        let speech = "ve ".repeat(MOST_OVERHEARD + 1);
        assert!(is_worth_a_guess("onu sekize al", false) && is_worth_a_guess(&speech, true));
        assert!(!is_worth_a_guess(&speech, false) && !is_worth_a_guess("tamam", true));
    }

    #[test]
    fn nobody_hears_of_it_on_a_locked_phone() {
        let mut lately = Lately::default();
        lately.heard("yarın ne var", "Üçte diş hekimi.", at(0));
        lately.is_locked = true;
        assert!(lately.untold(at(1)).is_empty() && lately.last(at(1)).is_none());
        // he has opened it
        lately.is_locked = false;
        assert_eq!(lately.untold(at(1)).len(), 1);
    }
}
