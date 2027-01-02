//! What is remembered about the owner: whom and which app he means by a word, and how he wants things done.
//!
//! One thing has one value: his music app is Spotify or Deezer, never both. That is settled when something is learned,
//! because a model that is told both cannot know which of them is over.

use std::sync::LazyLock;
use crate::language::{Both, Language, both};

use jiff::ToSpan;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::conceal;
use super::endings;
use super::words::fold;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub id: u32,
    /// One sentence to the owner, such as "Müzik için Spotify kullanıyorsun."
    pub text: String,
    /// What can have only one value at a time, such as "music app". `None` where there can be several.
    pub slot: Option<String>,
    pub name: Option<Name>,
    /// The owner's own words it was learned from, or what was counted.
    pub quote: String,
    pub source: Source,
    pub since: Date,
    /// The last day it holds.
    pub until: Option<Date>,
    /// The day it stopped being true. From then on nobody is told, and soon it is deleted.
    pub ended: Option<Date>,
    /// Only the owner's own hand changes it.
    pub is_locked: bool,
    /// Single words or short names by which he may ask for something where this matters. Never told to a model or shown as his words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<String>,
}

/// "Annem" is how he says it, "Fatma Hanım" is what the phone calls her.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Name {
    pub said: String,
    pub means: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Said,
    /// He wrote it on the page himself.
    Written,
    /// He agreed to a step that showed the name.
    Confirmed,
    /// Seen in how he uses the phone. It is a guess and never allows anything.
    Counted,
}

impl Source {
    /// What he says himself counts more than what he only agreed to, and that more than a guess.
    pub(super) fn weight(self) -> u8 {
        match self {
            Self::Counted => 0,
            Self::Confirmed => 1,
            Self::Said | Self::Written => 2,
        }
    }
}

/// Something to remember that has passed every check.
#[derive(Debug, Clone, PartialEq)]
pub struct New {
    pub text: String,
    pub slot: Option<String>,
    pub name: Option<Name>,
    pub quote: String,
    pub source: Source,
    pub until: Option<Date>,
    /// He wants it remembered, he did not only mention it.
    pub is_on_purpose: bool,
    /// Single words or short names by which he may ask for something where this matters.
    pub asked: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Memory {
    pub facts: Vec<Fact>,
    pub gone: Vec<Gone>,
    /// No number is given twice, or a late "forget 12" would hit something else.
    pub last_id: u32,
}

/// Something that was forgotten and does not come back by itself before this day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gone {
    /// Says whether something is this, but not what this was.
    pub mark: String,
    pub until: Date,
}

/// How long something that is over is kept, and how long something forgotten stays away.
pub(super) const DAYS_TO_GO: i64 = 30;
/// More than anybody tells. The oldest go first.
const MOST_FACTS: usize = 500;
const MOST_ALWAYS_TOLD: usize = 25;
const MOST_FOUND: usize = 8;
/// How many search words a fact may carry besides its own.
pub const MOST_ASKED: usize = 12;
/// How much a word from `asked` counts. One of the fact itself counts more, unless the fact is very long.
const ASKED_WEIGHT: f64 = 0.15;
/// A word from `asked` that more facts than these answer to says nothing, as "sipariş" among ten things about food.
const MOST_SHARING: usize = 3;

pub fn is_live(fact: &Fact, today: Date) -> bool {
    fact.ended.is_none() && fact.until.is_none_or(|until| until >= today)
}

// What is one thing

/// Slots are named by a model, which writes "default music app" today and "music app" tomorrow.
fn slot_words(slot: &str) -> Vec<String> {
    const EMPTY: [&str; 13] = ["the", "a", "his", "my", "owner", "owners", "for", "of", "default", "preferred", "favorite", "usual", "main"];
    let mut words: Vec<String> = fold(slot).split_whitespace().filter(|word| !EMPTY.contains(word)).map(str::to_owned).collect();
    words.sort_unstable();
    words.dedup();
    words
}

fn is_same_slot(a: Option<&str>, b: Option<&str>) -> bool {
    matches!((a.map(slot_words), b.map(slot_words)), (Some(a), Some(b)) if !a.is_empty() && a == b)
}

/// Whether both are for the same person, app or place: "anne" and "annem" are.
fn is_same_said(a: &Name, b: &Name) -> bool {
    let is_form = |a: &str, b: &str| endings::is_form_of(&endings::words(a), &endings::words(b), is_proper(b));
    is_form(&a.said, &b.said) || is_form(&b.said, &a.said)
}

/// Whoever is called the same cannot be two people.
pub(super) fn is_about_the_same(fact: &Fact, slot: Option<&str>, name: Option<&Name>) -> bool {
    let is_other_meaning = matches!((&fact.name, name), (Some(a), Some(b)) if is_same_said(a, b) && fold(&a.means) != fold(&b.means));
    is_same_slot(fact.slot.as_deref(), slot) || is_other_meaning
}

fn says_the_same(fact: &Fact, new: &New) -> bool {
    fold(&fact.text) == fold(&new.text) && fact.until == new.until && (fact.source != Source::Counted || new.source == Source::Counted)
}

// Learning and forgetting

/// The memory with something new in it. What was known about the same thing is over from today.
pub fn learned(memory: &Memory, new: &New, today: Date) -> Memory {
    let rivals: Vec<&Fact> = memory.facts.iter().filter(|fact| is_live(fact, today) && is_about_the_same(fact, new.slot.as_deref(), new.name.as_ref())).collect();
    let is_settled = rivals.iter().any(|fact| fact.is_locked || new.source.weight() < fact.source.weight());
    let is_known = memory.facts.iter().any(|fact| is_live(fact, today) && says_the_same(fact, new));
    let marks = marks(new.slot.as_deref(), new.name.as_ref(), &new.text);
    let is_gone = !new.is_on_purpose && memory.gone.iter().any(|gone| gone.until >= today && marks.contains(&gone.mark));
    if is_settled || is_known || is_gone {
        return memory.clone();
    }
    let ids: Vec<u32> = rivals.iter().map(|fact| fact.id).collect();
    let Memory { mut facts, gone, last_id } = ended(memory, &ids, today);
    let id = last_id + 1;
    let New { text, slot, name, quote, source, until, asked, .. } = new.clone();
    facts.push(Fact { id, text, slot, name, quote, source, since: today, until, ended: None, is_locked: false, asked });
    Memory { facts: newest(facts), gone: gone.into_iter().filter(|gone| !marks.contains(&gone.mark)).collect(), last_id: id }
}

/// Without the oldest if they are more than anybody tells.
pub(super) fn newest(facts: Vec<Fact>) -> Vec<Fact> {
    let surplus = facts.len().saturating_sub(MOST_FACTS);
    let oldest: Vec<u32> = facts.iter().filter(|fact| !fact.is_locked).take(surplus).map(|fact| fact.id).collect();
    facts.into_iter().filter(|fact| !oldest.contains(&fact.id)).collect()
}

/// The memory once these are no longer true. What was only counted has no past worth keeping.
pub fn ended(memory: &Memory, ids: &[u32], today: Date) -> Memory {
    let is_over = |fact: &Fact| ids.contains(&fact.id) && !fact.is_locked;
    let after = |fact: &Fact| if is_over(fact) && fact.ended.is_none() { Fact { ended: Some(today), ..fact.clone() } } else { fact.clone() };
    Memory { facts: memory.facts.iter().filter(|fact| !is_over(fact) || fact.source != Source::Counted).map(after).collect(), ..memory.clone() }
}

