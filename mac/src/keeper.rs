//! Keeps what is known about the owner: hears every conversation and has it looked through once it is over, writes down
//! which apps he uses and what they look like, tells what fits a request, and forgets for good what he wants forgotten.

use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

use jiff::civil::{Date, DateTime};
use tokio::sync::mpsc;
use tracing::{info, warn};

use crate::agent::{Outcome, Report};
use crate::along::{Load, Package};
use crate::brain::Thinker;
use crate::core::atlas::{self, Atlas, Said};
use crate::core::catalog::Catalog;
use crate::core::fact::{self, Fact, Memory, New, Traces};
use crate::core::forget::{self, Command};
use crate::core::habit::{self, Habit};
use crate::core::precedent;
use crate::core::page::{self, Correction, Forgotten, Page, Thing};
use crate::core::usage::{self, Diary, Own};
use crate::front::Shown;
use crate::memory::{self, Lesson, Turn};
use crate::seal::Seal;
use crate::store::{self, Copies, Facts, Habits, Maps, StoreError, Usage};

/// A conversation is over after this long.
const SILENCE: Duration = Duration::from_secs(180);

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("it cannot be written as JSON")]
    Form,
}

/// What somebody found who was sent to look something through.
#[derive(Debug)]
pub enum Found {
    Lesson(Lesson),
    /// Whoever was sent did not come back with anything.
    Nothing,
    /// What a sentence is about that the owner wrote anew.
    Meaning(u32, New),
}

pub struct Keeper {
    facts: Facts,
    usage: Usage,
    /// What lies on the phone of all this.
    pub copies: Copies,
    /// What his apps look like, for whoever has to find a way through them.
    pub maps: Maps,
    /// How long requests of his were done, for whoever thinks about one like it.
    pub ways: Habits,
    /// The apps on the phone at hand, to know what each is called.
    catalog: Catalog,
    /// The conversation at hand. It is never written down.
    talk: Vec<Turn>,
    /// So many of its turns were looked through already.
    looked_through: usize,
    last_turn: Option<Instant>,
    /// The facts the model has heard in this conversation, and the same before the last request.
    told: HashSet<u32>,
    told_before: HashSet<u32>,
    /// What was learned last, in case he says "bunu unut".
    fresh: Vec<u32>,
    /// Old facts already asked for search words in this run, so one without any does not block the rest.
    asked_tried: HashSet<u32>,
    found: (mpsc::UnboundedSender<Found>, mpsc::UnboundedReceiver<Found>),
    own: Own,
    in_front: Vec<String>,
    /// What he did on the page while the phone was busy.
    pub postponed: Vec<Correction>,
    /// Who looks a conversation through.
    pub thinker: Thinker,
    /// What was forgotten and the app has not heard yet, because it was away.
    pub owed: Option<Forgotten>,
}

impl Keeper {
    pub fn load(seal: &Seal, thinker: Thinker) -> Result<Self, StoreError> {
        Self::at(&store::folder(), seal, thinker)
    }

    pub(crate) fn at(folder: &Path, seal: &Seal, thinker: Thinker) -> Result<Self, StoreError> {
        Ok(Self {
            facts: Facts::load_from(folder, seal)?,
            usage: Usage::at(folder, seal)?,
            ways: Habits::ways(folder, seal)?,
            copies: Copies::at(folder, seal)?,
            maps: Maps::load_from(folder, seal)?,
            catalog: Catalog::default(),
            talk: Vec::new(),
            looked_through: 0,
            last_turn: None,
            told: HashSet::new(),
            told_before: HashSet::new(),
            fresh: Vec::new(),
            asked_tried: HashSet::new(),
            found: mpsc::unbounded_channel(),
            own: Own::default(),
            in_front: Vec::new(),
            postponed: Vec::new(),
            thinker,
            owed: None,
        })
    }

    /// Call when the phone is there, with the apps on it.
    pub fn meet(&mut self, catalog: &Catalog) {
        self.catalog = catalog.clone();
    }

    // Telling

    pub fn names(&self, today: Date) -> Vec<fact::Name> {
        fact::names(&self.facts.now().facts, today)
    }

    /// All that is remembered.
    pub fn facts(&self) -> &[Fact] {
        &self.facts.now().facts
    }

    /// What he has told about whoever or whatever he speaks of.
    pub fn about(&self, said: &str, today: Date) -> Vec<Fact> {
        fact::about(&self.facts.now().facts, said, today).into_iter().cloned().collect()
    }

    /// What to tell the model with a request. Within one conversation nothing is told twice.
    pub fn tell(&mut self, request: &str, is_following: bool, today: Date) -> Vec<String> {
        if !is_following {
            self.told.clear();
        }
        self.told_before = self.told.clone();
        let news: Vec<&Fact> = fact::fitting(&self.facts.now().facts, request, today).into_iter().filter(|fact| !self.told.contains(&fact.id)).collect();
        self.told.extend(news.iter().map(|fact| fact.id));
        news.into_iter().map(fact::as_told).collect()
    }

    /// The model was not needed after all, so it has heard nothing.
    pub fn untell(&mut self) {
        self.told = std::mem::take(&mut self.told_before);
    }

    /// All that is known here, for a phone that works alone from now on.
    pub fn pack(&mut self, habits: &Habits, today: Date) -> Result<Load, PackError> {
        let origin = self.copies.hand_over()?;
        let package = Package::new(origin, today, habits.all(), self.facts.now(), self.ways.all(), self.maps.now()).map_err(|_| PackError::Form)?;
        Load::new(&package).map_err(|_| PackError::Form)
    }

    pub fn page(&self, habits: &Habits, today: Date) -> Page {
        page::page(self.facts.now(), habits.all(), self.ways.all(), self.maps.now(), self.usage.now(), &self.catalog, today)
    }

    // Learning

    /// One more request of the conversation. Somebody who wants something remembered or forgotten need not fall silent
    /// first.
    pub fn hear(&mut self, turn: Turn, today: Date) {
        if self.talk.is_empty() {
            self.fresh.clear();
        }
        let is_about_memory = memory::is_telling(&turn.said) || memory::is_forgetting(&turn.said);
        self.talk.push(turn);
        self.last_turn = Some(Instant::now());
        if is_about_memory {
            self.look_through(today);
        }
    }

