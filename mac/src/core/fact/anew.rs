//! `lost` as it was when every sentence that is left was split into words again for every word that is lost. It is slow and plain to
//! see, and what is faster has to find the same, on many memories made by chance.

use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};

use super::*;

// As it was, word for word

fn lost_as_it_was(before: &Memory, after: &Memory, today: Date) -> Traces {
    let live = |memory: &Memory| memory.facts.iter().filter(|fact| is_live(fact, today)).cloned().collect::<Vec<Fact>>();
    let (before, after) = (live(before), live(after));
    let is_still_known = |old: &&Fact| after.iter().any(|fact| fact.id == old.id && fact.name == old.name && (fact.name.is_some() || fact.text == old.text));
    let Traces { names, things } = traces(&before.iter().filter(|old| !is_still_known(old)).collect::<Vec<_>>());
    let is_said = |word: &String| after.iter().any(|fact| says(&fact.text, word) || fact.name.as_ref().is_some_and(|name| says(&name.said, word) || says(&name.means, word)));
    let unsaid = |words: Vec<String>| words.into_iter().filter(|word| !is_said(word)).collect();
    Traces { names: unsaid(names), things: unsaid(things) }
}

// Memories made by chance

const TODAY: Date = jiff::civil::date(2026, 12, 25);

/// Whom and what facts name, in the spellings that are easy to get wrong. The last ones are no word at all.
const NAMES: [&str; 20] = [
    "annem", "anne", "Fatma Hanım", "Ali", "ali", "Ali Usta", "Elif", "İrem", "irem", "Işıl", "ışık", "Google Haritalar", "Spotify", "spotify", "oğlum", "oğul", "Koskela", "kitap", "...", "",
];

const SENTENCES: [&str; 16] = [
    "Annem dediğin kişi {}.", "Anneme {} üzerinden yazılıyor.", "Müzik için {} kullanıyorsun.", "{}'ye hep WhatsApp'tan yazılıyor.", "{}’nin doğum günü mayısta.", "Berberin {}, pazartesi kapalı.",
    "Kahveyi sütlü içiyorsun.", "Arabanı {} yanına bıraktın.", "{} ile İstanbul'a gideceksin.", "Işıkları {} kapatır.", "{}", "Yol tarifi için {} kullanıyorsun.", "Sabahları {} dinliyorsun.",
    "Kitabını {}'e verdin.", "İLETİŞİM için {}!", "IŞIL ve {} komşun.",
];

fn pick(rng: &mut StdRng, from: &[&str]) -> String {
    (*from.choose(rng).expect("one")).to_owned()
}

/// One of the names, or one of so many that hardly another fact has, so that words get lost in a big memory too.
fn word(rng: &mut StdRng, rare: usize) -> String {
    if rng.random() { pick(rng, &NAMES) } else { format!("Kisi{}", rng.random_range(0..rare)) }
}

fn sentence(rng: &mut StdRng, rare: usize) -> String {
    let name = word(rng, rare);
    pick(rng, &SENTENCES).replace("{}", &name)
}

fn name(rng: &mut StdRng, rare: usize) -> Option<Name> {
    rng.random_ratio(1, 3).then(|| Name { said: word(rng, rare), means: word(rng, rare) })
}

fn fact(rng: &mut StdRng, id: u32, rare: usize) -> Fact {
    let ended = rng.random_ratio(1, 12).then_some(TODAY);
    let until = rng.random_ratio(1, 8).then(|| if rng.random() { jiff::civil::date(2026, 12, 24) } else { TODAY });
    Fact { id, text: sentence(rng, rare), slot: None, name: name(rng, rare), quote: sentence(rng, rare), source: Source::Said, since: TODAY, until, ended, is_locked: false }
}

#[derive(Debug, Clone, Copy)]
enum Deleted {
    None,
    Five,
    Half,
    All,
}