/// The memory without these and without what they replaced. Nothing of their words stays in it, also not behind a sentence
/// about something else that was learned from the same words.
pub fn forgotten(memory: &Memory, ids: &[u32], today: Date) -> Memory {
    // who throws away what is over anyway has nothing against what is true now
    let chosen: Vec<&Fact> = memory.facts.iter().filter(|fact| ids.contains(&fact.id) && is_live(fact, today)).collect();
    let Traces { names, things } = traces(&chosen);
    let speaks_of_it = |fact: &Fact| names.iter().chain(&things).any(|word| says(&fact.text, word));
    let is_history = |fact: &Fact| !is_live(fact, today) && (speaks_of_it(fact) || chosen.iter().any(|gone| is_about_the_same(gone, fact.slot.as_deref(), fact.name.as_ref())));
    let (gone, kept): (Vec<&Fact>, Vec<&Fact>) = memory.facts.iter().partition(|fact| ids.contains(&fact.id) || is_history(fact));
    let Traces { names, things } = traces(&gone);
    // whom he means by a word is known for as long as a sentence that he can see says it
    let lost: Vec<&String> = names.iter().chain(&things).filter(|word| !kept.iter().any(|fact| says(&fact.text, word))).collect();
    let is_from_there = |fact: &Fact| fact.source != Source::Counted && (lost.iter().any(|word| says(&fact.quote, word)) || gone.iter().any(|gone| is_one_sentence(&gone.quote, &fact.quote)));
    let is_lost_word = |word: &String| lost.iter().any(|lost| says(word, lost) || (word.split_whitespace().any(is_proper) && says(lost, word)));
    let cleaned = |fact: &&Fact| Fact {
        name: fact.name.clone().filter(|name| !lost.contains(&&name.means)),
        slot: fact.slot.clone().filter(|slot| !lost.iter().any(|word| says(slot, word))),
        quote: if is_from_there(fact) { String::new() } else { fact.quote.clone() },
        asked: fact.asked.iter().filter(|word| !is_lost_word(word)).cloned().collect(),
        ..(*fact).clone()
    };
    let until = today.saturating_add(DAYS_TO_GO.days());
    let marks = chosen.iter().flat_map(|fact| marks(fact.slot.as_deref(), fact.name.as_ref(), &fact.text)).map(|mark| Gone { mark, until });
    Memory { facts: kept.iter().map(cleaned).collect(), gone: memory.gone.iter().cloned().chain(marks).collect(), last_id: memory.last_id }
}

/// Whether one of these is a part of the other. "Anneme" alone is in many sentences.
pub fn is_one_sentence(a: &str, b: &str) -> bool {
    let (a, b) = (fold(a), fold(b));
    let (part, whole) = if a.len() < b.len() { (a, b) } else { (b, a) };
    part.split_whitespace().count() > 2 && whole.contains(&part)
}

/// The memory after the owner wrote one of its sentences anew. A name that the sentence does not say any more is wrong. The old sentence is gone, so that a phone which
/// has it still knows that it is not true, also before anybody has found out what the new one is about.
pub fn changed(memory: &Memory, id: u32, text: &str, today: Date) -> Memory {
    let rewritten = |fact: &Fact| Fact {
        text: text.to_owned(),
        name: fact.name.clone().filter(|name| says(text, &name.means)),
        quote: String::new(),
        asked: Vec::new(),
        source: Source::Written,
        since: today,
        ..fact.clone()
    };
    let old = memory.facts.iter().filter(|fact| fact.id == id && fact.text != text).map(|fact| Gone { mark: mark_of(&fact.text), until: today.saturating_add(DAYS_TO_GO.days()) });
    let gone = memory.gone.iter().filter(|gone| gone.mark != mark_of(text)).cloned().chain(old).collect();
    Memory { facts: memory.facts.iter().map(|fact| if fact.id == id { rewritten(fact) } else { fact.clone() }).collect(), gone, ..memory.clone() }
}

/// The memory once it is known what a sentence is about that the owner wrote anew. What was known about that is over.
pub fn understood(memory: &Memory, id: u32, new: &New, today: Date) -> Memory {
    let meaning = |fact: &Fact| Fact {
        slot: new.slot.clone().or(fact.slot.clone()),
        name: new.name.clone().or(fact.name.clone()),
        asked: if new.asked.is_empty() { fact.asked.clone() } else { new.asked.clone() },
        until: new.until,
        ..fact.clone()
    };
    let rivals: Vec<u32> = memory.facts.iter().filter(|fact| fact.id != id && is_live(fact, today) && is_about_the_same(fact, new.slot.as_deref(), new.name.as_ref())).map(|fact| fact.id).collect();
    let Memory { facts, gone, last_id } = ended(memory, &rivals, today);
    Memory { facts: facts.iter().map(|fact| if fact.id == id { meaning(fact) } else { fact.clone() }).collect(), gone, last_id }
}

/// Whether this fact still needs search words of its own. Names and default apps are told anyway, and guesses are recounted every day.
pub fn needs_asked(fact: &Fact, today: Date) -> bool {
    is_live(fact, today) && fact.source != Source::Counted && !is_always_told(fact) && fact.asked.is_empty()
}

/// The memory once old facts that had no search words of their own have been given some.
pub fn with_asked(memory: &Memory, additions: &[(u32, Vec<String>)], today: Date) -> Memory {
    let after = |fact: &Fact| match additions.iter().find(|(id, words)| *id == fact.id && !words.is_empty()) {
        Some((_, words)) if is_live(fact, today) && fact.source != Source::Counted && fact.asked.is_empty() => Fact { asked: words.clone(), ..fact.clone() },
        _ => fact.clone(),
    };
    Memory { facts: memory.facts.iter().map(after).collect(), ..memory.clone() }
}

pub fn locked(memory: &Memory, id: u32, is_locked: bool) -> Memory {
    Memory { facts: memory.facts.iter().map(|fact| if fact.id == id { Fact { is_locked, ..fact.clone() } } else { fact.clone() }).collect(), ..memory.clone() }
}

/// The memory with what was counted today instead of what was counted before.
pub fn recounted(memory: &Memory, counts: &[New], today: Date) -> Memory {
    let after = |fact: &Fact| match counts.iter().find(|new| says_the_same(fact, new)) {
        _ if fact.source != Source::Counted => Some(fact.clone()),
        // it still holds, for today's reason
        Some(new) => Some(Fact { quote: new.quote.clone(), ..fact.clone() }),
        None => fact.is_locked.then(|| fact.clone()),
    };
    let kept = Memory { facts: memory.facts.iter().filter_map(after).collect(), ..memory.clone() };
    counts.iter().fold(kept, |memory, new| learned(&memory, new, today))
}

/// The memory once the owner does not want this app counted.
pub fn shunning(memory: &Memory, app: &str, today: Date) -> Memory {
    let gone = Gone { mark: mark("app", app), until: today.saturating_add(DAYS_TO_GO.days()) };
    Memory { gone: memory.gone.iter().cloned().chain([gone]).collect(), ..memory.clone() }
}

pub fn is_shunned(memory: &Memory, app: &str, today: Date) -> bool {
    let mark = mark("app", app);
    memory.gone.iter().any(|gone| gone.mark == mark && gone.until >= today)
}