    /// The requests of the conversation at hand.
    #[cfg(test)]
    pub(crate) fn said(&self) -> Vec<&str> {
        self.talk.iter().map(|turn| turn.said.as_str()).collect()
    }

    fn look_through(&mut self, today: Date) {
        if self.looked_through == self.talk.len() {
            return;
        }
        self.looked_through = self.talk.len();
        let (thinker, talk, tell) = (self.thinker.clone(), self.talk.clone(), self.found.0.clone());
        let said: Vec<&str> = talk.iter().map(|turn| turn.said.as_str()).collect();
        let mut known: Vec<Fact> = fact::fitting(&self.facts.now().facts, &said.join(" "), today).into_iter().cloned().collect();
        let mut bare = known.iter().filter(|fact| fact::needs_asked(fact, today)).count();
        for fact in &self.facts.now().facts {
            if bare >= memory::MOST_BACKFILL {
                break;
            }
            if fact::needs_asked(fact, today) && !self.asked_tried.contains(&fact.id) && !known.iter().any(|seen| seen.id == fact.id) {
                known.push(fact.clone());
                bare += 1;
            }
        }
        for fact in known.iter().filter(|fact| fact::needs_asked(fact, today)).take(memory::MOST_BACKFILL) {
            self.asked_tried.insert(fact.id);
        }
        tokio::spawn(async move {
            match memory::learn(&thinker, &talk, &known.iter().collect::<Vec<_>>(), today).await {
                Ok(lesson) => drop(tell.send(Found::Lesson(lesson))),
                Err(error) => {
                    warn!(%error, "a conversation was not looked through");
                    let _ = tell.send(Found::Nothing);
                }
            }
        });
    }

    /// Comes back whenever something was found. Nobody waits for it.
    pub async fn found(&mut self) -> Option<Found> {
        self.found.1.recv().await
    }

    /// Takes over what was found. Returns what he wanted forgotten in the same breath, if anything.
    pub fn learn(&mut self, found: &Found, habits: &mut Habits, today: Date) -> Result<Option<Forgotten>, StoreError> {
        let lesson = match found {
            Found::Lesson(lesson) => lesson,
            Found::Nothing => {
                // he was told that it is remembered, so it is tried once more when the conversation is over
                self.looked_through = 0;
                self.asked_tried.clear();
                return Ok(None);
            }
            Found::Meaning(id, new) => return self.change(fact::understood(self.facts.now(), *id, new, today), habits, today).map(|()| None),
        };
        info!(new = lesson.new.len(), over = lesson.over.len(), unwanted = lesson.unwanted.len(), asked = lesson.asked.len(), refused = ?lesson.refused, "conversation looked through");
        let taken = lesson_taken(self.facts.now(), &self.fresh, lesson, today);
        if !lesson.unwanted.is_empty() {
            self.copies.owe_joining()?;
        }
        self.fresh.extend(taken.added);
        self.change(taken.memory, habits, today)?;
        Ok(taken.forgotten)
    }

    /// Takes over the memory as it is now. Habits that rest on what is not known any more go with it, and so do those that
    /// do not go by what is new.
    fn change(&mut self, memory: Memory, habits: &mut Habits, today: Date) -> Result<(), StoreError> {
        let Changed { lost, habits: kept, maps } = changed(self.facts.now(), &memory, habits.all(), self.maps.now(), today);
        habits.keep(kept)?;
        self.maps.forget_if_changed(maps)?;
        self.ways.keep(precedent::without(self.ways.all(), &lost))?;
        self.facts.change(memory)
    }

    /// Call every now and then. Ends a conversation that has fallen silent, and counts once a day. Returns whether that
    /// changed what is known.
    pub fn tick(&mut self, habits: &mut Habits, now: DateTime) -> Result<bool, StoreError> {
        let today = now.date();
        // they can be learned again, so nobody has to stop for that
        if let Err(error) = self.maps.write_down() {
            warn!(%error, "what was seen of the apps was not written down");
        }
        if self.last_turn.is_some_and(|last| last.elapsed() > SILENCE) {
            self.look_through(today);
            self.end_talk();
        }
        let last = self.usage.now().counted;
        if last == Some(today) {
            return Ok(false);
        }
        // what held for a while is over, and so is what was done because of it
        let over = fact::traces(&fact::expired(&self.facts.now().facts, last, today));
        habits.keep(habit::untouched(habits.all(), &over))?;
        self.maps.forget_if_changed(unmarked(self.maps.now(), &over, &[]))?;
        self.ways.keep(precedent::recent(&precedent::without(self.ways.all(), &over), today))?;
        self.usage.change(Diary { counted: Some(today), ..usage::tidied(self.usage.now(), today) })?;
        self.recount(today)?;
        Ok(true)
    }

    fn end_talk(&mut self) {
        self.talk.clear();
        self.looked_through = 0;
        self.last_turn = None;
    }

    /// Habits stay: that he used an app less this week says nothing about what he asked for.
    fn recount(&mut self, today: Date) -> Result<(), StoreError> {
        let counts = usage::count(self.usage.now(), today, &|app| self.catalog.name(app).map(str::to_owned));
        self.facts.change(fact::recounted(&fact::tidied(self.facts.now(), today), &counts, today))
    }

    /// A request is over: what it saw of the apps is taken over if it ended well.
    /// It is written down later, when nobody waits for an answer.
    pub fn walked(&mut self, report: &Report, today: Date) {
        self.maps.learn(mapped(self.maps.now(), report, today));
    }

    /// Whatever is known to be his: all that is remembered, and what was said, written and agreed to in this conversation.
    pub fn his(&self) -> Vec<String> {
        let of_turn = |turn: &Turn| [vec![turn.said.clone()], turn.written.clone(), turn.approved.clone()].concat();
        facts_as_his(&self.facts.now().facts).into_iter().chain(self.talk.iter().flat_map(of_turn)).collect()
    }

