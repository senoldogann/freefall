//! What a Mac has learned joined with what the phone knows already, for a phone that works without a Mac from now on.
//!
//! Both sides may have learned, changed and forgotten since they were joined last. What is missing on one of them was forgotten there if the Mac had it that
//! time, and otherwise never known there; to tell these two apart the phone keeps prints of what the Mac had (`Before`). Without the key nobody can try out
//! which short sentence belongs to one.

use std::collections::BTreeSet;

use jiff::ToSpan;
use jiff::civil::Date;
use hmac::{Hmac, Mac};
use sha2::Sha256;

use super::atlas::{self, Atlas, Map};
use super::fact::{self, Fact, Gone, Memory, Source};
use super::habit::{self, Habit, Word};
use super::words::fold;

/// Of everything of one kind, such as all habits.
pub type Prints = BTreeSet<String>;

/// What prints are made with.
#[derive(Clone)]
pub struct Ink([u8; 32]);

impl Ink {
    pub fn new(key: [u8; 32]) -> Self {
        Self(key)
    }

    fn print(&self, parts: &[&str]) -> String {
        let mut code = Hmac::<Sha256>::new_from_slice(&self.0).expect("any length will do");
        for part in parts {
            // the lengths keep "ab" and "c" apart from "a" and "bc"
            code.update(format!("{}:{part}", part.len()).as_bytes());
        }
        code.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// When it was used says nothing about whether he still wants it.
    fn of_habit(&self, habit: &Habit) -> String {
        self.print(&["habit", habit.pattern.as_str()].into_iter().chain(habit.lines.iter().map(String::as_str)).collect::<Vec<_>>())
    }

    fn of_fact(&self, fact: &Fact) -> String {
        self.print(&["fact", &fold(&fact.text), &fact.until.map(|day| day.to_string()).unwrap_or_default()])
    }

    fn of_map(&self, map: &Map) -> String {
        self.print(&["map", &map.app])
    }

    pub fn of_habits(&self, habits: &[Habit]) -> Prints {
        habits.iter().map(|habit| self.of_habit(habit)).collect()
    }

    pub fn of_facts(&self, memory: &Memory, today: Date) -> Prints {
        memory.facts.iter().filter(|fact| fact::is_live(fact, today)).map(|fact| self.of_fact(fact)).collect()
    }

    pub fn of_maps(&self, atlas: &Atlas) -> Prints {
        atlas.maps.iter().map(|map| self.of_map(map)).collect()
    }
}

/// What the Mac had of one kind when both were joined last.
pub struct Before<'a> {
    pub ink: &'a Ink,
    pub prints: &'a Prints,
}

impl Before<'_> {
    fn had_habit(&self, habit: &Habit) -> bool {
        self.prints.contains(&self.ink.of_habit(habit))
    }

    fn had_fact(&self, fact: &Fact) -> bool {
        self.prints.contains(&self.ink.of_fact(fact))
    }

    fn had_map(&self, map: &Map) -> bool {
        self.prints.contains(&self.ink.of_map(map))
    }
}

// Habits

/// One that is learned from his own words, with the other ways of saying it.
struct Family<'a> {
    origin: &'a Habit,
    words: Vec<Word>,
    others: Vec<&'a Habit>,
}

fn families(habits: &[Habit]) -> Vec<Family<'_>> {
    let others = |origin: &Habit| habits.iter().filter(|habit| habit.of.as_ref() == Some(&origin.pattern)).collect();
    habits.iter().filter(|habit| habit.of.is_none()).map(|origin| Family { origin, words: habit::wanted(&origin.pattern), others: others(origin) }).collect()
}

/// The habits of one side without those that were forgotten on the other.
fn wanted_still(habits: &[Habit], other_side: &[Habit], before: &Before<'_>) -> Vec<Habit> {
    let known: Vec<Vec<Word>> = other_side.iter().map(|habit| habit::wanted(&habit.pattern)).collect();
    let is_there = |habit: &Habit| {
        let words = habit::wanted(&habit.pattern);
        known.iter().any(|other| habit::are_same(&words, other))
    };
    habit::whole(habits.iter().filter(|habit| !before.had_habit(habit) || is_there(habit)).cloned().collect())
}

/// Of two for the same request the one that was changed since, and if that says nothing, the one that was used later.
fn later<'a>(own: Family<'a>, new: Family<'a>, before: &Before<'_>) -> Family<'a> {
    match (before.had_habit(own.origin), before.had_habit(new.origin)) {
        (true, false) => new,
        (false, true) => own,
        _ if new.origin.last > own.origin.last => new,
        _ => own,
    }
}

pub fn habits(own: &[Habit], new: &[Habit], before: &Before<'_>) -> Vec<Habit> {
    let (own, new) = (wanted_still(own, new, before), wanted_still(new, own, before));
    let mut coming = families(&new);
    let mut joined: Vec<Family<'_>> = Vec::new();
    for family in families(&own) {
        let same = coming.iter().position(|other| habit::are_same(&other.words, &family.words)).map(|at| coming.remove(at));
        joined.push(match same {
            Some(other) => later(family, other, before),
            None => family,
        });
    }
    joined.extend(coming);
    joined.sort_by_key(|family| std::cmp::Reverse(family.origin.last));
    joined.truncate(habit::MOST_HABITS);
    // another way of saying one thing must not become a second meaning of the other
    let mut said: Vec<Vec<Word>> = joined.iter().map(|family| family.words.clone()).collect();
    let mut others = Vec::new();
    for habit in joined.iter().flat_map(|family| &family.others) {
        let words = habit::wanted(&habit.pattern);
        if !said.iter().any(|known| habit::are_same(known, &words)) {
            said.push(words);
            others.push((*habit).clone());
        }
    }
    joined.iter().map(|family| family.origin.clone()).chain(others).collect()
}