/// The memory without what has been over for long.
pub fn tidied(memory: &Memory, today: Date) -> Memory {
    let is_recent = |day: Date| day.saturating_add(DAYS_TO_GO.days()) >= today;
    let is_kept = |fact: &&Fact| is_live(fact, today) || fact.ended.or(fact.until).is_some_and(is_recent);
    Memory { facts: memory.facts.iter().filter(is_kept).cloned().collect(), gone: memory.gone.iter().filter(|gone| gone.until >= today).cloned().collect(), last_id: memory.last_id }
}

/// What has ceased to hold by itself since it was asked last.
pub fn expired(facts: &[Fact], last: Option<Date>, today: Date) -> Vec<&Fact> {
    let is_over_since = |until: Date| until < today && last.is_none_or(|last| until >= last);
    facts.iter().filter(|fact| fact.ended.is_none() && fact.until.is_some_and(is_over_since)).collect()
}

/// By what whatever was known before and is not any more is found, however it got lost. What somebody still says is not: a
/// fact in other words, or his new boss.
pub fn lost(before: &Memory, after: &Memory, today: Date) -> Traces {
    let live = |memory: &Memory| memory.facts.iter().filter(|fact| is_live(fact, today)).cloned().collect::<Vec<Fact>>();
    let (before, after) = (live(before), live(after));
    let is_still_known = |old: &&Fact| after.iter().any(|fact| fact.id == old.id && fact.name == old.name && (fact.name.is_some() || fact.text == old.text));
    let Traces { names, things } = traces(&before.iter().filter(|old| !is_still_known(old)).collect::<Vec<_>>());
    let is_said = |word: &String| after.iter().any(|fact| says(&fact.text, word) || fact.name.as_ref().is_some_and(|name| says(&name.said, word) || says(&name.means, word)));
    let unsaid = |words: Vec<String>| words.into_iter().filter(|word| !is_said(word)).collect();
    Traces { names: unsaid(names), things: unsaid(things) }
}

fn mark(kind: &str, words: &str) -> String {
    Sha256::digest(format!("{kind}:{words}")).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Of this very sentence, whatever it is about.
pub(super) fn mark_of(text: &str) -> String {
    mark("text", &fold(text))
}

pub(super) fn marks(slot: Option<&str>, name: Option<&Name>, text: &str) -> Vec<String> {
    let slot = slot.map(slot_words).filter(|words| !words.is_empty()).map(|words| mark("slot", &words.join(" ")));
    // "anne" and "annem" are one
    let name = name.map(|name| endings::words(&name.said).join(" ")).map(|said| mark("name", said.strip_suffix('m').unwrap_or(&said)));
    let marks: Vec<String> = slot.into_iter().chain(name).collect();
    if marks.is_empty() { vec![mark_of(text)] } else { marks }
}

// Telling and finding

pub fn is_proper(name: &str) -> bool {
    name.starts_with(char::is_uppercase)
}

/// The names that count: what was only guessed does not decide whom something is sent to.
pub fn names(facts: &[Fact], today: Date) -> Vec<Name> {
    facts.iter().filter(|fact| is_live(fact, today) && fact.source != Source::Counted).filter_map(|fact| fact.name.clone()).collect()
}

/// What the phone calls somebody or something the owner calls `said`, with or without an ending.
pub fn meant<'a>(names: &'a [Name], said: &str) -> Option<&'a str> {
    let said = endings::words(said);
    let is_it = |name: &&Name| endings::is_form_of(&said, &endings::words(&name.said), is_proper(&name.said));
    names.iter().filter(is_it).max_by_key(|name| name.said.len()).map(|name| name.means.as_str())
}

// What a fact has to say about a request

/// The names in a fact besides the one the phone has for somebody he calls otherwise.
fn other_names(fact: &Fact) -> Vec<String> {
    proper_names(&fact.text).into_iter().filter(|word| fact.name.as_ref().is_none_or(|name| fold(&name.means) != fold(word))).collect()
}

/// The words by which he speaks of it himself: "annem", but not "Fatma Hanım".
fn own_words(fact: &Fact) -> Vec<String> {
    let means = fact.name.as_ref().map(|name| endings::words(&name.means)).unwrap_or_default();
    face(fact).into_iter().filter(|word| !means.iter().any(|other| endings::is_same_word(word, other))).collect()
}

fn has_word(words: &[String], word: &str) -> bool {
    words.iter().any(|other| endings::is_same_word(word, other))
}

/// Whether one of these words, as `endings::words` gives them, speaks of it.
pub fn is_about(fact: &Fact, words: &[String]) -> bool {
    own_words(fact).iter().any(|word| has_word(words, word))
}

/// What he has said himself about somebody or something that a sentence speaks of.
pub fn about<'a>(facts: &'a [Fact], said: &str, today: Date) -> Vec<&'a Fact> {
    let words = endings::words(said);
    facts.iter().filter(|fact| is_live(fact, today) && fact.source != Source::Counted && is_about(fact, &words)).collect()
}

/// What a fact adds to a request that speaks of it: Instagram to "Elif'e yoldayım yaz". `None` if it adds nothing, and if
/// the pattern of a habit speaks of it, too, because then the habit is for her alone.
pub fn unsaid(fact: &Fact, said: &str, pattern: &str) -> Option<Vec<String>> {
    let (words, literal) = (endings::words(said), endings::words(pattern));
    let (named, others): (Vec<String>, Vec<String>) = own_words(fact).into_iter().partition(|word| has_word(&words, word));
    let names = other_names(fact);
    let unsaid = if names.is_empty() { others } else { names.into_iter().filter(|name| !says(said, name)).collect() };
    (!unsaid.is_empty() && named.iter().any(|word| !has_word(&literal, word))).then_some(unsaid)
}

/// Writing to somebody and calling him, by the words that a fact begins them with and those of a request.
type Deeds = [(Vec<String>, Vec<String>); 2];

fn deeds(texts: [(&str, &str); 2]) -> Deeds {
    texts.map(|(told, asked)| (endings::words(told), endings::words(asked)))
}

static DEEDS: LazyLock<Deeds> = LazyLock::new(|| deeds([("yaz gönder ilet mesaj", "yaz gönder ilet yolla mesaj at"), ("aran aram arıyor telefon görüntülü", "ara telefon")]));
static DEEDS_IN_ENGLISH: LazyLock<Deeds> = LazyLock::new(|| deeds([("write written text message email send sent", "write text message email send tell"), ("call phone facetime", "call phone facetime ring")]));

/// Whether a fact says how to do what is asked for: both are about writing to somebody, or both about calling.
pub fn is_same_deed(fact: &Fact, said: &str) -> bool {
    let known = endings::words(&fact.text);
    let is_told = |verbs: &[String]| known.iter().any(|word| verbs.iter().any(|verb| word.starts_with(verb.as_str())));
    let is_asked = |orders: &[String]| endings::words(said).iter().any(|word| orders.iter().any(|order| endings::is_order(word, order)));
    let deeds = match Language::now() {
        Language::Turkish => &DEEDS,
        Language::English => &DEEDS_IN_ENGLISH,
    };
    deeds.iter().any(|(told, asked)| is_told(told) && is_asked(asked))
}

