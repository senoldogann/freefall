//! Forgetting as it was before every text was read only once: each pair is read anew. It is slow and plain to see, and what is faster has to say the same to the
//! letter, on many memories made by chance.

use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};

use super::*;

// As it was, word for word

fn is_same_slot(a: Option<&str>, b: Option<&str>) -> bool {
    matches!((a.map(slot_words), b.map(slot_words)), (Some(a), Some(b)) if !a.is_empty() && a == b)
}

fn is_same_said(a: &Name, b: &Name) -> bool {
    let is_form = |a: &str, b: &str| endings::is_form_of(&endings::words(a), &endings::words(b), is_proper(b));
    is_form(&a.said, &b.said) || is_form(&b.said, &a.said)
}

pub fn is_about_the_same(fact: &Fact, slot: Option<&str>, name: Option<&Name>) -> bool {
    let is_other_meaning = matches!((&fact.name, name), (Some(a), Some(b)) if is_same_said(a, b) && fold(&a.means) != fold(&b.means));
    is_same_slot(fact.slot.as_deref(), slot) || is_other_meaning
}

fn says(sentence: &str, name: &str) -> bool {
    let (sentence, words) = (endings::words(sentence), endings::words(name));
    !words.is_empty() && sentence.windows(words.len()).any(|part| endings::is_form_of(part, &words, is_proper(name)))
}

fn is_one_sentence(a: &str, b: &str) -> bool {
    let (a, b) = (fold(a), fold(b));
    let (part, whole) = if a.len() < b.len() { (a, b) } else { (b, a) };
    part.split_whitespace().count() > 2 && whole.contains(&part)
}

pub fn forgotten(memory: &Memory, ids: &[u32], today: Date) -> Memory {
    let chosen: Vec<&Fact> = memory.facts.iter().filter(|fact| ids.contains(&fact.id) && is_live(fact, today)).collect();
    let Traces { names, things } = traces(&chosen);
    let speaks_of_it = |fact: &Fact| names.iter().chain(&things).any(|word| says(&fact.text, word));
    let is_history = |fact: &Fact| !is_live(fact, today) && (speaks_of_it(fact) || chosen.iter().any(|gone| is_about_the_same(gone, fact.slot.as_deref(), fact.name.as_ref())));
    let (gone, kept): (Vec<&Fact>, Vec<&Fact>) = memory.facts.iter().partition(|fact| ids.contains(&fact.id) || is_history(fact));
    let Traces { names, things } = traces(&gone);
    let lost: Vec<&String> = names.iter().chain(&things).filter(|word| !kept.iter().any(|fact| says(&fact.text, word))).collect();
    let is_from_there = |fact: &Fact| fact.source != Source::Counted && (lost.iter().any(|word| says(&fact.quote, word)) || gone.iter().any(|gone| is_one_sentence(&gone.quote, &fact.quote)));
    let cleaned = |fact: &&Fact| Fact {
        name: fact.name.clone().filter(|name| !lost.contains(&&name.means)),
        slot: fact.slot.clone().filter(|slot| !lost.iter().any(|word| says(slot, word))),
        quote: if is_from_there(fact) { String::new() } else { fact.quote.clone() },
        ..(*fact).clone()
    };
    let until = today.saturating_add(DAYS_TO_GO.days());
    let marks = chosen.iter().flat_map(|fact| marks(fact.slot.as_deref(), fact.name.as_ref(), &fact.text)).map(|mark| Gone { mark, until });
    Memory { facts: kept.iter().map(cleaned).collect(), gone: memory.gone.iter().cloned().chain(marks).collect(), last_id: memory.last_id }
}

// Memories made by chance

pub const TODAY: Date = jiff::civil::date(2026, 12, 29);

/// Few words, so that they meet often: the same ones with other endings, apostrophes, capitals and every kind of i.
const WORDS: [&str; 56] = [
    "annem", "anneme", "Annemle", "anne", "annesi", "Fatma", "Fatma'ya", "Hanım", "hanim", "Ahmet", "Ahmete", "ahmedi", "Usta", "İpek", "ipek'e", "Işıl", "ışıl", "IŞIL", "ILIK", "ilik",
    "Spotify", "Spotify'ı", "WhatsApp'tan", "Google", "Haritalar", "kahve", "kahveyi", "sütlü", "müzik", "müziği", "kitap", "kitabı", "oğul", "oğlum", "kargo", "kargom", "John", "John’s", "mom",
    "music", "coffee", "call", "send", "her", "the", "with", "iPhone", "sendButton", "bir", "için", "Kullanıyorsun", "12", "’", "'", "—", "…",
];
const SAID: [&str; 14] = ["annem", "anne", "Anneme", "Ahmet", "Ahmet Usta", "İpek", "ipek", "mom", "John", "müşteri grubu", "oğul", "eş", "", "’"];
const MEANT: [&str; 12] = ["Fatma Hanım", "fatma hanim", "Fatma Yılmaz", "İpek Işıl", "IPEK IŞIL", "Ahmet Kaya", "John Smith", "Spotify", "Google Haritalar", "Ahmet", "", "…"];
const SLOTS: [&str; 16] = ["music app", "default music app", "the music app", "mother", "annem", "Coffee", "coffee", "", "my", "app müzik", "messaging app", "routine Spotify", "Fatma", "Ahmet", "kahve", "Google Haritalar"];

