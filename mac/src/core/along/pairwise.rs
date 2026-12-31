//! Joining facts as it was before every text was read only once: each pair is read anew. What is faster has to say the same to the letter, on many memories made by
//! chance.

use rand::Rng;
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;

use super::super::fact::pairwise::{TODAY, chance, fact, forgotten, gone as some_gone, is_about_the_same, memory, pool, told};
use super::*;

// As it was, word for word

fn is_one(a: &Fact, b: &Fact) -> bool {
    fold(&a.text) == fold(&b.text) && a.until == b.until
}

fn is_gone(fact: &Fact, memory: &Memory, today: Date) -> bool {
    let (marks, itself) = (marks(fact), fact::mark_of(&fact.text));
    let day = |gone: &Gone| gone.until.saturating_sub(fact::DAYS_TO_GO.days());
    let is_there = || memory.facts.iter().any(|other| fact::is_live(other, today) && is_one(other, fact));
    memory.gone.iter().any(|gone| marks.contains(&gone.mark) && (fact.since < day(gone) || (gone.mark == itself && fact.since == day(gone) && !is_there())))
}

fn unlocked(side: Side, memory: &Memory, other_side: &Memory, before: &Before<'_>) -> Memory {
    let is_off = |fact: &Fact| fact.is_locked && before.had(side, &before.ink.of_lock(fact)) && other_side.facts.iter().any(|other| is_one(other, fact) && !other.is_locked);
    Memory { facts: memory.facts.iter().map(|fact| Fact { is_locked: fact.is_locked && !is_off(fact), ..fact.clone() }).collect(), ..memory.clone() }
}

fn believed_still(side: Side, memory: &Memory, other_side: &Memory, before: &Before<'_>, today: Date) -> Memory {
    let is_there = |fact: &Fact, is_live: bool| other_side.facts.iter().any(|other| fact::is_live(other, today) == is_live && is_one(other, fact));
    let was_over = |fact: &Fact| before.had(side, &before.ink.of_over(fact));
    let is_lost = |fact: &&Fact| match fact::is_live(fact, today) {
        true => !is_there(fact, true) && before.had(side, &before.ink.of_fact(fact)),
        false => !is_there(fact, true) && !is_there(fact, false) && (was_over(fact) || before.had(side, &before.ink.of_fact(fact))),
    };
    let (over, lost): (Vec<&Fact>, Vec<&Fact>) = memory.facts.iter().filter(is_lost).partition(|fact| is_there(fact, false));
    let over: Vec<u32> = over.iter().filter(|fact| !fact.is_locked).map(|fact| fact.id).collect();
    let lost: Vec<u32> = lost.iter().map(|fact| fact.id).collect();
    let left = Memory { facts: memory.facts.iter().filter(|fact| !over.contains(&fact.id)).cloned().collect(), ..memory.clone() };
    Memory { gone: memory.gone.clone(), ..forgotten(&left, &lost, today) }
}

fn with(memory: Memory, new: &Fact, other_side: &Memory, today: Date) -> Memory {
    let known = memory.facts.iter().find(|fact| fact::is_live(fact, today) && is_one(fact, new)).cloned();
    let (fact, last_id) = match &known {
        Some(known) => (if (new.source.weight(), new.since) >= (known.source.weight(), known.since) { Fact { id: known.id, ..new.clone() } } else { known.clone() }, memory.last_id),
        None => (Fact { id: memory.last_id + 1, ..new.clone() }, memory.last_id + 1),
    };
    let fact = Fact { is_locked: new.is_locked || known.as_ref().is_some_and(|known| known.is_locked), ..fact };
    let is_over = |fact: &Fact| other_side.facts.iter().any(|other| !fact::is_live(other, today) && is_one(other, fact));
    let is_rival = |other: &Fact| other.id != fact.id && fact::is_live(other, today) && is_about_the_same(other, fact.slot.as_deref(), fact.name.as_ref());
    let is_beaten = memory.facts.iter().any(|other| is_rival(other) && (weight(other) > weight(&fact) || (weight(other) == weight(&fact) && !is_over(other))));
    if is_beaten && known.is_none() {
        return memory;
    }
    let over = |fact: Fact| (fact.source != Source::Counted).then_some(Fact { ended: Some(today), ..fact });
    let after = |other: Fact| match () {
        () if other.id == fact.id => if is_beaten { over(fact.clone()) } else { Some(fact.clone()) },
        () if !is_beaten && is_rival(&other) => over(other),
        () => Some(other),
    };
    let facts = memory.facts.into_iter().filter_map(after).chain(known.is_none().then(|| fact.clone())).collect();
    Memory { facts: fact::newest(facts), gone: memory.gone, last_id }
}

fn joined(own: &Memory, new: &Memory, before: &Before<'_>, today: Date) -> Memory {
    let own = &unlocked(Side::Own, &fact::tidied(own, today), new, before);
    let new = &unlocked(Side::New, new, own, before);
    let (start, coming) = (believed_still(Side::Own, own, new, before, today), believed_still(Side::New, new, own, before, today));
    let gone: Vec<u32> = start.facts.iter().filter(|fact| fact::is_live(fact, today) && is_gone(fact, new, today)).map(|fact| fact.id).collect();
    let start = Memory { gone: start.gone.clone(), ..forgotten(&start, &gone, today) };
    let is_coming = |fact: &&Fact| fact::is_live(fact, today) && !is_gone(fact, own, today);
    let joined = coming.facts.iter().filter(is_coming).fold(start, |memory, fact| with(memory, fact, new, today));
    let told: BTreeSet<String> = joined.facts.iter().filter(|fact| fact::is_live(fact, today)).flat_map(marks).collect();
    let marks = new.gone.iter().filter(|gone| !own.gone.contains(gone)).cloned();
    let gone = joined.gone.iter().cloned().chain(marks).filter(|gone| !told.contains(&gone.mark)).collect();
    Memory { gone, ..joined }
}