/// Whether a habit goes by this fact: it says or does all names in it, or if there are none, one of its words.
pub fn is_heeded(fact: &Fact, pattern: &str, lines: &str) -> bool {
    let names: Vec<String> = proper_names(&fact.text).into_iter().chain(fact.name.as_ref().map(|name| name.means.clone())).collect();
    if !names.is_empty() {
        return names.iter().all(|name| says(pattern, name) || says(lines, name));
    }
    let (said, done) = (endings::words(pattern), endings::words(lines));
    own_words(fact).iter().any(|word| !has_word(&said, word) && has_word(&done, word))
}

/// Whether a sentence says this name, as in "Foodora'yı aç" or "Foodorayı aç".
pub fn says(sentence: &str, name: &str) -> bool {
    let (sentence, words) = (endings::words(sentence), endings::words(name));
    !words.is_empty() && sentence.windows(words.len()).any(|part| endings::is_form_of(part, &words, is_proper(name)))
}

/// Say little about what a request is about.
static COMMON: LazyLock<Vec<String>> = LazyLock::new(|| {
    endings::words(
        "bir bana beni sana seni ve veya için ile mi mı mu mü misin mısın musun müsün var yok ne nasıl hangi kaç kim nerede aç kapat göster söyle yaz oku çal bul ara ver al \
         git gönder sil koy ekle ayarla olsun lütfen en son yeni bugün yarın şimdi hemen de da ki bu şu o hep artık sonra önce gibi kadar çok daha her hiç şey olarak \
         kullanıyorsun istiyorsun istemiyorsun yazılıyor ediyorsun içiyorsun dediğin dediğinde deyince kastediyorsun kişi rehberde uygulama uygulaması uygulamasını kullanırsın istersin",
    )
});

static COMMON_IN_ENGLISH: LazyLock<Vec<String>> = LazyLock::new(|| {
    endings::words(
        "a an the i me my mine you your yours it its he him his she her they them their we us our this that these those and or but for with to of in on at by from as is are was be been do does did \
         have has had not no yes what which who whom where when how why much many there here open close show tell say write read play find search call get give send delete put add set turn make please \
         last new now today tomorrow then always never ever only just also too more most very every any some all like want wants wanted would could should can will use uses using used mean means meant \
         called person contact contacts app apps if so than about into out up down off",
    )
});

fn is_common(word: &String) -> bool {
    match Language::now() {
        Language::Turkish => COMMON.contains(word),
        Language::English => COMMON_IN_ENGLISH.contains(word),
    }
}

pub fn telling_words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = endings::words(text).into_iter().filter(|word| word.len() > 1 && !is_common(word)).collect();
    words.sort_unstable();
    words.dedup();
    words
}

/// The words by which a fact can be found.
pub fn face(fact: &Fact) -> Vec<String> {
    let name = fact.name.as_ref().map(|name| format!("{} {}", name.said, name.means)).unwrap_or_default();
    telling_words(&format!("{} {name}", fact.text))
}

/// What of `asked` finds the fact besides its own words. Of a short name all words have to be said: "king" alone is no "Burger King".
fn hints(fact: &Fact, face: &[String]) -> Vec<Vec<String>> {
    let mut hints: Vec<Vec<String>> = fact
        .asked
        .iter()
        .map(|entry| telling_words(entry))
        .filter(|words| !words.is_empty() && (words.len() > 1 || words[0].len() >= 3) && words.iter().any(|word| word.len() >= 3) && !words.iter().all(|word| has_word(face, word)))
        .collect();
    hints.sort_unstable();
    hints.dedup();
    hints
}

/// How well each of these, its own words and its search words, fits a sentence. Zero has nothing to do with it; a word that many have in common says little.
fn scores(faces: &[(Vec<String>, Vec<Vec<String>>)], said: &str) -> Vec<f64> {
    let words = telling_words(said);
    let mut scores = vec![0.0; faces.len()];
    for word in &words {
        let in_face = |face: &[String]| has_word(face, word);
        let in_hints = |hints: &[Vec<String>]| hints.iter().any(|hint| has_word(hint, word) && hint.iter().all(|part| has_word(&words, part)));
        // which of them answer to it, and whether with a word of their own
        let hits: Vec<(usize, bool)> = faces.iter().enumerate().filter_map(|(at, (face, hints))| if in_face(face) { Some((at, true)) } else { in_hints(hints).then_some((at, false)) }).collect();
        let weight = (faces.len() as f64 / (1.0 + hits.len() as f64) + 1.0).ln();
        for (at, is_direct) in &hits {
            scores[*at] += match is_direct {
                true => weight / (4.0 + faces[*at].0.len() as f64).sqrt(),
                false if hits.len() <= MOST_SHARING => weight * ASKED_WEIGHT,
                false => 0.0,
            };
        }
    }
    scores
}

/// Whom he means and which app he uses instead of another. Which request needs that cannot be told from its words.
pub fn is_always_told(fact: &Fact) -> bool {
    fact.name.is_some() || is_app_slot(fact)
}

/// How the slot begins under which it is known when he opens an app.
pub const ROUTINE: &str = "routine";

pub fn is_app_slot(fact: &Fact) -> bool {
    fact.slot.as_deref().is_some_and(|slot| !slot.starts_with(ROUTINE) && fold(slot).contains(" app "))
}

/// What is worth telling with a request. It is not everything: what a task does not need makes a model worse, and is
/// nobody's business.
pub fn fitting<'a>(facts: &'a [Fact], said: &str, today: Date) -> Vec<&'a Fact> {
    // when he opens which app is for himself to see
    let live: Vec<&Fact> = facts.iter().filter(|fact| is_live(fact, today) && (fact.source != Source::Counted || is_app_slot(fact))).collect();
    let faces: Vec<(Vec<String>, Vec<Vec<String>>)> = live
        .iter()
        .map(|fact| {
            let face = face(fact);
            let hints = hints(fact, &face);
            (face, hints)
        })
        .collect();
    let mut scored: Vec<(f64, &Fact)> = scores(&faces, said).into_iter().zip(live).collect();
    scored.sort_by(|(a, fact), (b, other)| b.total_cmp(a).then(other.id.cmp(&fact.id)));
    let (always, others): (Vec<_>, Vec<_>) = scored.into_iter().partition(|(_, fact)| is_always_told(fact));
    let found = others.into_iter().filter(|(score, _)| *score > 0.0).take(MOST_FOUND);
    always.into_iter().take(MOST_ALWAYS_TOLD).chain(found).map(|(_, fact)| fact).collect()
}

/// How a fact is told to a model.
pub fn as_told(fact: &Fact) -> String {
    let name = fact.name.as_ref().filter(|name| !says(&fact.text, &name.means)).map(|name| format!(" ({}: {})", name.said, name.means)).unwrap_or_default();
    let doubt = if fact.source == Source::Counted { " (only counted, he never said so)" } else { "" };
    format!("{}{name}{doubt}", fact.text)
}

// What is left of a fact elsewhere

/// By what the traces of a fact are found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Traces {
    /// Whoever says one of these speaks of what is gone.
    pub names: Vec<String>,
    /// Came from the fact only where the owner did not say it himself, as Spotify in "müzik aç".
    pub things: Vec<String>,
}

pub fn traces(facts: &[&Fact]) -> Traces {
    let names = facts.iter().filter_map(|fact| fact.name.as_ref()).flat_map(|name| [name.said.clone(), name.means.clone()]).collect();
    // "Kahveyi sütlü içiyorsun" names nobody, and what is done because of it says "sütlü"
    let things = |fact: &Fact| {
        let named = proper_names(&fact.text);
        if named.is_empty() { telling_words(&fact.text) } else { named }
    };
    Traces { names, things: facts.iter().filter(|fact| fact.name.is_none()).flat_map(|fact| things(fact)).collect() }
}