pub fn chance(seed: u64) -> StdRng {
    StdRng::seed_from_u64(seed)
}

fn one_of<'a>(rng: &mut StdRng, of: &[&'a str]) -> &'a str {
    of.choose(rng).copied().unwrap_or_default()
}

fn phrase(rng: &mut StdRng) -> String {
    let mut text = String::new();
    for at in 0..rng.random_range(0..8) {
        if at > 0 {
            text.push_str(one_of(rng, &[" ", " ", " ", " ", ", ", ". ", "  ", " — ", "-"]));
        }
        text.push_str(one_of(rng, &WORDS));
    }
    text + one_of(rng, &["", "", ".", "!", "?"])
}

/// The same sentence as far as anybody compares it, or a part of it, or another one.
pub fn told(rng: &mut StdRng, pool: &[String]) -> String {
    let base = pool.choose(rng).cloned().unwrap_or_default();
    let words: Vec<&str> = base.split_whitespace().collect();
    match rng.random_range(0..8) {
        0 => base.to_uppercase(),
        1 => format!("{base}!"),
        2 => words.iter().skip(1).copied().collect::<Vec<_>>().join(" "),
        3 => words.iter().take(3).copied().collect::<Vec<_>>().join("  "),
        4 => format!("{} {base}", one_of(rng, &WORDS)),
        5 => phrase(rng),
        _ => base,
    }
}

pub fn pool(rng: &mut StdRng) -> Vec<String> {
    (0..rng.random_range(3..9)).map(|_| phrase(rng)).collect()
}

pub fn fact(rng: &mut StdRng, pool: &[String], id: u32) -> Fact {
    let name = rng.random_bool(0.4).then(|| Name { said: one_of(rng, &SAID).to_owned(), means: one_of(rng, &MEANT).to_owned() });
    let slot = rng.random_bool(0.5).then(|| one_of(rng, &SLOTS).to_owned());
    let source = [Source::Said, Source::Written, Source::Confirmed, Source::Counted].choose(rng).copied().unwrap_or(Source::Said);
    let day_from_today = |rng: &mut StdRng, from: i64, to: i64| TODAY.saturating_add(rng.random_range(from..=to).days());
    let since = day_from_today(rng, -20, 0);
    let until = rng.random_bool(0.2).then(|| day_from_today(rng, -5, 5));
    let ended = rng.random_bool(0.2).then(|| day_from_today(rng, -45, 0));
    Fact { id, text: told(rng, pool), slot, name, quote: told(rng, pool), source, since, until, ended, is_locked: rng.random_bool(0.15) }
}

/// What may not come back, by the marks of some of these.
pub fn gone(rng: &mut StdRng, facts: &[Fact]) -> Vec<Gone> {
    let mut gone = Vec::new();
    for _ in 0..rng.random_range(0..5) {
        let Some(fact) = facts.choose(rng) else { break };
        let mut marks = marks(fact.slot.as_deref(), fact.name.as_ref(), &fact.text);
        marks.push(mark_of(&fact.text));
        let Some(mark) = marks.choose(rng).cloned() else { break };
        let from = if rng.random_bool(0.5) { fact.since } else { TODAY.saturating_sub(rng.random_range(0..25).days()) };
        gone.push(Gone { mark, until: from.saturating_add((DAYS_TO_GO + rng.random_range(-1..=1)).days()) });
    }
    gone
}

pub fn memory(rng: &mut StdRng, pool: &[String], size: u32) -> Memory {
    // now and then a number is there twice, which should not happen and is treated as before
    let facts: Vec<Fact> = (1..=size).map(|number| {
        let id = if number > 1 && rng.random_bool(0.03) { rng.random_range(1..number) } else { number };
        fact(rng, pool, id)
    }).collect();
    Memory { gone: gone(rng, &facts), facts, last_id: size }
}

/// Some of its numbers, none, all, or one that nobody has.
fn some_ids(rng: &mut StdRng, memory: &Memory) -> Vec<u32> {
    let share = [0.0, 0.1, 0.15, 0.5, 1.0].choose(rng).copied().unwrap_or_default();
    let mut ids: Vec<u32> = memory.facts.iter().filter(|_| rng.random_bool(share)).map(|fact| fact.id).collect();
    if rng.random_bool(0.1) {
        ids.push(9999);
    }
    ids
}