// Facts

fn is_one(a: &Fact, b: &Fact) -> bool {
    fold(&a.text) == fold(&b.text) && a.until == b.until
}

/// What he has fixed counts more than what he said, that more than a guess, and what is newer more than what is older.
fn weight(fact: &Fact) -> (bool, u8, Date) {
    (fact.is_locked, fact.source.weight(), fact.since)
}

/// Whether this was forgotten in that memory after it was learned.
fn is_gone(fact: &Fact, memory: &Memory) -> bool {
    let marks = fact::marks(fact.slot.as_deref(), fact.name.as_ref(), &fact.text);
    let day = |gone: &Gone| gone.until.saturating_sub(fact::DAYS_TO_GO.days());
    memory.gone.iter().any(|gone| marks.contains(&gone.mark) && fact.since <= day(gone))
}

/// The memory of one side without what the other had and has no more. Of what was forgotten there no word stays; what is only over there is taken out alone.
fn believed_still(memory: &Memory, other_side: &Memory, before: &Before<'_>, today: Date) -> Memory {
    let is_there = |fact: &Fact, is_live: bool| other_side.facts.iter().any(|other| fact::is_live(other, today) == is_live && is_one(other, fact));
    let is_lost = |fact: &&Fact| fact::is_live(fact, today) && !is_there(fact, true) && before.had_fact(fact);
    let (over, forgotten): (Vec<&Fact>, Vec<&Fact>) = memory.facts.iter().filter(is_lost).partition(|fact| is_there(fact, false));
    // it was not over for him, or he would not have fixed it here
    let over: Vec<u32> = over.iter().filter(|fact| !fact.is_locked).map(|fact| fact.id).collect();
    let forgotten: Vec<u32> = forgotten.iter().map(|fact| fact.id).collect();
    let left = Memory { facts: memory.facts.iter().filter(|fact| !over.contains(&fact.id)).cloned().collect(), ..memory.clone() };
    // what may not come back is known by the marks of both sides, and this one never had it
    Memory { gone: memory.gone.clone(), ..fact::forgotten(&left, &forgotten, today) }
}

/// The memory with a fact of the other side, which is what it was there: as old, and as certain.
fn with(memory: Memory, new: &Fact, today: Date) -> Memory {
    if let Some(at) = memory.facts.iter().position(|fact| fact::is_live(fact, today) && is_one(fact, new)) {
        let known = &memory.facts[at];
        let is_locked = known.is_locked || new.is_locked;
        let fact = if weight(new) >= weight(known) { Fact { id: known.id, is_locked, ..new.clone() } } else { Fact { is_locked, ..known.clone() } };
        return Memory { facts: memory.facts.iter().enumerate().map(|(other, known)| if other == at { fact.clone() } else { known.clone() }).collect(), ..memory };
    }
    let is_rival = |fact: &Fact| fact::is_live(fact, today) && fact::is_about_the_same(fact, new.slot.as_deref(), new.name.as_ref());
    if memory.facts.iter().any(|fact| is_rival(fact) && weight(fact) >= weight(new)) {
        return memory;
    }
    let id = memory.last_id + 1;
    let after = |fact: Fact| match is_rival(&fact) {
        // what was only counted has no past worth keeping
        true => (fact.source != Source::Counted).then_some(Fact { ended: Some(today), ..fact }),
        false => Some(fact),
    };
    let facts = memory.facts.into_iter().filter_map(after).chain([Fact { id, ..new.clone() }]).collect();
    Memory { facts: fact::newest(facts), gone: memory.gone, last_id: id }
}

pub fn facts(own: &Memory, new: &Memory, before: &Before<'_>, today: Date) -> Memory {
    let coming = believed_still(new, own, before, today);
    let start = believed_still(own, new, before, today);
    let is_coming = |fact: &&Fact| fact::is_live(fact, today) && !is_gone(fact, own);
    let joined = coming.facts.iter().filter(is_coming).fold(start, |memory, fact| with(memory, fact, today));
    // what he has told again since may stay
    let told: BTreeSet<String> = joined.facts.iter().filter(|fact| fact::is_live(fact, today)).flat_map(|fact| fact::marks(fact.slot.as_deref(), fact.name.as_ref(), &fact.text)).collect();
    let marks = new.gone.iter().filter(|gone| !own.gone.contains(gone)).cloned();
    let gone = joined.gone.iter().cloned().chain(marks).filter(|gone| !told.contains(&gone.mark)).collect();
    Memory { gone, ..joined }
}

// Maps

/// Of two maps of an app the newer one if one has grown from the other, and otherwise the one that has seen more.
pub fn maps(own: &Atlas, new: &Atlas, before: &Before<'_>) -> Atlas {
    let find = |atlas: &Atlas, app: &str| atlas.maps.iter().find(|map| map.app == app).cloned();
    let rank = |map: &Map| (if before.had_map(map) { 0 } else { atlas::visits_of(map) }, map.last);
    let kept = own.maps.iter().filter_map(|map| match find(new, &map.app) {
        Some(other) if rank(&other) > rank(map) => Some(other),
        Some(_) => Some(map.clone()),
        None => (!before.had_map(map)).then(|| map.clone()),
    });
    let coming = new.maps.iter().filter(|map| find(own, &map.app).is_none() && !before.had_map(map)).cloned();
    let mut maps: Vec<Map> = kept.chain(coming).collect();
    if maps.len() > atlas::MOST_MAPS {
        maps.sort_by_key(|map| std::cmp::Reverse(map.last));
        maps.truncate(atlas::MOST_MAPS);
    }
    Atlas { maps }
}

#[cfg(test)]
mod tests;