/// "Google Haritalar" in "Yol tarifi için Google Haritalar kullanıyorsun."
pub fn proper_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut is_going_on = false;
    for (at, piece) in text.split_whitespace().enumerate() {
        let has_apostrophe = piece.contains(['\'', '’']);
        let bare = piece.split(['\'', '’']).next().unwrap_or_default().trim_matches(|c: char| !c.is_alphanumeric());
        // every sentence begins with a capital
        let is_name = is_proper(bare) && (at > 0 || has_apostrophe);
        match names.last_mut() {
            Some(last) if is_name && is_going_on => *last += &format!(" {bare}"),
            _ if is_name => names.push(bare.to_owned()),
            _ => {}
        }
        is_going_on = is_name && !has_apostrophe && !piece.ends_with([',', '.', ';', ':']);
    }
    names
}

// What is never kept

/// Passwords and codes, and the numbers of cards, accounts, papers and telephones. Which app keeps his passwords is a slot
/// of its own and no password.
pub fn is_secret(text: &str, slot: Option<&str>) -> bool {
    const KEEPERS: [&str; 5] = ["app", "manager", "password", "passwords", "vault"];
    const DIGITS: Both = both("sıfır bir iki üç dört beş altı yedi sekiz dokuz", "zero one two three four five six seven eight nine");
    const SECRETS: Both = both("şifre parola password pin", "password passcode passphrase pin");
    let digits = endings::words(DIGITS.now());
    let words = endings::words(text);
    let is_about_keeper = slot.map(slot_words).is_some_and(|slot| !slot.is_empty() && slot.iter().all(|word| KEEPERS.contains(&word.as_str())));
    let speaks_of_password = endings::words(SECRETS.now()).iter().any(|secret| words.iter().any(|word| word == secret || (secret.len() > 3 && endings::is_same_word(word, secret))));
    // "dört sekiz iki bir" is a number, "iki üç gün" is none
    let is_spelled_out = words.windows(3).any(|three| three.iter().all(|word| digits.contains(word)));
    (speaks_of_password && !is_about_keeper) || is_spelled_out || conceal::without_numbers(text, false) != text || longest_number(text) >= 7
}

/// How many digits stand in a row, single spaces and dashes between them left out. "2026-12-25" is a day and no number.
pub(super) fn longest_number(text: &str) -> usize {
    let runs = text.split(|c: char| !c.is_ascii_digit() && !matches!(c, ' ' | '-' | '\u{a0}')).flat_map(|run| run.split("  "));
    let digits = |run: &str| run.chars().filter(char::is_ascii_digit).count();
    runs.filter(|run| run.trim().parse::<Date>().is_err()).map(digits).max().unwrap_or(0)
}

#[cfg(test)]
#[path = "../../tests/forty/mod.rs"]
mod forty;

#[cfg(test)]
mod tests {
    use super::forty::FORTY;
    use super::*;

    fn day(text: &str) -> Date {
        text.parse().unwrap_or_default()
    }

    fn new(text: &str, slot: &str, name: Option<(&str, &str)>) -> New {
        let name = name.map(|(said, means)| Name { said: said.into(), means: means.into() });
        New { text: text.into(), slot: (!slot.is_empty()).then(|| slot.into()), name, quote: text.to_lowercase(), source: Source::Said, until: None, is_on_purpose: true, asked: Vec::new() }
    }

    const TODAY: &str = "2026-12-25";

    fn memory(news: &[New]) -> Memory {
        news.iter().fold(Memory::default(), |memory, new| learned(&memory, new, day(TODAY)))
    }

    fn texts(facts: &[&Fact]) -> Vec<String> {
        facts.iter().map(|fact| fact.text.clone()).collect()
    }

    fn live(memory: &Memory) -> Vec<String> {
        texts(&memory.facts.iter().filter(|fact| is_live(fact, day(TODAY))).collect::<Vec<_>>())
    }

    #[test]
    fn one_thing_has_one_value() {
        let before = memory(&[new("Müzik için Apple Music kullanıyorsun.", "music app", None), new("Kahveyi sütlü içiyorsun.", "coffee", None)]);
        let after = learned(&before, &new("Müzik için Spotify kullanıyorsun.", "default music app", None), day(TODAY));
        assert_eq!(live(&after), ["Kahveyi sütlü içiyorsun.", "Müzik için Spotify kullanıyorsun."]);
        // the old one is kept for a while and told to nobody
        assert_eq!(after.facts[0].ended, Some(day(TODAY)));
        assert!(!texts(&fitting(&after.facts, "müzik aç", day(TODAY))).contains(&"Müzik için Apple Music kullanıyorsun.".to_owned()));
        assert_eq!(tidied(&after, day("2027-01-24")).facts.len(), 3);
        assert_eq!(tidied(&after, day("2027-01-25")).facts.len(), 2);
        // the same again changes nothing, and several things without a slot live side by side
        assert_eq!(learned(&after, &new("Müzik için Spotify kullanıyorsun.", "music app", None), day(TODAY)), after);
        assert_eq!(live(&memory(&[new("Arabanı P3'e bıraktın.", "", None), new("Berberin Salon Tukka.", "", None)])).len(), 2);
    }

    #[test]
    fn nobody_is_two_people() {
        let before = memory(&[new("Annem dediğin kişi Fatma Hanım.", "mother contact", Some(("anne", "Fatma Hanım")))]);
        let after = learned(&before, &new("Annem dediğin kişi Fatma Yılmaz.", "annem", Some(("annem", "Fatma Yılmaz"))), day(TODAY));
        assert_eq!(names(&after.facts, day(TODAY)), [Name { said: "annem".into(), means: "Fatma Yılmaz".into() }]);
        // more about the same person does not replace who she is
        let more = learned(&before, &new("Annene hep WhatsApp'tan yazılıyor.", "mother messaging", Some(("annem", "Fatma Hanım"))), day(TODAY));
        assert_eq!(live(&more).len(), 2);
    }

    #[test]
    fn what_he_said_counts_more_than_what_was_counted() {
        let counted = |text: &str| New { source: Source::Counted, is_on_purpose: false, ..new(text, "music app", None) };
        let guessed = recounted(&Memory::default(), &[counted("Müzik için çoğunlukla Spotify açıyorsun.")], day(TODAY));
        let said = learned(&guessed, &new("Müzik için Deezer kullanıyorsun.", "music app", None), day(TODAY));
        assert_eq!(live(&said), ["Müzik için Deezer kullanıyorsun."]);
        assert_eq!(said.facts.len(), 1, "a guess leaves nothing behind");
        assert_eq!(live(&recounted(&said, &[counted("Müzik için çoğunlukla Spotify açıyorsun.")], day(TODAY))), ["Müzik için Deezer kullanıyorsun."]);
        // a new count takes the place of the old one, and what does not hold any more goes
        let other = recounted(&guessed, &[counted("Müzik için çoğunlukla Müzik açıyorsun.")], day(TODAY));
        assert_eq!(live(&other), ["Müzik için çoğunlukla Müzik açıyorsun."]);
        assert_eq!(live(&recounted(&guessed, &[], day(TODAY))).len(), 0);
        assert_eq!(live(&recounted(&locked(&guessed, 1, true), &[], day(TODAY))).len(), 1);
        // what still holds is there for today's reason
        let evidence = New { quote: "son 7 günde 6 gün, 20 kez".into(), ..counted("Müzik için çoğunlukla Spotify açıyorsun.") };
        assert_eq!(recounted(&guessed, &[evidence], day(TODAY)).facts.iter().map(|fact| (fact.id, fact.quote.as_str())).collect::<Vec<_>>(), [(1, "son 7 günde 6 gün, 20 kez")]);
        // a guess says that it is one, and names nobody
        assert!(as_told(&guessed.facts[0]).contains("only counted"));
    }