// Memories made by chance

/// What one side has made of what both knew once: some of it dropped, fixed, ended or written otherwise, and something new.
fn since_then(rng: &mut StdRng, pool: &[String], base: &Memory) -> Memory {
    let mut facts = Vec::new();
    for known in &base.facts {
        if rng.random_bool(0.15) {
            continue;
        }
        let mut known = known.clone();
        let other = fact(rng, pool, known.id);
        match rng.random_range(0..14) {
            0 => known.is_locked = !known.is_locked,
            1 => known.ended = Some(TODAY.saturating_sub(rng.random_range(0..40).days())),
            2 => known.since = other.since,
            3 => known.source = other.source,
            4 => known.until = other.until,
            5 => known.text = known.text.to_uppercase(),
            6 => known.text = told(rng, pool),
            7 => (known.slot, known.name) = (other.slot, other.name),
            _ => {}
        }
        facts.push(known);
    }
    let last_id = base.last_id + rng.random_range(0..5);
    facts.extend((base.last_id + 1..=last_id).map(|id| fact(rng, pool, id)));
    let mut gone = some_gone(rng, &base.facts);
    gone.extend(base.gone.iter().filter(|_| rng.random_bool(0.5)).cloned());
    Memory { facts, gone, last_id }
}

/// What the Mac had the last time, more or less: some prints are missing, and some are of what it did not have.
fn prints_of(rng: &mut StdRng, ink: &Ink, had: &Memory) -> Prints {
    let mut prints: Prints = ink.of_facts(had, TODAY).into_iter().filter(|_| rng.random_bool(0.85)).collect();
    for fact in &had.facts {
        if rng.random_bool(0.2) {
            prints.extend([ink.of_fact(fact), ink.of_over(fact), ink.of_lock(fact)].choose(rng).cloned());
        }
    }
    prints
}

/// How often something of each kind happened, to see that chance has tried them all.
#[derive(Debug, Default)]
struct Seen {
    fewer: u32,
    added: u32,
    unlocked: u32,
    ended: u32,
    taken_over: u32,
}

impl Seen {
    fn count(&mut self, own: &Memory, after: &Memory) {
        let find = |id: u32| after.facts.iter().find(|fact| fact.id == id);
        for before in &own.facts {
            match find(before.id) {
                None => self.fewer += 1,
                Some(now) => {
                    self.unlocked += u32::from(before.is_locked && !now.is_locked);
                    self.ended += u32::from(before.ended.is_none() && now.ended.is_some());
                    self.taken_over += u32::from(before.text != now.text);
                }
            }
        }
        self.added += u32::from(after.last_id > own.last_id);
    }
}

#[test]
fn joining_gives_what_it_gave_before_in_memories_made_by_chance() {
    let (ink, mut seen) = (Ink::new([7; 32]), Seen::default());
    for seed in 0..600 {
        let mut rng = chance(seed);
        let pool = pool(&mut rng);
        let size = rng.random_range(0..14);
        let base = memory(&mut rng, &pool, size);
        let (own, new, had) = (since_then(&mut rng, &pool, &base), since_then(&mut rng, &pool, &base), since_then(&mut rng, &pool, &base));
        // now and then a phone that was set up anew, and now and then a joining that did not come to its end
        let prints = if rng.random_bool(0.1) { Prints::new() } else { prints_of(&mut rng, &ink, &had) };
        let begun = if rng.random_bool(0.2) { prints_of(&mut rng, &ink, &new) } else { Prints::new() };
        let before = Before { ink: &ink, prints: &prints, begun: &begun };
        let after = joined(&own, &new, &before, TODAY);
        assert_eq!(facts(&own, &new, &before, TODAY), after, "seed {seed}: {own:?} with {new:?}");
        seen.count(&own, &after);
    }
    let Seen { fewer, added, unlocked, ended, taken_over } = seen;
    assert!([fewer, added, unlocked, ended, taken_over].iter().all(|count| *count > 50), "not every way through was taken often: {fewer} {added} {unlocked} {ended} {taken_over}");
}

/// Everything in it is a sentence of its own, so that nothing falls together and both sides are full.
fn full(rng: &mut StdRng, pool: &[String], from: u32) -> Memory {
    let facts = (from..from + 500).map(|number| {
        let known = fact(rng, pool, number);
        let slot = known.slot.map(|slot| format!("{slot} {}", number % 400));
        Fact { text: format!("{} {number}", known.text), slot, ..known }
    });
    let facts: Vec<Fact> = facts.collect();
    Memory { gone: some_gone(rng, &facts), facts, last_id: from + 499 }
}

#[test]
fn two_full_accounts_are_joined_as_before() {
    let (ink, mut rng) = (Ink::new([7; 32]), chance(1000));
    let pool = pool(&mut rng);
    let own = full(&mut rng, &pool, 1);
    // half of it is known to both, so that together they are far more than are kept
    let mut new = since_then(&mut rng, &pool, &own);
    new.facts.truncate(250);
    new.facts.extend(full(&mut rng, &pool, 1001).facts.into_iter().take(250));
    new.last_id = 1500;
    let prints = prints_of(&mut rng, &ink, &own);
    let before = Before { ink: &ink, prints: &prints, begun: &Prints::new() };
    let after = joined(&own, &new, &before, TODAY);
    assert_eq!(facts(&own, &new, &before, TODAY), after);
    assert!(after.facts.len() <= 500 && after.last_id > own.last_id, "{} {}", after.facts.len(), after.last_id);
}