    // Seeing which apps he uses

    /// The agent worked from then until now. What came to the front meanwhile was not the owner.
    pub fn worked(&mut self, since: Instant) {
        self.own.worked(since, Instant::now());
    }

    pub fn opened(&mut self, app: &str) {
        self.own.opened(app, Instant::now());
    }

    /// What was in front when the phone was asked last, without the parts of iOS that nobody opens.
    pub fn in_front(&self) -> &[String] {
        &self.in_front
    }

    pub fn saw(&mut self, shown: &Shown, now: DateTime) -> Result<(), StoreError> {
        // what is in no catalog is a part of iOS that nobody opens
        let apps: Vec<String> = shown.apps.iter().filter(|app| self.catalog.name(app).is_some()).cloned().collect();
        let app = usage::came_to_front(&self.in_front, &apps).map(str::to_owned);
        self.in_front = apps;
        let Some(app) = app else { return Ok(()) };
        let at = now.saturating_sub(shown.at.elapsed());
        let is_private = usage::is_private(&app, self.catalog.name(&app).unwrap_or_default());
        if self.own.is_own(&app, shown.at) || is_private || fact::is_shunned(self.facts.now(), &app, at.date()) {
            return Ok(());
        }
        self.usage.change(usage::noted(self.usage.now(), &app, at))
    }

    // Forgetting

    /// What the owner wants of the memory with these words, if he speaks of it at all.
    pub fn command(&self, said: &str, today: Date) -> Option<Command> {
        forget::command(said, &self.facts.now().facts, today)
    }

    /// What he told last.
    pub fn fresh(&self) -> Vec<u32> {
        self.facts.now().facts.iter().map(|fact| fact.id).filter(|id| self.fresh.contains(id)).collect()
    }

    /// These facts, without those he has locked.
    pub fn unlocked(&self, ids: &[u32]) -> Vec<Fact> {
        self.facts.now().facts.iter().filter(|fact| ids.contains(&fact.id) && !fact.is_locked).cloned().collect()
    }