    #[test]
    fn agreeing_to_one_step_does_not_change_what_he_said() {
        let said = new("Annem dediğin kişi Fatma Hanım.", "mother", Some(("annem", "Fatma Hanım")));
        let agreed = New { source: Source::Confirmed, is_on_purpose: false, ..new("Annem dediğin kişi Anne Teyze.", "mother", Some(("annem", "Anne Teyze"))) };
        assert_eq!(names(&memory(&[said.clone(), agreed.clone()]).facts, day(TODAY))[0].means, "Fatma Hanım");
        assert_eq!(names(&memory(&[agreed, said]).facts, day(TODAY))[0].means, "Fatma Hanım");
    }

    #[test]
    fn throwing_away_what_is_over_says_nothing_about_what_is_true() {
        let coffee = |text: &str| new(text, "coffee", None);
        let changed = memory(&[coffee("Kahveyi sütsüz içiyorsun."), coffee("Kahveyi sütlü içiyorsun.")]);
        let tidy = forgotten(&changed, &[1], day(TODAY));
        assert_eq!(live(&tidy), ["Kahveyi sütlü içiyorsun."]);
        let in_passing = New { is_on_purpose: false, ..coffee("Kahveyi şekerli içiyorsun.") };
        assert_eq!(live(&learned(&tidy, &in_passing, day(TODAY))), ["Kahveyi şekerli içiyorsun."]);
    }

    #[test]
    fn what_he_locked_stays_as_it_is() {
        let before = locked(&memory(&[new("Müzik için Spotify kullanıyorsun.", "music app", None)]), 1, true);
        assert_eq!(learned(&before, &new("Müzik için Deezer kullanıyorsun.", "music app", None), day(TODAY)), before);
        assert_eq!(ended(&before, &[1], day(TODAY)), before);
    }

    #[test]
    fn what_is_forgotten_is_gone_and_stays_away() {
        let mother = new("Annem dediğin kişi Fatma Hanım.", "mother contact", Some(("annem", "Fatma Hanım")));
        let earlier = memory(&[new("Annem dediğin kişi Fatma Yılmaz.", "mother contact", Some(("annem", "Fatma Yılmaz"))), mother.clone(), new("Kahveyi sütlü içiyorsun.", "coffee", None)]);
        let after = forgotten(&earlier, &[2], day(TODAY));
        let file = serde_json::to_string(&after).unwrap_or_default().to_lowercase();
        for word in ["fatma", "anne", "mother", "yılmaz"] {
            assert!(!file.contains(word), "{word} is still in {file}");
        }
        assert_eq!(live(&after), ["Kahveyi sütlü içiyorsun."]);
        // it does not come back in passing, but at once if he wants it, and not under its old number
        let in_passing = New { is_on_purpose: false, slot: Some("mom".into()), name: Some(Name { said: "anne".into(), means: "Fatma Hanım".into() }), ..mother.clone() };
        assert_eq!(learned(&after, &in_passing, day("2027-01-24")), after);
        assert_eq!(live(&learned(&after, &in_passing, day("2027-01-25"))).len(), 2);
        assert_eq!(learned(&after, &mother, day(TODAY)).facts.last().map(|fact| fact.id), Some(4));
        assert_eq!(lost(&earlier, &after, day(TODAY)).names, ["annem", "Fatma Hanım"]);
    }

    #[test]
    fn a_sentence_that_was_rewritten_loses_a_name_it_does_not_say() {
        let before = memory(&[new("Annem dediğin kişi Fatma Hanım.", "mother contact", Some(("annem", "Fatma Hanım")))]);
        let same = changed(&before, 1, "Annem Fatma Hanım'dır, WhatsApp'tan yazılır.", day(TODAY));
        assert_eq!((same.facts[0].source, names(&same.facts, day(TODAY)).len()), (Source::Written, 1));
        assert_eq!(lost(&before, &same, day(TODAY)), Traces::default());
        let other = changed(&before, 1, "Annem dediğin kişi Fatma Yılmaz.", day(TODAY));
        assert_eq!(names(&other.facts, day(TODAY)), []);
        // she is still spoken of, only not under this name
        assert_eq!(lost(&before, &other, day(TODAY)).names, ["Fatma Hanım"]);
        let again = learned(&memory(&[new("Müzik için Spotify kullanıyorsun.", "music app", None)]), &new("Müziği Spotify'dan dinliyorsun.", "music app", None), day(TODAY));
        assert_eq!(lost(&memory(&[new("Müzik için Spotify kullanıyorsun.", "music app", None)]), &again, day(TODAY)), Traces::default());
        // not even the words it was learned from still say it
        assert!(!serde_json::to_string(&other).unwrap_or_default().contains("Hanım"));
        let name = Name { said: "annem".into(), means: "Fatma Yılmaz".into() };
        assert_eq!(names(&understood(&other, 1, &new("Annem dediğin kişi Fatma Yılmaz.", "", Some(("annem", "Fatma Yılmaz"))), day(TODAY)).facts, day(TODAY)), [name]);
        // a sentence that speaks of something else now takes the place of what was known about that
        let both = memory(&[new("Müzik için Spotify kullanıyorsun.", "music app", None), new("Podcast için Overcast kullanıyorsun.", "podcast app", None)]);
        let podcast = new("Podcast için Pocket Casts kullanıyorsun.", "podcast app", None);
        let moved = understood(&changed(&both, 1, &podcast.text, day(TODAY)), 1, &podcast, day(TODAY));
        assert_eq!(live(&moved), ["Podcast için Pocket Casts kullanıyorsun."]);
        // what holds for a while does so until it is known that the new sentence says otherwise
        let week = New { until: Some(day("2026-12-27")), ..new("Bu hafta Helsinki'desin.", "", None) };
        let tampere = changed(&memory(&[week]), 1, "Tampere'de oturuyorsun.", day(TODAY));
        assert_eq!(tampere.facts[0].until, Some(day("2026-12-27")));
        assert_eq!(understood(&tampere, 1, &new("Tampere'de oturuyorsun.", "home", None), day(TODAY)).facts[0].until, None);
    }

