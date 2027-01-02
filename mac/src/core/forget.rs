//! What the owner says about the memory itself: show it, forget something, forget everything. Code does that and no
//! model, because a model that is asked to forget only says that it has.

use jiff::civil::Date;

use super::endings;
use super::fact::{self, Fact};
use super::words::fold;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// "Benim hakkımda ne biliyorsun": the page is the answer.
    Show,
    /// "Bunu unut": what he has said just now.
    ForgetThis,
    /// "Kahveyle ilgili bildiğini unut": the facts he means, none if there is nothing about that.
    Forget(Vec<u32>),
    ForgetEverything,
}

/// Say nothing about what is wanted.
const COURTESIES: [&str; 14] = ["lutfen", "hadi", "hemen", "simdi", "bana", "acaba", "freefall", "hey", "tamam", "peki", "ya", "artik", "canim", "bakalim"];

/// Only of the memory one speaks with these.
const ABOUT_ME: [&str; 7] = ["hakkimda", "benimle", "hafizanda", "hafizani", "hafizan", "hatirliyorsun", "taniyorsun"];
const TELL: [&str; 16] =
    ["biliyorsun", "ogrendin", "hatirliyorsun", "taniyorsun", "tutuyorsun", "bildigin", "bildigini", "bildiklerini", "var", "goster", "soyle", "anlat", "listele", "oku", "ac", "nedir"];
const BESIDES: [&str; 16] = ["benim", "beni", "ilgili", "ne", "neler", "neyi", "neleri", "kadar", "her", "sey", "seyi", "seyleri", "bir", "sen", "simdiye", "misin"];

/// What stands next to "unut" when it means what was just said.
const THIS: [&str; 19] = [
    "bunu", "onu", "sunu", "bunlari", "onlari", "dedigimi", "dediklerimi", "soyledigimi", "soylediklerimi", "anlattigimi", "az", "once", "demin", "son", "gitsin", "sen", "bu", "konusmayi", "seyi",
];
/// What stands there when it means everything, as long as nothing else is named.
const ALL: [&str; 9] = ["hepsini", "tumunu", "herseyi", "beni", "benimle", "hakkimda", "hakkimdaki", "hafizani", "ogrendiklerini"];
/// Only what is remembered can be forgotten like this.
const REMEMBERED: [&str; 10] = ["ilgili", "hakkinda", "hakkindaki", "bildigini", "bildigin", "bildiklerini", "bildiklerinin", "ogrendigini", "ogrendiklerini", "hatirladigini"];
/// Words around the thing that is to be forgotten.
const AROUND: [&str; 17] = ["ile", "her", "sey", "seyi", "seyleri", "kim", "ne", "nerede", "nasil", "oldugunu", "benim", "olan", "dair", "de", "da", "uygulamami", "bilgiyi"];

fn is_verb(words: &[&str]) -> Option<usize> {
    match words {
        [.., "unut" | "unutsana" | "unutuver"] => Some(1),
        [.., "unutur", "musun"] | [.., "unutabilir", "misin"] => Some(2),
        _ => None,
    }
}

/// "Spotify'da Unut" is a song, and "Ali'ye beni unut yaz" is for Ali.
fn happens_in_an_app(said: &str) -> bool {
    let ending = |word: &str| word.split_once(['\'', '’']).map(|(_, ending)| fold(ending).trim().to_owned());
    said.split_whitespace().filter_map(ending).any(|ending| ["da", "de", "ta", "te", "dan", "den", "tan", "ten"].contains(&ending.as_str()))
}

/// What he wants done with the memory. `None` for every other request.
pub fn command(said: &str, facts: &[Fact], today: Date) -> Option<Command> {
    // what follows an apostrophe is an ending and no word
    let folded = fold(&said.split_whitespace().map(|word| word.split(['\'', '’']).next().unwrap_or_default()).collect::<Vec<_>>().join(" ").to_lowercase());
    let words: Vec<&str> = folded.split_whitespace().filter(|word| !COURTESIES.contains(word)).collect();
    let is_only = |allowed: &[&[&str]]| words.iter().all(|word| allowed.iter().any(|list| list.contains(word)));
    if words.iter().any(|word| ABOUT_ME.contains(word)) && words.iter().any(|word| TELL.contains(word)) && is_only(&[&ABOUT_ME, &TELL, &BESIDES]) {
        return Some(Command::Show);
    }
    if matches!(words[..], ["hafiza", "sayfasini", "ac" | "goster"] | ["hafizayi", "ac" | "goster"]) {
        return Some(Command::Show);
    }
    if matches!(words[..], ["hafizani", "sil" | "temizle" | "bosalt" | "sifirla"]) {
        return Some(Command::ForgetEverything);
    }
    if let ["unut", rest @ ..] = &words[..]
        && rest.iter().all(|word| THIS.contains(word))
    {
        return Some(Command::ForgetThis);
    }
    let rest = &words[..words.len() - is_verb(&words)?];
    if happens_in_an_app(said) {
        return None;
    }
    if rest.iter().all(|word| THIS.contains(word)) {
        return Some(Command::ForgetThis);
    }
    let is_beside = |word: &&str| [&AROUND[..], &REMEMBERED, &ALL, &THIS].iter().any(|list| list.contains(word));
    let what: Vec<&str> = rest.iter().copied().filter(|word| !is_beside(word)).collect();
    if what.is_empty() {
        // "şeyi" counts for everything only beside "her": "Bu şeyi unut" is about that one thing
        let is_all = |word: &&str| ALL.contains(word) || (*word == "seyi" && rest.contains(&"her"));
        return rest.iter().any(is_all).then_some(Command::ForgetEverything);
    }
    // every word has to fit: "yarınki toplantıyı unut" is about the calendar, not about the app he meets in
    let what = what.join(" ");
    let found: Vec<u32> = facts.iter().filter(|fact| fact::is_live(fact, today) && speaks_of_all(fact, &what)).map(|fact| fact.id).collect();
    (rest.iter().any(|word| REMEMBERED.contains(word)) || !found.is_empty()).then_some(Command::Forget(found))
}