/// A memory and what became of it: some facts are gone, and a few of the others say something else now.
fn memories(rng: &mut StdRng, many: usize, deleted: Deleted) -> (Memory, Memory) {
    let facts: Vec<Fact> = (0..many).map(|id| fact(rng, id as u32, many * 2)).collect();
    let gone = match deleted {
        Deleted::None => 0,
        Deleted::Five => 5,
        Deleted::Half => many / 2,
        Deleted::All => many,
    };
    let mut left = facts.clone();
    for _ in 0..gone.min(many) {
        left.remove(rng.random_range(0..left.len()));
    }
    for fact in &mut left {
        match rng.random_range(0..40) {
            0 => fact.text = sentence(rng, many * 2),
            1 => fact.name = name(rng, many * 2),
            2 => fact.ended = Some(TODAY),
            _ => {}
        }
    }
    let memory = |facts| Memory { facts, gone: Vec::new(), last_id: many as u32 };
    (memory(facts), memory(left))
}

#[test]
fn splitting_what_is_left_once_finds_the_same() {
    let few = (0..400).map(|seed| (seed, seed as usize % 12));
    let more = (400..640).map(|seed| (seed, 50));
    let many = (640..644).map(|seed| (seed, 250)).chain((644..646).map(|seed| (seed, 500)));
    // how often a lost name and a lost thing were found, and how often a word of what is gone was still said
    let (mut names, mut things, mut still_said) = (0, 0, 0);
    for (seed, size) in few.chain(more).chain(many) {
        let mut rng = StdRng::seed_from_u64(seed);
        let deleted = [Deleted::None, Deleted::Five, Deleted::Half, Deleted::All][seed as usize % 4];
        let (before, after) = memories(&mut rng, size, deleted);
        let found = lost(&before, &after, TODAY);
        assert_eq!(found, lost_as_it_was(&before, &after, TODAY), "seed {seed}, {size} facts, {deleted:?}");
        let gone: Vec<&Fact> = before.facts.iter().filter(|old| is_live(old, TODAY) && !after.facts.contains(old)).collect();
        let had = traces(&gone);
        names += found.names.len();
        things += found.things.len();
        still_said += (had.names.len() + had.things.len()).saturating_sub(found.names.len() + found.things.len());
    }
    assert!(names > 500 && things > 500 && still_said > 500, "{names} {things} {still_said}");
}

/// A word is still said by the sentence, by how he calls somebody and by whom he means, each of them alone.
#[test]
fn a_word_is_still_said_wherever_it_stands() {
    let fact = |id, text: &str, name: Option<(&str, &str)>| Fact { id, text: text.into(), slot: None, name: name.map(|(said, means)| Name { said: said.into(), means: means.into() }), quote: String::new(), source: Source::Said, since: TODAY, until: None, ended: None, is_locked: false };
    let memory = |facts: Vec<Fact>| Memory { facts, gone: Vec::new(), last_id: 2 };
    let gone = fact(1, "Berberin Koskela.", None);
    for kept in [fact(2, "Koskela'ya uğra.", None), fact(2, "Başka.", Some(("Koskela", "Usta"))), fact(2, "Başka.", Some(("berber", "Koskela")))] {
        let (before, after) = (memory(vec![gone.clone(), kept.clone()]), memory(vec![kept]));
        assert_eq!(lost(&before, &after, TODAY), Traces::default(), "{after:?}");
        assert_eq!(lost_as_it_was(&before, &after, TODAY), Traces::default(), "{after:?}");
    }
    // "Ecem" is somebody else than "Ece", but "annem" is the "anne" that he means
    for (word, sentence, left) in [("Ece", "Ecem gelecek.", vec!["Ece"]), ("anne", "Annem gelecek.", Vec::new())] {
        let (gone, kept) = (fact(1, "Başka.", Some((word, word))), fact(2, sentence, None));
        let (before, after) = (memory(vec![gone, kept.clone()]), memory(vec![kept]));
        assert_eq!(lost(&before, &after, TODAY), lost_as_it_was(&before, &after, TODAY), "{word}");
        assert_eq!(lost(&before, &after, TODAY).names, [left.clone(), left].concat(), "{word}");
    }
    // and nothing says it once the other sentence is over
    let over = Fact { ended: Some(TODAY), ..fact(2, "Koskela'ya uğra.", None) };
    let found = lost(&memory(vec![gone, over.clone()]), &memory(vec![over]), TODAY);
    assert_eq!(found.things, ["Koskela"]);
}