    /// Does what he wants on the page. Returns what is forgotten if somebody may have heard of it, which nobody has of
    /// habits and of the apps he uses.
    pub fn correct(&mut self, correction: &Correction, habits: &mut Habits, today: Date) -> Result<Option<Forgotten>, StoreError> {
        if matches!(correction, Correction::Forget { .. }) {
            self.copies.owe_joining()?;
        }
        let thing = match correction {
            Correction::ForgetEverything => return self.forget_everything(habits, today).map(Some),
            Correction::Forget { id } | Correction::Change { id, .. } | Correction::Lock { id, .. } => Thing::read(id),
        };
        match (correction, thing) {
            (Correction::Forget { .. }, Some(Thing::Fact(id))) => self.forget(&[id], habits, today).map(Some),
            (Correction::Forget { .. }, Some(Thing::Habit(pattern))) => {
                habits.forget(&pattern)?;
                Ok(None)
            }
            // whoever thinks may have heard it in this conversation
            (Correction::Forget { .. }, Some(Thing::Way(said))) => {
                self.ways.forget(&said)?;
                self.drop_talk();
                Ok(Some(Forgotten { words: vec![said], is_everything: false }))
            }
            (Correction::Forget { .. }, Some(Thing::Map(app))) => {
                self.maps.forget(atlas::forgotten(self.maps.now(), &app))?;
                Ok(None)
            }
            (Correction::Forget { .. }, Some(Thing::Use(app))) => {
                self.usage.change(usage::without(self.usage.now(), &app))?;
                // it says when he was there last
                self.maps.forget(atlas::forgotten(self.maps.now(), &app))?;
                self.facts.change(fact::shunning(self.facts.now(), &app, today))?;
                self.recount(today)?;
                Ok(None)
            }
            (Correction::Change { text, .. }, Some(Thing::Fact(id))) => self.rewrite(id, text.trim(), habits, today),
            (Correction::Lock { is_locked, .. }, Some(Thing::Fact(id))) => {
                self.facts.change(fact::locked(self.facts.now(), id, *is_locked))?;
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// The owner puts a sentence differently. What may not be kept stays as it was.
    fn rewrite(&mut self, id: u32, text: &str, habits: &mut Habits, today: Date) -> Result<Option<Forgotten>, StoreError> {
        let Some(fact) = self.facts.now().facts.iter().find(|fact| fact.id == id && fact::is_live(fact, today) && fact.text != text) else { return Ok(None) };
        if text.is_empty() || fact::is_secret(text, fact.slot.as_deref()) {
            return Ok(None);
        }
        self.copies.owe_joining()?;
        self.asked_tried.remove(&id);
        self.change(fact::changed(self.facts.now(), id, text, today), habits, today)?;
        // the conversation at hand may still say the old thing
        self.drop_talk();
        self.look_for_meaning(id, text, today);
        Ok(Some(Forgotten::default()))
    }

    /// What a new sentence is about, and whom it means, is found out by the same rules as in a conversation.
    fn look_for_meaning(&self, id: u32, text: &str, today: Date) {
        let (thinker, turn, tell) = (self.thinker.clone(), Turn { said: say!("Bunu hatırla: {text}", "Remember this: {text}"), ..Turn::default() }, self.found.0.clone());
        tokio::spawn(async move {
            match memory::learn(&thinker, &[turn], &[], today).await {
                Ok(lesson) => {
                    if let Some(new) = lesson.new.into_iter().next() {
                        let _ = tell.send(Found::Meaning(id, new));
                    }
                }
                Err(error) => warn!(%error, "a rewritten sentence was not understood"),
            }
        });
    }

    /// Forgets these facts and the conversation at hand.
    pub fn forget(&mut self, ids: &[u32], habits: &mut Habits, today: Date) -> Result<Forgotten, StoreError> {
        self.copies.owe_joining()?;
        let mut forgotten = words_of(&self.facts.now().facts, ids, today);
        if ids.is_empty()
            && let Some(Turn { said, written, .. }) = self.talk.last()
        {
            let texts: Vec<&str> = [said].into_iter().chain(written).map(String::as_str).collect();
            self.maps.forget(atlas::without(self.maps.now(), &Said::new(&texts)))?;
            // nothing was learned from it yet, but the phone has written down what he said, and so has a habit of just that
            forgotten.words.push(said.clone());
            self.ways.forget(said)?;
            if let Some((pattern, _)) = habit::recall(habits.all(), said, &[]).filter(|(pattern, _)| !pattern.contains('*')) {
                let origin = habit::origin(habits.all(), &pattern).to_owned();
                habits.forget(&origin)?;
            }
        }
        self.change(fact::forgotten(self.facts.now(), ids, today), habits, today)?;
        self.drop_talk();
        Ok(forgotten)
    }

    pub fn forget_everything(&mut self, habits: &mut Habits, today: Date) -> Result<Forgotten, StoreError> {
        self.copies.owe_everything()?;
        let ids: Vec<u32> = self.facts.now().facts.iter().map(|fact| fact.id).collect();
        self.facts.change(fact::forgotten(self.facts.now(), &ids, today))?;
        self.usage.change(Diary { counted: Some(today), ..Diary::default() })?;
        self.maps.forget(Atlas::default())?;
        self.ways.keep(Vec::new())?;
        habits.keep(Vec::new())?;
        self.asked_tried.clear();
        self.drop_talk();
        Ok(Forgotten { words: Vec::new(), is_everything: true })
    }

    /// The conversation speaks of what is forgotten, and so may somebody who still looks it through.
    fn drop_talk(&mut self) {
        self.end_talk();
        self.fresh.clear();
        self.told.clear();
        self.told_before.clear();
        self.found = mpsc::unbounded_channel();
    }
}

/// What a changed memory does to habits and maps, the same on the Mac and in the app.
pub struct Changed {
    pub lost: Traces,
    pub habits: Vec<Habit>,
    pub maps: Atlas,
}

/// Habits that rest on what is not known any more go with it, and so do those that do not go by what is new. A page may be
/// called like something that he wants forgotten.
pub fn changed(before: &Memory, after: &Memory, habits: &[Habit], atlas: &Atlas, today: Date) -> Changed {
    let is_new = |fact: &&Fact| fact::is_live(fact, today) && !before.facts.iter().any(|old| old.id == fact.id && old.text == fact.text);
    let lost = fact::lost(before, after, today);
    let left = habit::untouched(habits, &lost);
    let is_gone = |fact: &&Fact| fact::is_live(fact, today) && !after.facts.iter().any(|new| new.id == fact.id && new.text == fact.text && fact::is_live(new, today));
    let texts: Vec<&str> = before.facts.iter().filter(is_gone).flat_map(|fact| [fact.text.as_str(), fact.quote.as_str()]).collect();
    let maps = unmarked(atlas, &lost, &texts);
    let habits = after.facts.iter().filter(is_new).fold(left, |habits, new| habit::up_to_date(&habits, new));
    Changed { lost, habits, maps }
}

/// Takes over the memory in the stores of the app, where only habits, facts and maps are kept.
pub fn change_stores(facts: &mut Facts, habits: &mut Habits, maps: &mut Maps, memory: Memory, today: Date) -> Result<(), StoreError> {
    let Changed { habits: kept, maps: changed_maps, .. } = changed(facts.now(), &memory, habits.all(), maps.now(), today);
    habits.keep(kept)?;
    maps.forget_if_changed(changed_maps)?;
    facts.change(memory)
}

/// By which the traces of these facts are found on the phone.
pub fn words_of(facts: &[Fact], ids: &[u32], today: Date) -> Forgotten {
    let gone = facts.iter().filter(|fact| ids.contains(&fact.id));
    let words = |fact: &Fact| {
        let name = fact.name.clone().map(|name| (name.said, name.means)).unzip();
        // of somebody who is called otherwise now he may still speak
        let said = name.0.filter(|_| fact::is_live(fact, today));
        [said, name.1, Some(fact.quote.clone()), Some(fact.text.clone())].into_iter().flatten()
    };
    Forgotten { words: gone.flat_map(words).filter(|words| !words.is_empty()).collect(), is_everything: false }
}

/// Whatever is known to be his, from the facts alone.
pub fn facts_as_his(facts: &[Fact]) -> Vec<String> {
    let of_fact = |fact: &Fact| [Some(fact.text.clone()), fact.name.as_ref().map(|name| name.said.clone()), fact.name.as_ref().map(|name| name.means.clone())];
    facts.iter().flat_map(of_fact).flatten().collect()
}

/// What a lesson changes in the memory, and what he wanted forgotten in the same breath.
pub struct LessonTaken {
    pub memory: Memory,
    /// The facts that were learned just now, for "bunu unut".
    pub added: Vec<u32>,
    pub forgotten: Option<Forgotten>,
}

pub fn lesson_taken(facts: &Memory, fresh: &[u32], lesson: &Lesson, today: Date) -> LessonTaken {
    let before = facts.last_id;
    let forgotten = (!lesson.unwanted.is_empty()).then(|| words_of(&facts.facts, &lesson.unwanted, today));
    // two may have looked through the same words, each with a sentence of its own for them
    let is_learned = |new: &&New| facts.facts.iter().any(|fact| fresh.contains(&fact.id) && fact::is_one_sentence(&fact.quote, &new.quote));
    let lesson = Lesson { new: lesson.new.iter().filter(|new| !is_learned(new)).cloned().collect(), ..lesson.clone() };
    let memory = memory::after(facts, &lesson, today);
    let added: Vec<u32> = memory.facts.iter().map(|fact| fact.id).filter(|id| *id > before).collect();
    LessonTaken { memory, added, forgotten }
}

/// The maps without what is called like something that is not known any more.
pub(crate) fn unmarked(atlas: &Atlas, traces: &Traces, texts: &[&str]) -> Atlas {
    let words: Vec<&str> = traces.names.iter().chain(&traces.things).map(String::as_str).chain(texts.iter().copied()).collect();
    atlas::without(atlas, &Said::new(&words))
}

/// The maps after a request. One that was stopped or goes on elsewhere says nothing about the apps.
pub fn mapped(atlas: &Atlas, report: &Report, today: Date) -> Atlas {
    match report.outcome {
        Outcome::Done(_) | Outcome::Answer(_) => atlas::learned(atlas, &report.steps, today),
        Outcome::Failed(_) => atlas::doubted(atlas, &report.steps),
        Outcome::Stopped | Outcome::Parts(_) | Outcome::Needs(_) => atlas.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::catalog::App;
    use crate::core::fact::{Name, Source};
    use crate::store::tests::Folder;

    const NOW: DateTime = jiff::civil::datetime(2026, 12, 25, 14, 0, 0, 0);

    struct Home {
        folder: Folder,
        keeper: Keeper,
        habits: Habits,
    }

    fn seal() -> Seal {
        Seal::new(&[7; 32])
    }

    fn home() -> Home {
        let folder = Folder::new();
        let mut keeper = Keeper::at(&folder.0, &seal(), Thinker::plan("")).expect("empty");
        let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
        keeper.meet(&Catalog::new(vec![app("com.spotify.client", "Spotify"), app("net.whatsapp.WhatsApp", "WhatsApp"), app("com.apple.Health", "Health"), app("fi.op.mobiili.universal", "OP")]));
        let habits = Habits::load_from(&folder.0, &seal()).expect("empty");
        Home { folder, keeper, habits }
    }

    /// A sentence, its slot, and whom he means by what.
    type Told = (&'static str, &'static str, Option<(&'static str, &'static str)>);

    fn lesson(news: &[Told]) -> Found {
        let new = |(text, slot, name): &Told| New {
            text: (*text).into(),
            slot: Some((*slot).into()),
            name: name.map(|(said, means)| Name { said: said.into(), means: means.into() }),
            quote: format!("{} dedi", text.to_lowercase()),
            source: Source::Said,
            until: None,
            is_on_purpose: true,
            asked: Vec::new(),
        };
        Found::Lesson(Lesson { new: news.iter().map(new).collect(), ..Lesson::default() })
    }

    const MOTHER: Told = ("Annem dediğin kişi Fatma Hanım.", "mother contact", Some(("annem", "Fatma Hanım")));
    const MUSIC: Told = ("Müzik için Spotify kullanıyorsun.", "music app", None);

    /// Everything on the disk, opened with the key.
    fn on_disk(home: &Home) -> String {
        let mut all = String::new();
        for entry in std::fs::read_dir(&home.folder.0).expect("a folder").flatten() {
            let name = entry.path().file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let bytes = std::fs::read(entry.path()).expect("readable");
            all += &String::from_utf8_lossy(&seal().open(&name, &bytes).expect("sealed with our key"));
        }
        all
    }

    /// What was forgotten here has to go from the phone as well, whenever that is on the line again, and after this Mac was started anew.
    #[test]
    fn what_was_forgotten_here_is_owed_until_the_phone_has_heard_it() {
        let Home { folder, mut keeper, mut habits } = home();
        let today = NOW.date();
        let owed = || {
            let copies = Keeper::at(&folder.0, &seal(), Thinker::plan("")).expect("opened").copies;
            (copies.owes_joining(), copies.owes_everything())
        };
        habits.learn("müzik aç", vec!["open \"Spotify\"".into()], NOW).expect("written");
        let forget = |id: &str| Correction::Forget { id: id.into() };
        // nothing lies there
        keeper.correct(&forget("habit:yok"), &mut habits, today).expect("written");
        assert_eq!(owed(), (false, false));
        // it may have arrived, although nobody heard that
        keeper.pack(&habits, today).expect("packed");
        let before = keeper.copies.forgotten();
        keeper.correct(&forget("habit:müzik aç"), &mut habits, today).expect("written");
        assert_eq!((habits.all().len(), owed(), keeper.copies.forgotten()), (0, (true, false), before + 1));
        keeper.copies.joined().expect("written");
        assert_eq!(owed(), (false, false));
        // a joining does not take away what the phone has learned by itself
        keeper.forget_everything(&mut habits, today).expect("written");
        keeper.copies.joined().expect("written");
        assert_eq!(owed(), (false, true));
        keeper.copies.let_go().expect("written");
        assert_eq!(owed(), (false, false));
        // nothing is left there
        keeper.forget(&[], &mut habits, today).expect("written");
        assert_eq!(owed(), (false, false));
    }

    #[test]
    fn everything_is_owed_also_by_a_mac_that_never_handed_anything_over() {
        let Home { mut keeper, mut habits, .. } = home();
        keeper.forget_everything(&mut habits, NOW.date()).expect("written");
        assert!(keeper.copies.owes_everything());
    }

    #[test]
    fn what_is_deleted_is_gone_from_the_disk_and_from_everybody() {
        let mut home = home();
        home.keeper.learn(&lesson(&[MOTHER, MUSIC]), &mut home.habits, NOW.date()).expect("written");
        home.habits.learn("WhatsApp'tan anneme * yaz", vec!["find \"WhatsApp\" \"Fatma Hanım\"".into()], NOW).expect("written");
        home.habits.learn("WhatsApp'tan *'ye * yaz", vec!["find \"WhatsApp\" \"*1\"".into()], NOW).expect("written");
        assert!(on_disk(&home).contains("Fatma"));
        let forgotten = home.keeper.correct(&Correction::Forget { id: "fact:1".into() }, &mut home.habits, NOW.date()).expect("written").unwrap_or_default();
        assert!(!on_disk(&home).contains("Fatma") && !on_disk(&home).to_lowercase().contains("anne"));
        assert_eq!(home.habits.all().len(), 1);
        // the app clears these words out of what it keeps
        assert_eq!(forgotten.words[..2], ["annem", "Fatma Hanım"]);
        assert!(!home.keeper.tell("anneme yaz", false, NOW.date()).iter().any(|told| told.contains("Fatma")));
        // a new start finds nothing either
        let again = Keeper::at(&home.folder.0, &seal(), Thinker::plan("")).expect("opened");
        assert_eq!(again.facts.now().facts.len(), 1);
        let everything = home.keeper.correct(&Correction::ForgetEverything, &mut home.habits, NOW.date()).expect("written").unwrap_or_default();
        assert!(everything.is_everything && home.habits.all().is_empty() && !on_disk(&home).contains("Spotify"));
    }

    #[test]
    fn the_map_of_an_app_can_be_forgotten_alone_and_goes_with_everything() {
        let mut home = home();
        let walk = |home: &mut Home, outcome: Outcome, app: &str| {
            let steps = atlas::tests::a_way_through(app);
            home.keeper.walked(&Report { outcome, way: Vec::new(), page: String::new(), thoughts: 1, is_out_of_date: false, gap: None, steps, apps: None, sources: Vec::new() }, NOW.date());
            home.keeper.maps.write_down().expect("written");
        };
        let rows = |home: &Home| home.keeper.page(&home.habits, NOW.date()).rows.into_iter().map(|row| (row.id, row.text)).collect::<Vec<_>>();
        walk(&mut home, Outcome::Failed(String::new()), "com.spotify.client");
        walk(&mut home, Outcome::Stopped, "com.spotify.client");
        assert!(rows(&home).is_empty() && home.keeper.maps.now().maps.is_empty(), "only a way that ended well is learned");
        walk(&mut home, Outcome::Done(String::new()), "com.spotify.client");
        walk(&mut home, Outcome::Answer(String::new()), "net.whatsapp.WhatsApp");
        assert_eq!(rows(&home), [("map:net.whatsapp.WhatsApp".into(), "WhatsApp: sayfaları ve düğmeleri".to_owned()), ("map:com.spotify.client".into(), "Spotify: sayfaları ve düğmeleri".to_owned())]);
        // nobody else can read it, and a new start finds it
        assert!(!String::from_utf8_lossy(&std::fs::read(home.folder.0.join("maps.sealed")).expect("there")).contains("spotify"));
        home.keeper = Keeper::at(&home.folder.0, &seal(), Thinker::plan("")).expect("opened");
        assert_eq!(home.keeper.maps.now().maps.len(), 2);
        assert_eq!(home.keeper.correct(&Correction::Forget { id: "map:com.spotify.client".into() }, &mut home.habits, NOW.date()).ok(), Some(None));
        assert!(!on_disk(&home).contains("spotify") && on_disk(&home).contains("whatsapp"));
        home.keeper.correct(&Correction::ForgetEverything, &mut home.habits, NOW.date()).expect("written");
        assert!(!on_disk(&home).contains("whatsapp"));
    }

    #[test]
    fn what_is_forgotten_is_gone_from_the_maps_too() {
        let mut home = home();
        let walk = |home: &mut Home, app: &str| {
            for _ in 0..2 {
                let steps = atlas::tests::a_way_past(app, "Destek grubu");
                home.keeper.walked(&Report { outcome: Outcome::Done(String::new()), way: Vec::new(), page: String::new(), thoughts: 1, is_out_of_date: false, gap: None, steps, apps: None, sources: Vec::new() }, NOW.date());
            }
            home.keeper.maps.write_down().expect("written");
        };
        // what he tells keeps such a name out from then on, but it was there before
        walk(&mut home, "net.whatsapp.WhatsApp");
        home.keeper.learn(&lesson(&[("Takımının sohbeti Destek Grubu.", "takım", None)]), &mut home.habits, NOW.date()).expect("written");
        assert!(home.keeper.his().iter().any(|text| text.contains("Destek Grubu")) && on_disk(&home).to_lowercase().contains("grubu"));
        home.keeper.forget(&[1], &mut home.habits, NOW.date()).expect("written");
        assert!(!on_disk(&home).to_lowercase().contains("grubu") && on_disk(&home).contains("Kamera"), "{}", on_disk(&home));
        // the same if only his last sentence spoke of it
        walk(&mut home, "net.whatsapp.WhatsApp");
        home.keeper.hear(Turn { said: "Destek grubuna yaz".into(), ..Turn::default() }, NOW.date());
        home.keeper.forget(&[], &mut home.habits, NOW.date()).expect("written");
        assert!(!on_disk(&home).to_lowercase().contains("grubu"));
        // an app that goes from the diary leaves no day behind
        walk(&mut home, "com.spotify.client");
        home.keeper.correct(&Correction::Forget { id: "use:com.spotify.client".into() }, &mut home.habits, NOW.date()).expect("written");
        assert!(!home.keeper.maps.now().maps.iter().any(|map| map.app == "com.spotify.client"));
    }

    #[test]
    fn a_lesson_that_is_on_its_way_does_not_bring_back_what_was_forgotten() {
        let mut home = home();
        home.keeper.learn(&lesson(&[MOTHER]), &mut home.habits, NOW.date()).expect("written");
        let late = home.keeper.found.0.clone();
        home.keeper.forget(&[1], &mut home.habits, NOW.date()).expect("written");
        assert!(late.send(lesson(&[MOTHER])).is_err());
    }

    #[tokio::test]
    async fn what_he_has_just_said_can_be_taken_back() {
        let mut home = home();
        home.keeper.hear(Turn { said: "Ayşe'nin hediyesini ara".into(), ..Turn::default() }, NOW.date());
        home.habits.learn("Ayşe'nin hediyesini ara", vec!["find \"Safari\" \"hediye\"".into()], NOW).expect("written");
        home.habits.learn("* ara", vec!["find \"Safari\" \"*1\"".into()], NOW).expect("written");
        let forgotten = home.keeper.forget(&home.keeper.fresh(), &mut home.habits, NOW.date()).expect("written");
        assert_eq!(forgotten.words, ["Ayşe'nin hediyesini ara"]);
        // a habit of just these words goes with them, one for everything stays
        assert_eq!(home.habits.all().iter().map(|habit| habit.pattern.as_str()).collect::<Vec<_>>(), ["* ara"]);
        // and what was learned from this conversation, but nothing from before
        home.keeper.learn(&lesson(&[MUSIC]), &mut home.habits, NOW.date()).expect("written");
        home.keeper.hear(Turn { said: "annem kim".into(), ..Turn::default() }, NOW.date());
        home.keeper.learn(&lesson(&[MOTHER]), &mut home.habits, NOW.date()).expect("written");
        assert_eq!(home.keeper.fresh(), [2]);
    }

    #[test]
    fn words_that_were_looked_through_twice_are_learned_once() {
        let mut home = home();
        home.keeper.learn(&lesson(&[MOTHER]), &mut home.habits, NOW.date()).expect("written");
        let Found::Lesson(mut again) = lesson(&[MOTHER, MUSIC]) else { return };
        again.new[0] = New { text: "Annen rehberde Fatma Hanım diye kayıtlı.".into(), slot: Some("mom".into()), ..again.new[0].clone() };
        home.keeper.learn(&Found::Lesson(again), &mut home.habits, NOW.date()).expect("written");
        assert_eq!(home.keeper.facts.now().facts.iter().map(|fact| fact.text.as_str()).collect::<Vec<_>>(), [MOTHER.0, MUSIC.0]);
    }

    #[tokio::test]
    async fn a_way_goes_with_what_it_knows_of_and_with_his_word() {
        let mut home = home();
        let keep = |home: &mut Home| {
            for (said, line) in [("Foodora'dan sütlü kahve söyle", "tap \"Kahve\""), ("Foodora'dan anneme çiçek söyle", "type \"Alıcı\" \"Fatma\""), ("Foodora'dan üç su söyle", "tap \"Su\"")] {
                home.keeper.ways.learn(said, vec!["open \"Foodora\"".into(), line.into()], NOW).expect("written");
            }
        };
        keep(&mut home);
        home.keeper.learn(&lesson(&[MOTHER, ("Kahveyi sütlü içiyorsun.", "coffee", None)]), &mut home.habits, NOW.date()).expect("written");
        keep(&mut home);
        assert!(on_disk(&home).contains("çiçek"));
        home.keeper.forget(&[1, 2], &mut home.habits, NOW.date()).expect("written");
        assert!(!on_disk(&home).contains("çiçek") && !on_disk(&home).contains("sütlü"), "{}", on_disk(&home));
        assert_eq!(home.keeper.ways.all().len(), 1);
        // on the page, where he sees all of it
        let row = home.keeper.page(&home.habits, NOW.date()).rows.into_iter().find(|row| row.id.starts_with("way:")).expect("a row");
        assert!(row.text == "Foodora'dan üç su söyle" && row.reason.contains("Foodora › Su"), "{row:?}");
        let forgotten = home.keeper.correct(&Correction::Forget { id: row.id }, &mut home.habits, NOW.date()).expect("written").unwrap_or_default();
        assert_eq!(forgotten.words, ["Foodora'dan üç su söyle"]);
        assert!(!on_disk(&home).contains("üç su"));
        // "bunu unut", and everything
        keep(&mut home);
        home.keeper.hear(Turn { said: "Foodora'dan üç su söyle".into(), ..Turn::default() }, NOW.date());
        home.keeper.forget(&[], &mut home.habits, NOW.date()).expect("written");
        assert!(!on_disk(&home).contains("üç su") && on_disk(&home).contains("çiçek"));
        home.keeper.correct(&Correction::ForgetEverything, &mut home.habits, NOW.date()).expect("written");
        assert!(!on_disk(&home).contains("Foodora"));
        assert!(Keeper::at(&home.folder.0, &seal(), Thinker::plan("")).expect("opened").ways.all().is_empty());
    }

    #[test]
    fn a_wish_that_is_forgotten_does_not_live_on_in_a_habit() {
        let mut home = home();
        home.keeper.learn(&lesson(&[("Kahveyi sütlü içiyorsun.", "coffee", None)]), &mut home.habits, NOW.date()).expect("written");
        home.habits.learn("bana kahve söyle", vec!["open \"Foodora\"".into(), "tap \"Sütlü\"".into()], NOW).expect("written");
        home.habits.learn("Foodora'yı göster", vec!["open \"Foodora\"".into()], NOW).expect("written");
        home.keeper.forget(&[1], &mut home.habits, NOW.date()).expect("written");
        assert_eq!(home.habits.all().len(), 1);
    }

    #[test]
    fn what_held_for_a_while_takes_its_habits_along() {
        let mut home = home();
        let Found::Lesson(mut week) = lesson(&[("Bu hafta Helsinki'desin.", "current place", None)]) else { return };
        week.new[0].until = Some(jiff::civil::date(2026, 12, 27));
        home.keeper.learn(&Found::Lesson(week), &mut home.habits, NOW.date()).expect("written");
        home.habits.learn("en yakın kafeyi göster", vec!["find \"Harita\" \"Helsinki kafe\"".into()], NOW).expect("written");
        for (days, left) in [(0, 1), (2, 1), (3, 0)] {
            home.keeper.tick(&mut home.habits, NOW.saturating_add(jiff::Span::new().days(days))).expect("written");
            assert_eq!(home.habits.all().len(), left, "after {days} days");
        }
        // that is over once and for all
        home.habits.learn("en yakın kafeyi göster", vec!["find \"Harita\" \"Helsinki kafe\"".into()], NOW).expect("written");
        home.keeper.tick(&mut home.habits, NOW.saturating_add(jiff::Span::new().days(4))).expect("written");
        assert_eq!(home.habits.all().len(), 1);
    }

    #[test]
    fn a_conversation_is_told_everything_once() {
        let mut home = home();
        home.keeper.learn(&lesson(&[MOTHER, MUSIC, ("Kahveyi sütlü içiyorsun.", "coffee", None)]), &mut home.habits, NOW.date()).expect("written");
        assert_eq!(home.keeper.tell("müzik aç", false, NOW.date()).len(), 2);
        assert_eq!(home.keeper.tell("bana kahve söyle", true, NOW.date()), ["Kahveyi sütlü içiyorsun."]);
        assert!(home.keeper.tell("kahve söyle", true, NOW.date()).is_empty());
        assert_eq!(home.keeper.tell("kahve söyle", false, NOW.date()).len(), 3);
        // a habit did it, so the model has heard nothing
        home.keeper.untell();
        assert_eq!(home.keeper.tell("kahve söyle", true, NOW.date()).len(), 3);
    }

    /// What is sent off to think about the new sentence is never asked here, so no Claude is started.
    #[tokio::test]
    async fn he_corrects_what_is_wrong() {
        let mut home = home();
        home.keeper.learn(&lesson(&[MUSIC]), &mut home.habits, NOW.date()).expect("written");
        home.habits.learn("müzik aç", vec!["open \"Spotify\"".into()], NOW).expect("written");
        let mut correct = |correction: Correction| home.keeper.correct(&correction, &mut home.habits, NOW.date()).expect("written");
        let change = |text: &str| Correction::Change { id: "fact:1".into(), text: text.into() };
        assert_eq!(correct(change("  ")), None);
        assert_eq!(correct(change("Kart numaran 4242 4242 4242 4242.")), None);
        assert!(correct(change("Müzik için Deezer kullanıyorsun.")).is_some());
        assert_eq!(correct(Correction::Lock { id: "fact:1".into(), is_locked: true }), None);
        assert_eq!(correct(Correction::Forget { id: "nothing:1".into() }), None);
        let page = home.keeper.page(&home.habits, NOW.date());
        assert_eq!((page.rows.len(), page.rows[0].text.as_str(), page.rows[0].is_locked), (1, "Müzik için Deezer kullanıyorsun.", Some(true)), "the habit that opened Spotify is gone, too");
        assert!(home.keeper.unlocked(&[1]).is_empty());
    }

    #[test]
    fn only_his_own_and_only_harmless_use_is_written_down() {
        let mut home = home();
        let start = Instant::now();
        let see = |keeper: &mut Keeper, apps: &[&str]| keeper.saw(&Shown { at: Instant::now(), apps: apps.iter().map(|app| (*app).to_owned()).collect() }, NOW).expect("written");
        see(&mut home.keeper, &["com.apple.springboard", "com.spotify.client", "com.apple.InputUI"]);
        see(&mut home.keeper, &["com.apple.Health"]);
        see(&mut home.keeper, &["fi.op.mobiili.universal"]);
        assert_eq!(home.keeper.usage.now().uses.iter().map(|used| used.app.as_str()).collect::<Vec<_>>(), ["com.spotify.client"]);
        // the agent opened this one
        home.keeper.worked(start);
        see(&mut home.keeper, &["net.whatsapp.WhatsApp"]);
        assert_eq!(home.keeper.usage.now().uses.len(), 1);
        // an app he does not want counted stays out of it
        let id = home.keeper.page(&home.habits, NOW.date()).rows[0].id.clone();
        home.keeper.correct(&Correction::Forget { id }, &mut home.habits, NOW.date()).expect("written");
        home.keeper.own = Own::default();
        see(&mut home.keeper, &["com.spotify.client"]);
        assert!(home.keeper.usage.now().uses.is_empty() && !on_disk(&home).contains("spotify"));
    }

    #[test]
    fn it_is_counted_once_a_day() {
        let mut home = home();
        for day in 18..=22 {
            for hour in [8, 13, 20] {
                let at = jiff::civil::datetime(2026, 12, day, hour, 0, 0, 0);
                home.keeper.usage.change(usage::noted(home.keeper.usage.now(), "com.spotify.client", at)).expect("written");
            }
        }
        assert_eq!(home.keeper.tick(&mut home.habits, NOW).ok(), Some(true));
        assert_eq!(home.keeper.tick(&mut home.habits, NOW).ok(), Some(false));
        let texts: Vec<String> = home.keeper.page(&home.habits, NOW.date()).rows.into_iter().map(|row| row.text).collect();
        assert_eq!(texts, ["Müzik için çoğunlukla Spotify açıyorsun.", "Spotify"]);
        // a guess names nobody, so no habit and no message rests on it
        assert!(home.keeper.names(NOW.date()).is_empty());
        // nor does it take a habit along when he uses the app less
        home.habits.learn("müzik aç", vec!["open \"Spotify\"".into()], NOW).expect("written");
        assert_eq!(home.keeper.tick(&mut home.habits, NOW.saturating_add(jiff::Span::new().days(20))).ok(), Some(true));
        assert!(home.keeper.facts.now().facts.is_empty() && home.habits.all().len() == 1);
    }

    #[test]
    fn asked_words_find_a_fact_stay_private_and_go_when_it_is_forgotten() {
        let mut home = home();
        let coffee = New {
            text: "Kahveyi sütlü içiyorsun.".into(),
            slot: Some("coffee".into()),
            name: None,
            quote: "kahveyi sütlü içiyorum".into(),
            source: Source::Said,
            until: None,
            is_on_purpose: true,
            asked: vec!["latte".into(), "espresso".into(), "kafe".into()],
        };
        home.keeper.learn(&Found::Lesson(Lesson { new: vec![coffee], ..Lesson::default() }), &mut home.habits, NOW.date()).expect("written");
        // found by an asked word, yet the asked words are never told, never shown on the page, and never counted as his words
        assert_eq!(home.keeper.tell("bir latte söyle", false, NOW.date()), ["Kahveyi sütlü içiyorsun."]);
        let page = serde_json::to_string(&home.keeper.page(&home.habits, NOW.date())).expect("written");
        assert!(!page.contains("latte") && !page.contains("espresso"), "{page}");
        assert!(!home.keeper.his().iter().any(|text| text.contains("latte")));
        // forgetting removes its asked words from disk as well
        assert!(on_disk(&home).contains("latte"));
        let forgotten = home.keeper.correct(&Correction::Forget { id: "fact:1".into() }, &mut home.habits, NOW.date()).expect("written").unwrap_or_default();
        assert!(!on_disk(&home).contains("latte") && !on_disk(&home).contains("espresso"));
        assert!(!forgotten.words.iter().any(|word| word == "latte"));
    }
}