fn speaks_of_all(fact: &Fact, what: &str) -> bool {
    let face = fact::face(fact);
    endings::words(what).iter().all(|word| face.iter().any(|other| endings::is_same_word(word, other)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fact::{Memory, Name, New, Source};
    use jiff::civil::date;

    const TODAY: Date = date(2026, 12, 25);

    fn facts() -> Vec<Fact> {
        let known = [("Kahveyi sütlü içiyorsun.", None), ("Annem dediğin kişi Fatma Hanım.", Some(("annem", "Fatma Hanım"))), ("Toplantılarını Teams'te yapıyorsun.", None), ("Müzik için Spotify kullanıyorsun.", None), ("Spotify'da yüksek ses istiyorsun.", None)];
        let new = |(text, name): (&str, Option<(&str, &str)>)| New { text: text.into(), slot: None, name: name.map(|(said, means)| Name { said: said.into(), means: means.into() }), quote: String::new(), source: Source::Said, until: None, is_on_purpose: true, asked: Vec::new() };
        known.into_iter().fold(Memory::default(), |memory, known| fact::learned(&memory, &new(known), TODAY)).facts
    }

    fn heard(said: &str) -> Option<Command> {
        command(said, &facts(), TODAY)
    }

    #[test]
    fn he_can_ask_what_is_known_about_him() {
        for said in ["Benim hakkımda ne biliyorsun?", "hakkımda neler biliyorsun", "Hakkımda bildiklerini göster lütfen", "Hafızanı göster", "hafızanda ne var", "Neler hatırlıyorsun", "beni ne kadar tanıyorsun", "Hakkımda her şeyi söyle", "Benimle ilgili ne biliyorsun?", "Hafıza sayfasını aç", "Hafızayı göster"] {
            assert_eq!(heard(said), Some(Command::Show), "{said}");
        }
        for said in ["Benim hakkımda", "Ali'ye benim hakkımda ne biliyorsun diye sor", "Atatürk hakkında ne biliyorsun", "hafızada ne kadar yer var", "ne var ne yok", "Hakkımda sayfasını aç", "Benimle ilgili haberleri göster", ""] {
            assert_ne!(heard(said), Some(Command::Show), "{said}");
        }
    }

    #[test]
    fn he_can_have_one_thing_forgotten() {
        for (said, ids) in [
            ("Kahveyi unut", vec![1]),
            ("kahveyle ilgili bildiğini unut", vec![1]),
            ("kahve ile ilgili her şeyi unut", vec![1]),
            ("Annemin kim olduğunu unutur musun", vec![2]),
            ("Fatma Hanım'ı unut lütfen", vec![2]),
            ("Spotify'ı unut", vec![4, 5]),
            // there is nothing about that, and it is said so
            ("bisikletimle ilgili bildiklerini unut", vec![]),
        ] {
            assert_eq!(heard(said), Some(Command::Forget(ids)), "{said}");
        }
        for said in ["Bunu unut", "unut bunu", "unut gitsin", "Az önce söylediğimi unut", "unut", "Bu şeyi unut", "Son şeyi unut"] {
            assert_eq!(heard(said), Some(Command::ForgetThis), "{said}");
        }
        for said in ["Her şeyi unut", "hepsini unut", "Hakkımda bildiğin her şeyi unut", "Beni unut", "Hafızanı sil", "benim hakkımda bildiklerini unut", "Benimle ilgili her şeyi unut", "Hakkımdaki her şeyi unut", "Öğrendiklerini unut"] {
            assert_eq!(heard(said), Some(Command::ForgetEverything), "{said}");
        }
    }

    #[test]
    fn what_only_sounds_like_it_is_something_else() {
        for said in [
            "Şifremi unuttum",
            "Şemsiyemi unutma diye hatırlat",
            "Unutma, arabayı P3'e bıraktım",
            "Ali'ye beni unut yaz",
            "Spotify'da Tarkan Unut",
            "Unutulmaz şarkılar çal",
            "Yarınki toplantıyı unut",
            "Unut beni şarkısını aç",
            "Bisikletimi unut",
            "Her sabahki alarmı unut",
        ] {
            assert_eq!(heard(said), None, "{said}");
        }
    }
}