#[test]
fn what_is_read_once_says_the_same_as_what_is_read_for_every_pair() {
    let mut rng = chance(1);
    let (mut said, mut not_said, mut same, mut parts) = (0, 0, 0, 0);
    for _ in 0..6000 {
        let pool = pool(&mut rng);
        let (a, b) = (fact(&mut rng, &pool, 1), fact(&mut rng, &pool, 2));
        for word in [one_of(&mut rng, &SAID), one_of(&mut rng, &MEANT), one_of(&mut rng, &WORDS)] {
            let is_said = says(&a.text, word);
            assert_eq!(super::says(&a.text, word), is_said, "{:?} {word:?}", a.text);
            *(if is_said { &mut said } else { &mut not_said }) += 1;
        }
        let is_same = is_about_the_same(&a, b.slot.as_deref(), b.name.as_ref());
        assert_eq!(super::is_about_the_same(&a, b.slot.as_deref(), b.name.as_ref()), is_same, "{a:?} {b:?}");
        same += i32::from(is_same);
        let is_part = is_one_sentence(&a.quote, &b.quote);
        assert_eq!(super::is_one_sentence(&a.quote, &b.quote), is_part, "{:?} {:?}", a.quote, b.quote);
        parts += i32::from(is_part);
    }
    assert!(said > 500 && not_said > 500 && same > 150 && parts > 150, "too few meet: {said} {not_said} {same} {parts}");
}

#[test]
fn forgetting_leaves_what_it_left_before_in_memories_made_by_chance() {
    let (mut histories, mut names, mut slots, mut quotes, mut kept_quotes) = (0, 0, 0, 0, 0);
    for seed in 0..1000 {
        let mut rng = chance(seed);
        let pool = pool(&mut rng);
        let size = rng.random_range(0..16);
        let memory = memory(&mut rng, &pool, size);
        let ids = some_ids(&mut rng, &memory);
        let after = forgotten(&memory, &ids, TODAY);
        assert_eq!(super::forgotten(&memory, &ids, TODAY), after, "seed {seed}: {ids:?} of {memory:?}");
        let kept: Vec<&Fact> = memory.facts.iter().filter(|fact| !ids.contains(&fact.id)).collect();
        histories += i32::from(after.facts.len() < kept.len());
        if after.facts.len() == kept.len() {
            for (before, after) in kept.iter().zip(&after.facts) {
                names += i32::from(before.name.is_some() && after.name.is_none());
                slots += i32::from(before.slot.is_some() && after.slot.is_none());
                quotes += i32::from(!before.quote.is_empty() && after.quote.is_empty());
                kept_quotes += i32::from(!before.quote.is_empty() && !after.quote.is_empty() && !ids.is_empty());
            }
        }
    }
    let counts = [histories, names, slots, quotes, kept_quotes];
    assert!(counts.iter().all(|count| *count > 10), "not every way through was taken often: {counts:?}");
}

#[test]
fn forgetting_one_of_many_endings_and_dots_of_i_takes_the_same_along() {
    let fact = |id: u32, text: &str, name: Option<(&str, &str)>, quote: &str, ended: Option<Date>| Fact {
        id,
        text: text.into(),
        slot: None,
        name: name.map(|(said, means)| Name { said: said.into(), means: means.into() }),
        quote: quote.into(),
        source: Source::Said,
        since: TODAY,
        until: None,
        ended,
        is_locked: false,
    };
    let memory = Memory {
        facts: vec![
            fact(1, "İpek dediğin kişi Işıl Hanım.", Some(("ipek", "Işıl Hanım")), "İpek'i arayınca Işıl Hanım'ı ara", None),
            fact(2, "IŞIL HANIM'A hep yazıyorsun.", None, "ona yaz", None),
            fact(3, "Akşamları yürüyorsun.", None, "İPEK'E akşam yürüdüğümü söyle", None),
            fact(4, "Eskiden ipek'le konuşurdun.", None, "", Some(TODAY)),
            fact(5, "Kahveyi sütlü içiyorsun.", None, "kahveyi sütlü severim", None),
        ],
        gone: Vec::new(),
        last_id: 5,
    };
    for ids in [&[1][..], &[2], &[1, 2], &[5], &[]] {
        assert_eq!(super::forgotten(&memory, ids, TODAY), forgotten(&memory, ids, TODAY), "{ids:?}");
    }
    let after = super::forgotten(&memory, &[1], TODAY);
    assert_eq!(after.facts.iter().map(|fact| (fact.id, fact.quote.as_str())).collect::<Vec<_>>(), [(2, "ona yaz"), (3, ""), (5, "kahveyi sütlü severim")]);
}

#[test]
fn an_account_that_is_full_forgets_the_same() {
    let mut rng = chance(500);
    let pool = pool(&mut rng);
    let memory = memory(&mut rng, &pool, 500);
    let every = |step: usize| memory.facts.iter().step_by(step).map(|fact| fact.id).collect::<Vec<_>>();
    for ids in [vec![7], every(25), Vec::new()] {
        assert_eq!(super::forgotten(&memory, &ids, TODAY), forgotten(&memory, &ids, TODAY), "{ids:?}");
    }
}