    #[test]
    fn nothing_of_what_is_forgotten_hides_behind_something_else() {
        let both = "annem dediğim rehberde Fatma Hanım diye kayıtlı, ona hep WhatsApp'tan yaz";
        let learned_from = |quote: &str, new: New| New { quote: quote.into(), ..new };
        let before = memory(&[
            learned_from(both, new("Annem dediğin kişi Fatma Hanım.", "mother contact", Some(("annem", "Fatma Hanım")))),
            learned_from(both, new("Annene hep WhatsApp'tan yazılıyor.", "mother messaging", Some(("annem", "Fatma Hanım")))),
            learned_from("Fatma Hanım'a mesaj yazarken nokta koyma", new("Mesajlarının sonunda nokta istemiyorsun.", "", None)),
            learned_from("kahveyi sütlü severim", new("Kahveyi sütlü içiyorsun.", "coffee", None)),
        ]);
        let after = forgotten(&before, &[1], day(TODAY));
        let file = serde_json::to_string(&after).unwrap_or_default();
        assert!(!file.contains("Fatma") && file.contains("sütlü severim"), "{file}");
        assert_eq!((names(&after.facts, day(TODAY)), after.facts.len()), (Vec::new(), 3));
        // who she is stays known when only the way to write to her is forgotten
        let after = forgotten(&before, &[2], day(TODAY));
        assert_eq!(names(&after.facts, day(TODAY)).len(), 1);
        assert!(!serde_json::to_string(&after).unwrap_or_default().contains("WhatsApp"));
        // what is over goes, too, if it speaks of it
        let moved = memory(&[new("Fatma Hanım'a SMS yazılıyor.", "messaging", None), new("Herkese WhatsApp'tan yazılıyor.", "messaging", None), new("Annem dediğin kişi Fatma Hanım.", "mother contact", Some(("annem", "Fatma Hanım")))]);
        assert_eq!(texts(&forgotten(&moved, &[3], day(TODAY)).facts.iter().collect::<Vec<_>>()), ["Herkese WhatsApp'tan yazılıyor."]);
    }

    #[test]
    fn names_are_understood_with_their_endings() {
        let names = [("annem", "Fatma Hanım"), ("Ahmet", "Ahmet Kaya"), ("Ahmet Usta", "Ahmet Demir"), ("müşteri grubu", "Oulu Bakım"), ("karga", "Foodora")];
        let names: Vec<Name> = names.iter().map(|(said, means)| Name { said: (*said).into(), means: (*means).into() }).collect();
        for (said, expected) in [
            ("annem", Some("Fatma Hanım")),
            ("Anneme", Some("Fatma Hanım")),
            ("annemle", Some("Fatma Hanım")),
            ("Ahmet", Some("Ahmet Kaya")),
            ("Ahmet Usta", Some("Ahmet Demir")),
            ("müşteri grubuna", Some("Oulu Bakım")),
            ("kargayı", Some("Foodora")),
            ("Ahmet Amca", None),
            ("annesi", None),
            ("Fatma Hanım", None),
            ("kargo", None),
            ("", None),
        ] {
            assert_eq!(meant(&names, said), expected, "{said}");
        }
        assert!(says("kuzenim Ahmet Kaya'yı kastediyorum", "Ahmet Kaya") && says("karga dersem Foodorayı aç", "Foodora") && !says("Ahmet'i ara", "Ahmet Kaya") && !says("ara", ""));
    }

    /// The same invented person as in the tests with the real Claude.
    fn forty() -> Memory {
        memory(&FORTY.map(|(text, slot, name)| new(text, slot, name)))
    }

    #[test]
    fn a_request_is_told_what_it_needs() {
        let memory = forty();
        let mut missed = Vec::new();
        for (request, word) in [
            ("anneme geliyorum yaz", "Fatma"),
            ("annemi ara", "Fatma"),
            ("müşterilere yarın geleceğimi yaz", "Oulu Bakım"),
            ("müziği aç", "Spotify"),
            ("bana bir kahve söyle", "sütlü"),
            ("kahvemi sipariş et", "sütlü"),
            ("eve nasıl giderim", "Kempele"),
            ("evin yolunu göster", "Kempele"),
            ("dişçiden randevu al", "Koskela"),
            ("diş hekimimi ara", "Koskela"),
            ("bankamdaki hesabı göster", "OP Mobiili"),
            ("spor salonunun saatlerine bak", "Raksila"),
            ("salona yol tarifi", "Raksila"),
            ("kargom nerede", "Posti"),
            ("otobüse kaç dakika var", "Waltti"),
            ("marketten süt ekle", "K-Ruoka"),
            ("akşam yemeğine bir şey bak", "Foodora"),
            ("kitabıma devam et", "Storytel"),
            ("Elif'e mutlu yıllar yaz", "Instagram"),
            ("arabamın servisini bul", "Volvo"),
            ("kızımın okulunu ara", "Uluslararası"),
            ("faturayı hatırlat", "Anımsatıcılar"),
            ("yarın hava nasıl", "rüzgâr"),
            ("eczanem açık mı", "apteekki"),
            ("berberden randevu al", "Tukka"),
            ("bunu sesli oku", "23.00"),
        ] {
            let told = fitting(&memory.facts, request, day(TODAY));
            assert!(told.len() <= MOST_ALWAYS_TOLD + MOST_FOUND, "{request}");
            if !told.iter().any(|fact| fact.text.contains(word)) {
                missed.push(request);
            }
        }
        assert!(missed.is_empty(), "not told what they need: {missed:?}");
        // what has nothing to do with it stays unsaid
        let told = texts(&fitting(&memory.facts, "ekran parlaklığını kıs", day(TODAY)));
        for word in ["Kempele", "Koskela", "Volvo", "Defne", "06.45"] {
            assert!(!told.iter().any(|text| text.contains(word)), "{word} was told for the brightness");
        }
    }

    #[test]
    fn what_was_for_a_while_is_not_told_later() {
        let trip = New { until: Some(day("2026-12-27")), ..new("Bu hafta Helsinki'desin.", "", None) };
        let memory = memory(&[trip]);
        let told = |today: &str| fitting(&memory.facts, "Helsinki'de hava nasıl", day(today)).len();
        assert_eq!((told("2026-12-27"), told("2026-12-28")), (1, 0));
        assert_eq!(tidied(&memory, day("2027-01-26")).facts.len(), 1);
        assert_eq!(tidied(&memory, day("2027-01-27")).facts.len(), 0);
    }

    #[test]
    fn traces_are_what_a_habit_could_know_only_from_a_fact() {
        let memory = memory(&[new("Spotify'ı müzik için kullanıyorsun.", "music app", None), new("Yol tarifi için Google Haritalar kullanıyorsun.", "navigation app", None), new("Annem dediğin Fatma Hanım.", "", Some(("annem", "Fatma Hanım")))]);
        let found = traces(&memory.facts.iter().collect::<Vec<_>>());
        assert_eq!(found, Traces { names: vec!["annem".into(), "Fatma Hanım".into()], things: vec!["Spotify".into(), "Google Haritalar".into()] });
        assert!(traces(&[&self::memory(&[new("Kahveyi sütlü içiyorsun.", "coffee", None)]).facts[0]]).things.iter().any(|thing| says("tap \"Sütlü\"", thing)));
    }

    #[test]
    fn secrets_are_never_kept() {
        for text in [
            "Kart numaran 4242 4242 4242 4242.",
            "IBAN'ın TR33 0006 1005 1978 6457 8413 26.",
            "Kimlik numaran 12345678901.",
            "Henkilötunnuksen 131052-308T.",
            "Kapı kodu 4821.",
            "Wi-Fi şifren karpuz.",
            "Telefon PIN'in 1234.",
            "Annenin numarası 0532 123 45 67.",
            "Kapının kodu dört sekiz iki bir.",
            "Şifrelerin için Bitwarden kullanıyorsun.",
        ] {
            assert!(is_secret(text, Some("netflix app password")), "{text}");
        }
        assert!(!is_secret("Şifrelerin için Bitwarden kullanıyorsun.", Some("password app")) && is_secret("Şifren 12345678.", Some("password app")));
        for text in ["Müzik için Spotify kullanıyorsun.", "Hafta içi 06.45'te kalkıyorsun.", "Doğum günün 24 Mart 1988.", "Arabanı P3'e bıraktın.", "2026-12-25'ten beri Kempele'desin.", "Spor salonun Fitness24Seven.", "Pinokyo'yu seviyorsun.", "İki üç gün Tampere'desin."] {
            assert!(!is_secret(text, None), "{text}");
        }
    }

