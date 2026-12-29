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

    /// The same sentence as one that has ceased to hold, and as one that he has fixed.
    fn of_over(&self, fact: &Fact) -> String {
        self.print(&["over", &self.of_fact(fact)])
    }

    fn of_lock(&self, fact: &Fact) -> String {
        self.print(&["lock", &self.of_fact(fact)])
    }

    fn of_map(&self, map: &Map) -> String {
        self.print(&["map", &map.app])
    }

    /// With all that is in it, to see on which side it has changed.
    fn of_content(&self, map: &Map) -> String {
        self.print(&["content", &serde_json::to_string(map).unwrap_or_default()])
    }

    pub fn of_habits(&self, habits: &[Habit]) -> Prints {
        habits.iter().map(|habit| self.of_habit(habit)).collect()
    }

    pub fn of_facts(&self, memory: &Memory, today: Date) -> Prints {
        let of_one = |fact: &Fact| [if fact::is_live(fact, today) { self.of_fact(fact) } else { self.of_over(fact) }].into_iter().chain(fact.is_locked.then(|| self.of_lock(fact)));
        memory.facts.iter().flat_map(of_one).collect()
    }

    pub fn of_maps(&self, atlas: &Atlas) -> Prints {
        atlas.maps.iter().flat_map(|map| [self.of_map(map), self.of_content(map)]).collect()
    }
}

/// What the Mac had of one kind when both were joined last.
pub struct Before<'a> {
    pub ink: &'a Ink,
    pub prints: &'a Prints,
    /// What a joining that did not come to its end was about to write on this phone. It is from the Mac as well if it lies here; if it is missing nobody has forgotten it.
    pub begun: &'a Prints,
}

/// Which of the two sides something is on.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    /// This phone.
    Own,
    /// The Mac that sends.
    New,
}

impl Before<'_> {
    /// Whether the Mac had this, of something that lies on that side now.
    fn had(&self, side: Side, print: &String) -> bool {
        self.prints.contains(print) || (side == Side::Own && self.begun.contains(print))
    }

    fn without(&self, prints: Prints) -> Prints {
        self.prints.difference(&prints).cloned().collect()
    }

    fn had_habit(&self, side: Side, habit: &Habit) -> bool {
        self.had(side, &self.ink.of_habit(habit))
    }
}

// Habits

/// One that is learned from his own words, with the other ways of saying it.
struct Family<'a> {
    origin: &'a Habit,
    words: Vec<Word>,
    others: Vec<&'a Habit>,
    is_rephrased: bool,
}

fn families(habits: &[Habit]) -> Vec<Family<'_>> {
    let others = |origin: &Habit| habits.iter().filter(|habit| habit.of.as_ref() == Some(&origin.pattern)).collect();
    habits.iter().filter(|habit| habit.of.is_none()).map(|origin| Family { origin, words: habit::wanted(&origin.pattern), others: others(origin), is_rephrased: origin.is_rephrased }).collect()
}

/// The habits of one side without those that were forgotten on the other.
fn wanted_still(side: Side, habits: &[Habit], other_side: &[Habit], before: &Before<'_>) -> Vec<Habit> {
    let known: Vec<Vec<Word>> = other_side.iter().map(|habit| habit::wanted(&habit.pattern)).collect();
    let is_there = |habit: &Habit| {
        let words = habit::wanted(&habit.pattern);
        known.iter().any(|other| habit::are_same(&words, other))
    };
    habit::whole(habits.iter().filter(|habit| !before.had_habit(side, habit) || is_there(habit)).cloned().collect())
}

/// The habits of both sides without what was forgotten on one of them since the Mac had it. To be asked before anything else is done with them: whatever is missing on
/// one side then was forgotten there.
pub fn still(own: &[Habit], new: &[Habit], before: &Before<'_>) -> (Vec<Habit>, Vec<Habit>) {
    (wanted_still(Side::Own, own, new, before), wanted_still(Side::New, new, own, before))
}

/// Of two for the same request the one that was changed since, and if that says nothing, the one that was used later. If both do the same, all ways of saying it stay.
fn later<'a>(own: Family<'a>, new: Family<'a>, before: &Before<'_>) -> Family<'a> {
    let is_newer = match (before.had_habit(Side::Own, own.origin), before.had_habit(Side::New, new.origin)) {
        (true, false) => true,
        (false, true) => false,
        _ => new.origin.last > own.origin.last,
    };
    let (kept, other) = if is_newer { (new, own) } else { (own, new) };
    if kept.origin.lines != other.origin.lines {
        return kept;
    }
    Family { is_rephrased: kept.is_rephrased || other.is_rephrased, others: [kept.others, other.others].concat(), ..kept }
}