    #[test]
    fn a_fact_is_found_by_what_he_may_ask_for() {
        let with = |text: &str, asked: &[&str]| New { asked: asked.iter().map(|word| (*word).to_owned()).collect(), ..new(text, "", None) };
        let known = memory(&[
            with("Kahveyi sütlü içiyorsun.", &["latte", "espresso", "Starbucks", "sipariş"]),
            with("Hafta içi sabahları 06.45'te kalkıyorsun.", &["uyanmak", "alarm", "uyku"]),
            with("Gece 23.00'ten sonra hiçbir şeyin sesli okunmasını istemiyorsun.", &["mail", "mesaj", "bildirim"]),
            with("Yemeklerde soğan istemiyorsun.", &["pizza", "lokanta", "sipariş"]),
            with("Ayakkabı numaran 43.", &["sneaker", "bot", "sipariş"]),
            with("Evin Bostanlı'da.", &["adres", "taksi", "kargo", "sipariş"]),
            with("Hamburgerde turşu istemiyorsun.", &["Burger King", "lokanta"]),
            with("Vejetaryensin.", &["et"]),
        ]);
        let found = |said: &str| texts(&fitting(&known.facts, said, day(TODAY)));
        for (said, text) in [
            ("bir latte söyle", "Kahveyi sütlü içiyorsun."),
            ("Starbucks'tan bir şey söyle", "Kahveyi sütlü içiyorsun."),
            ("yarın kaçta uyanmalıyım", "Hafta içi sabahları 06.45'te kalkıyorsun."),
            ("son maili oku", "Gece 23.00'ten sonra hiçbir şeyin sesli okunmasını istemiyorsun."),
            ("Burger King'den menü söyle", "Hamburgerde turşu istemiyorsun."),
            // what most of them share finds none of them
            ("pizza siparişi ver", "Yemeklerde soğan istemiyorsun."),
        ] {
            assert_eq!(found(said), [text], "{said}");
        }
        assert_eq!(found("bir lokanta bul").len(), 2, "what a few share finds all of them");
        // of a short name all words have to be said, and two letters are no word
        assert!(["sipariş nerede", "king filmi aç", "sipariş et"].iter().all(|said| found(said).is_empty()));
        // a word of its own counts more, also in a long sentence
        let long = learned(&known, &with("Büyük boy yulaf sütlü latteyi soğuk ve şekersiz olarak tercih ediyorsun.", &[]), day(TODAY));
        assert_eq!(texts(&fitting(&long.facts, "bir latte söyle", day(TODAY))), ["Büyük boy yulaf sütlü latteyi soğuk ve şekersiz olarak tercih ediyorsun.", "Kahveyi sütlü içiyorsun."]);
        // nobody is told any of these words
        let told = known.facts.iter().map(as_told).collect::<String>();
        assert!(["latte", "uyanmak", "mail", "pizza", "taksi"].iter().all(|word| !told.contains(word)));
        Language::English.within(|| {
            let english = memory(&[with("You take your coffee with milk.", &["latte", "espresso", "Starbucks", "cafe"])]);
            assert_eq!(texts(&fitting(&english.facts, "order me a latte", day(TODAY))), ["You take your coffee with milk."]);
        });
    }

    #[test]
    fn old_and_new_files_are_mutually_readable() {
        // an old file without "asked" is read by the new struct
        let old_json = r#"{"facts":[{"id":1,"text":"Kahveyi sütlü içiyorsun.","slot":"coffee","name":null,"quote":"kahveyi sütlü içiyorum","source":"said","since":"2026-12-25","until":null,"ended":null,"is_locked":false}],"gone":[],"last_id":1}"#;
        let read: Memory = serde_json::from_str(old_json).expect("old file reads");
        assert!(read.facts[0].asked.is_empty());
        assert_eq!(serde_json::to_string(&read).expect("written"), old_json, "empty asked is not written");
        // a new file with "asked" is read by an old struct that does not know the field
        #[derive(Deserialize)]
        struct OldFact {
            id: u32,
            text: String,
        }
        #[derive(Deserialize)]
        struct OldMemory {
            facts: Vec<OldFact>,
        }
        let with_words = with_asked(&read, &[(1, vec!["latte".into(), "espresso".into()])], day(TODAY));
        let new_json = serde_json::to_string(&with_words).expect("written");
        assert!(new_json.contains("latte"));
        let old: OldMemory = serde_json::from_str(&new_json).expect("old app reads new file");
        assert_eq!((old.facts[0].id, old.facts[0].text.as_str()), (1, "Kahveyi sütlü içiyorsun."));
    }

    #[test]
    fn forgetting_and_rewriting_take_asked_words_along() {
        let with = |text: &str, slot: &str, name: Option<(&str, &str)>, asked: &[&str]| New { asked: asked.iter().map(|word| (*word).to_owned()).collect(), ..new(text, slot, name) };
        let before = memory(&[
            with("Annem dediğin kişi Fatma Hanım.", "mother contact", Some(("annem", "Fatma Hanım")), &["valide"]),
            with("Kahveyi sütlü içiyorsun.", "coffee", None, &["latte", "Fatma", "espresso"]),
        ]);
        let after = forgotten(&before, &[1], day(TODAY));
        let file = serde_json::to_string(&after).expect("written");
        assert!(!file.contains("valide") && !file.contains("Fatma") && file.contains("latte"), "{file}");
        // rewriting clears old asked words until the new sentence is understood
        let rewritten = changed(&after, 2, "Çayı şekersiz içiyorsun.", day(TODAY));
        assert!(rewritten.facts[0].asked.is_empty());
        let understood = understood(&rewritten, 2, &with("Çayı şekersiz içiyorsun.", "tea", None, &["demli", "kafe"]), day(TODAY));
        assert_eq!(understood.facts[0].asked, ["demli", "kafe"]);
    }

    #[test]
    fn old_facts_without_asked_can_be_filled_in_once() {
        let before = memory(&[
            new("Müzik için Spotify kullanıyorsun.", "music app", None),
            new("Kahveyi sütlü içiyorsun.", "coffee", None),
            New { source: Source::Counted, is_on_purpose: false, ..new("Sabahları Yle açıyorsun.", "routine fi.yle.app", None) },
        ]);
        assert!(!needs_asked(&before.facts[0], day(TODAY)));
        assert!(needs_asked(&before.facts[1], day(TODAY)));
        assert!(!needs_asked(&before.facts[2], day(TODAY)));
        let filled = with_asked(&before, &[(2, vec!["latte".into(), "kafe".into()]), (3, vec!["haber".into()])], day(TODAY));
        assert_eq!(filled.facts[1].asked, ["latte", "kafe"]);
        assert!(filled.facts[2].asked.is_empty(), "a guess is not given search words");
        assert!(!needs_asked(&filled.facts[1], day(TODAY)));
        // once a fact has words, with_asked does not overwrite them
        let again = with_asked(&filled, &[(2, vec!["espresso".into()])], day(TODAY));
        assert_eq!(again.facts[1].asked, ["latte", "kafe"]);
    }
}