/// The habits of both sides after `still`.
pub fn habits(own: &[Habit], new: &[Habit], before: &Before<'_>) -> Vec<Habit> {
    let mut coming = families(new);
    let mut joined: Vec<Family<'_>> = Vec::new();
    for family in families(own) {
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
    for family in &joined {
        for habit in &family.others {
            let words = habit::wanted(&habit.pattern);
            if !said.iter().any(|known| habit::are_same(known, &words)) {
                said.push(words);
                // the two sides may write the same request differently
                others.push(Habit { of: Some(family.origin.pattern.clone()), is_rephrased: family.is_rephrased, ..(*habit).clone() });
            }
        }
    }
    joined.iter().map(|family| Habit { is_rephrased: family.is_rephrased, ..family.origin.clone() }).chain(others).collect()
}

// Facts

fn is_one(a: &Fact, b: &Fact) -> bool {
    fold(&a.text) == fold(&b.text) && a.until == b.until
}

/// What he has fixed counts more than what he said, that more than a guess, and what is newer more than what is older.
fn weight(fact: &Fact) -> (bool, u8, Date) {
    (fact.is_locked, fact.source.weight(), fact.since)
}

/// Whether this was forgotten in that memory after it was learned. What he tells again on the very day is newer.
fn is_gone(fact: &Fact, memory: &Memory) -> bool {
    let marks = fact::marks(fact.slot.as_deref(), fact.name.as_ref(), &fact.text);
    let day = |gone: &Gone| gone.until.saturating_sub(fact::DAYS_TO_GO.days());
    memory.gone.iter().any(|gone| marks.contains(&gone.mark) && fact.since < day(gone))
}

/// The memory of one side without the locks that he has taken off on the other.
fn unlocked(side: Side, memory: &Memory, other_side: &Memory, before: &Before<'_>) -> Memory {
    let is_off = |fact: &Fact| fact.is_locked && before.had(side, &before.ink.of_lock(fact)) && other_side.facts.iter().any(|other| is_one(other, fact) && !other.is_locked);
    Memory { facts: memory.facts.iter().map(|fact| Fact { is_locked: fact.is_locked && !is_off(fact), ..fact.clone() }).collect(), ..memory.clone() }
}

/// The memory of one side without what the other had and has no more. Of what was forgotten there no word stays; what is only over there is taken out alone.
fn believed_still(side: Side, memory: &Memory, other_side: &Memory, before: &Before<'_>, today: Date) -> Memory {
    let is_there = |fact: &Fact, is_live: bool| other_side.facts.iter().any(|other| fact::is_live(other, today) == is_live && is_one(other, fact));
    let was_over = |fact: &Fact| before.had(side, &before.ink.of_over(fact));
    let is_lost = |fact: &&Fact| match fact::is_live(fact, today) {
        true => !is_there(fact, true) && before.had(side, &before.ink.of_fact(fact)),
        false => !is_there(fact, true) && !is_there(fact, false) && (was_over(fact) || before.had(side, &before.ink.of_fact(fact))),
    };
    let (over, forgotten): (Vec<&Fact>, Vec<&Fact>) = memory.facts.iter().filter(is_lost).partition(|fact| is_there(fact, false));
    // it was not over for him, or he would not have fixed it here
    let over: Vec<u32> = over.iter().filter(|fact| !fact.is_locked).map(|fact| fact.id).collect();
    let forgotten: Vec<u32> = forgotten.iter().map(|fact| fact.id).collect();
    let left = Memory { facts: memory.facts.iter().filter(|fact| !over.contains(&fact.id)).cloned().collect(), ..memory.clone() };
    // what may not come back is known by the marks of both sides, and this one never had it
    Memory { gone: memory.gone.clone(), ..fact::forgotten(&left, &forgotten, today) }
}

/// The memory with a fact of the other side, which is what it was there: as old, and as certain. Of all that is known about the same thing only the one that weighs
/// most stays.
fn with(memory: Memory, new: &Fact, today: Date) -> Memory {
    let known = memory.facts.iter().find(|fact| fact::is_live(fact, today) && is_one(fact, new)).cloned();
    let (fact, last_id) = match &known {
        Some(known) => (if weight(new) >= weight(known) { Fact { id: known.id, is_locked: known.is_locked || new.is_locked, ..new.clone() } } else { known.clone() }, memory.last_id),
        None => (Fact { id: memory.last_id + 1, ..new.clone() }, memory.last_id + 1),
    };
    let is_rival = |other: &Fact| other.id != fact.id && fact::is_live(other, today) && fact::is_about_the_same(other, fact.slot.as_deref(), fact.name.as_ref());
    let is_beaten = memory.facts.iter().any(|other| is_rival(other) && weight(other) >= weight(&fact));
    if is_beaten && known.is_none() {
        return memory;
    }
    // what was only counted has no past worth keeping
    let over = |fact: Fact| (fact.source != Source::Counted).then_some(Fact { ended: Some(today), ..fact });
    let after = |other: Fact| match () {
        () if other.id == fact.id => if is_beaten { over(fact.clone()) } else { Some(fact.clone()) },
        () if !is_beaten && is_rival(&other) => over(other),
        () => Some(other),
    };
    let facts = memory.facts.into_iter().filter_map(after).chain(known.is_none().then(|| fact.clone())).collect();
    Memory { facts: fact::newest(facts), gone: memory.gone, last_id }
}

pub fn facts(own: &Memory, new: &Memory, before: &Before<'_>, today: Date) -> Memory {
    // nobody else throws away on this phone what has been over for long
    let own = &unlocked(Side::Own, &fact::tidied(own, today), new, before);
    let new = &unlocked(Side::New, new, own, before);
    let (start, coming) = (believed_still(Side::Own, own, new, before, today), believed_still(Side::New, new, own, before, today));
    let is_coming = |fact: &&Fact| fact::is_live(fact, today) && !is_gone(fact, own);
    let joined = coming.facts.iter().filter(is_coming).fold(start, |memory, fact| with(memory, fact, today));
    // what he has told again since may stay
    let told: BTreeSet<String> = joined.facts.iter().filter(|fact| fact::is_live(fact, today)).flat_map(|fact| fact::marks(fact.slot.as_deref(), fact.name.as_ref(), &fact.text)).collect();
    let marks = new.gone.iter().filter(|gone| !own.gone.contains(gone)).cloned();
    let gone = joined.gone.iter().cloned().chain(marks).filter(|gone| !told.contains(&gone.mark)).collect();
    Memory { gone, ..joined }
}

// Maps

/// Of two maps of an app that have grown from one the one that was changed since, or else the newer one. If both sides have learned it by themselves, the one that
/// has seen more.
pub fn maps(own: &Atlas, new: &Atlas, before: &Before<'_>) -> Atlas {
    let find = |atlas: &Atlas, app: &str| atlas.maps.iter().find(|map| map.app == app).cloned();
    let had = |side: Side, map: &Map| before.had(side, &before.ink.of_map(map));
    let is_newer = |new: &Map, own: &Map| match (before.had(Side::Own, &before.ink.of_content(own)), before.had(Side::New, &before.ink.of_content(new))) {
        _ if !had(Side::Own, own) => (atlas::visits_of(new), new.last) > (atlas::visits_of(own), own.last),
        (true, false) => true,
        (false, true) => false,
        _ => new.last > own.last,
    };
    let kept = own.maps.iter().filter_map(|map| match find(new, &map.app) {
        Some(other) => Some(if is_newer(&other, map) { other } else { map.clone() }),
        None => (!had(Side::Own, map)).then(|| map.clone()),
    });
    let coming = new.maps.iter().filter(|map| find(own, &map.app).is_none() && !had(Side::New, map)).cloned();
    let mut maps: Vec<Map> = kept.chain(coming).collect();
    if maps.len() > atlas::MOST_MAPS {
        maps.sort_by_key(|map| std::cmp::Reverse(map.last));
        maps.truncate(atlas::MOST_MAPS);
    }
    Atlas { maps }
}

// Letting go

/// What this phone has learned by itself, without all that came from the Mac, and the prints that stay: of what he had forgotten here before, so that it does not come
/// again. What is let go now was not forgotten, and comes with the next joining if the Mac still has it.
pub fn own_habits(habits: &[Habit], before: &Before<'_>) -> (Vec<Habit>, Prints) {
    let (came, own): (Vec<Habit>, Vec<Habit>) = habits.iter().cloned().partition(|habit| before.had_habit(Side::Own, habit));
    (habit::whole(own), before.without(before.ink.of_habits(&came)))
}

pub fn own_facts(memory: &Memory, before: &Before<'_>) -> (Memory, Prints) {
    let ink = before.ink;
    let (came, own): (Vec<Fact>, Vec<Fact>) = memory.facts.iter().cloned().partition(|fact| [ink.of_fact(fact), ink.of_over(fact)].iter().any(|print| before.had(Side::Own, print)));
    let gone = came.iter().flat_map(|fact| [ink.of_fact(fact), ink.of_over(fact), ink.of_lock(fact)]).collect();
    (Memory { facts: own, ..memory.clone() }, before.without(gone))
}

pub fn own_maps(atlas: &Atlas, before: &Before<'_>) -> (Atlas, Prints) {
    let (came, own): (Vec<Map>, Vec<Map>) = atlas.maps.iter().cloned().partition(|map| before.had(Side::Own, &before.ink.of_map(map)));
    (Atlas { maps: own }, before.without(before.ink.of_maps(&Atlas { maps: came })))
}

#[cfg(test)]
mod tests;
