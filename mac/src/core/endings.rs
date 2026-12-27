//! What Turkish hangs on a noun: "annem", "anneme" and "annemle" speak of one mother, "kargom" and "kargoların" of the
//! same parcels. And on a verb that is asked for politely.

use super::words::fold;

/// The words of a text the way they are compared here: folded, without what follows an apostrophe, and with soft letters
/// only, because "kitap" becomes "kitabı" and "müzik" becomes "müziği".
pub fn words(text: &str) -> Vec<String> {
    let bare = |piece: &str| {
        let base = piece.trim_start_matches(|c: char| !c.is_alphanumeric()).split(['\'', '’', '‘', '`']).next().unwrap_or_default();
        // names are written with capitals inside, but are one word
        let folded = fold(&base.to_lowercase());
        folded.split_whitespace().map(soft).collect::<Vec<_>>()
    };
    text.split_whitespace().flat_map(bare).collect()
}

fn soft(word: &str) -> String {
    word.chars().map(|letter| match letter { 'k' => 'g', 'p' => 'b', 't' => 'd', other => other }).collect()
}

fn ends_in_vowel(word: &str) -> bool {
    word.ends_with(['a', 'e', 'i', 'o', 'u'])
}

/// The cases as they are written after a consonant, after a vowel, and after "its": Ahmet-e, Ali-ye, grubu-na.
const AFTER_CONSONANT: [&str; 13] = ["", "i", "u", "e", "a", "de", "da", "den", "dan", "in", "un", "le", "la"];
const AFTER_VOWEL: [&str; 13] = ["", "yi", "yu", "ye", "ya", "de", "da", "den", "dan", "nin", "nun", "yle", "yla"];
const AFTER_ITS: [&str; 8] = ["ni", "nu", "ne", "na", "nde", "nda", "nden", "ndan"];

fn is_case(base: &str, ending: &str) -> bool {
    if ends_in_vowel(base) { AFTER_VOWEL.contains(&ending) } else { AFTER_CONSONANT.contains(&ending) }
}

/// What stands behind "annem" and "annemiz" in "anneme" and "annemizi". Neither "annen" nor "annesi" is one of the owner's:
/// they are the mothers of somebody else.
fn case_of_mine<'a>(base: &str, ending: &'a str) -> Option<&'a str> {
    let mine: &[&str] = if ends_in_vowel(base) { &["miz", "muz", "m"] } else { &["imiz", "umuz", "im", "um"] };
    mine.iter().find_map(|own| ending.strip_prefix(own).filter(|case| is_case(own, case)))
}

fn is_case_of_mine(base: &str, ending: &str) -> bool {
    case_of_mine(base, ending).is_some()
}

/// The ending of a word that speaks of one of the owner's `people`: nothing for "annem", "e" for "anneme".
pub fn of_mine<'a>(word: &'a str, people: &[&str]) -> Option<&'a str> {
    people.iter().find_map(|person| case_of_mine(person, word.strip_prefix(person)?))
}

/// Whether a word speaks of one of the `people` of whoever is spoken to, as "annene" and "abin" do.
pub fn is_of_yours(word: &str, people: &[&str]) -> bool {
    let is_yours = |person: &&str| {
        let yours: &[&str] = if ends_in_vowel(person) { &["niz", "nuz", "n"] } else { &["iniz", "unuz", "in", "un"] };
        word.strip_prefix(*person).is_some_and(|ending| yours.iter().any(|own| ending.strip_prefix(own).is_some_and(|case| is_case(own, case))))
    };
    people.iter().any(is_yours)
}

/// "Oğul" as it is before an ending, as in "oğlum". Of most words that end like this it is none, and nobody says it.
fn shortened(word: &str) -> Option<String> {
    let letters: Vec<char> = word.chars().collect();
    let [start @ .., 'i' | 'u', last] = &letters[..] else { return None };
    (start.len() > 1 && !ends_in_vowel(word)).then(|| start.iter().chain([last]).collect())
}

/// Whether `said` is `name` with nothing but the ending of a case behind it. Of a word that is no proper name the owner's
/// own is meant, too: "anneme" is to the one he calls "anne".
pub fn is_form_of(said: &[String], name: &[String], is_proper: bool) -> bool {
    let (Some((last, before)), Some((base, start))) = (said.split_last(), name.split_last()) else { return false };
    let is_its = |ending: &str| name.len() > 1 && ends_in_vowel(base) && AFTER_ITS.contains(&ending);
    let is_it = |base: &str, ending: &str| is_case(base, ending) || is_its(ending) || (!is_proper && is_case_of_mine(base, ending));
    let is_short = |base: String| last.strip_prefix(base.as_str()).is_some_and(|ending| !ending.is_empty() && is_it(&base, ending));
    before == start && (last.strip_prefix(base.as_str()).is_some_and(|ending| is_it(base, ending)) || (!is_proper && shortened(base).is_some_and(is_short)))
}

/// An order as it is before an ending that begins with a vowel.
fn stem(order: &str) -> &str {
    match order {
        "et" => "ed",
        "git" => "gid",
        other => other,
    }
}

/// Whether somebody is asked for just that order: "açar mısın" and "açabilir misin" for "aç", but not "açmaz mısın".
pub fn is_asking_for(asked: &str, order: &str) -> bool {
    asked.strip_prefix(stem(order)).is_some_and(|ending| ["r", "ar", "er", "ir", "ur", "abilir", "ebilir", "yabilir", "yebilir"].contains(&ending))
}

/// Whether a word is that order with what everyday speech hangs on it: "açsana", "açıver" and "açıversene" for "aç". The sound of the
/// order decides about the second one, so "Oliver" is not "ol", which would be "oluver".
pub fn is_coaxing_for(said: &str, order: &str) -> bool {
    let is_round = || order.chars().rev().find(|letter| "aeiou".contains(*letter)).is_some_and(|vowel| "ou".contains(vowel));
    let is_quick = |ending: &str| if is_round() { ["uver", "yuver", "uversene", "yuversene"] } else { ["iver", "yiver", "iversene", "yiversene"] }.contains(&ending);
    said.strip_prefix(order).is_some_and(|ending| ["sana", "sene"].contains(&ending)) || said.strip_prefix(stem(order)).is_some_and(is_quick)
}

/// Whether a word gives that order in any of these ways.
pub fn is_order(said: &str, order: &str) -> bool {
    said == order || is_asking_for(said, order) || is_coaxing_for(said, order)
}

const KINDS: [&str; 9] = ["", "li", "lu", "siz", "suz", "ci", "cu", "lig", "lug"];
const MANY: [&str; 3] = ["", "ler", "lar"];
const WHOSE: [&str; 21] = ["", "m", "im", "um", "n", "in", "un", "i", "u", "si", "su", "miz", "muz", "imiz", "umuz", "niz", "nuz", "iniz", "unuz", "leri", "lari"];
const CASES: [&str; 29] = [
    "", "i", "u", "yi", "yu", "ni", "nu", "e", "a", "ye", "ya", "ne", "na", "de", "da", "nde", "nda", "den", "dan", "nden", "ndan", "in", "un", "nin", "nun", "le", "la", "yle", "yla",
];

/// What is left of an ending behind each of these parts that it begins with.
fn after(parts: &[&str], ending: &str) -> Vec<String> {
    parts.iter().filter_map(|part| ending.strip_prefix(part).map(str::to_owned)).collect()
}

/// Whether something is for one of these, however many there are and whosever they are: "çocuğa", "kızlara", "anneme".
pub fn is_for(word: &str, people: &[&str]) -> bool {
    let word = soft(word);
    let is_to = |ending: &str| if word.strip_suffix(ending).is_some_and(ends_in_vowel) { ["ye", "ya", "ne", "na"].contains(&ending) } else { ["e", "a"].contains(&ending) };
    people.iter().filter_map(|person| word.strip_prefix(soft(person).as_str())).flat_map(|ending| after(&MANY, ending)).flat_map(|ending| after(&WHOSE, &ending)).any(|ending| is_to(&ending))
}

/// Whether a noun can go on like this.
fn is_ending(text: &str) -> bool {
    let last = text.strip_suffix("gi").filter(|before| before.ends_with("de") || before.ends_with("da")).unwrap_or(text);
    after(&KINDS, last).iter().flat_map(|rest| after(&MANY, rest)).flat_map(|rest| after(&WHOSE, &rest)).any(|rest| CASES.contains(&rest.as_str()))
}

/// Long enough to be the same word whatever follows, as in "düzenle" and "düzenlemek".
const CERTAIN: usize = 5;

/// Whether two words are one noun with different endings.
pub fn is_same_word(a: &str, b: &str) -> bool {
    let shared = a.bytes().zip(b.bytes()).take_while(|(a, b)| a == b).count();
    if a == b || shared >= CERTAIN {
        return true;
    }
    (2..=shared).rev().filter(|at| a.is_char_boundary(*at) && b.is_char_boundary(*at)).any(|at| is_ending(&a[at..]) && is_ending(&b[at..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_form(said: &str, name: &str) -> bool {
        is_form_of(&words(said), &words(name), name.starts_with(char::is_uppercase))
    }

    #[test]
    fn a_name_is_known_with_every_ending() {
        for said in ["annem", "anneme", "Annemi", "annemle", "annemin", "annemden", "annemde", "annemizi", "anneye", "anneyle"] {
            assert!(is_form(said, "anne"), "{said}");
        }
        for said in ["annem", "anneme", "annemle", "annemi"] {
            assert!(is_form(said, "annem"), "{said}");
        }
        for (said, name) in [("Ahmet", "Ahmet"), ("Ahmete", "Ahmet"), ("ahmedi", "Ahmet"), ("Aliye", "Ali"), ("patronuma", "patronum"), ("patronuma", "patron"), ("eşimle", "eş"), ("müşteri grubuna", "müşteri grubu"), ("iş yerime", "iş yeri"), ("eve", "ev"), ("kitabımı", "kitap"), ("oğluma", "oğul"), ("oğlum", "oğul"), ("oğlumla", "oğlum"), ("şehrime", "şehir")] {
            assert!(is_form(said, name), "{said} is {name}");
        }
    }

    #[test]
    fn a_word_that_only_begins_alike_is_another_one() {
        for (said, name) in [
            ("annesine", "anne"),
            ("annen", "anne"),
            ("anneler", "anne"),
            ("anneannem", "anne"),
            ("annemlere", "annem"),
            ("alışveriş", "Ali"),
            ("Alim", "Ali"),
            ("Ecem", "Ece"),
            ("Aline", "Ali"),
            ("eşya", "eş"),
            ("evet", "ev"),
            ("evli", "ev"),
            ("Ahmet Usta", "Ahmet"),
            ("Ahmet", "Ahmet Usta"),
            ("oğlunu", "oğul"),
            ("oğlan", "oğul"),
            ("Nazmı", "Nazım"),
            ("", "Ali"),
        ] {
            assert!(!is_form(said, name), "{said} is not {name}");
        }
    }

    #[test]
    fn everyday_speech_hangs_more_on_an_order_than_a_question() {
        let plain = |word: &str| fold(word).trim().to_owned();
        for (said, order) in [("açsana", "aç"), ("göstersene", "göster"), ("kapatıver", "kapat"), ("ekleyiver", "ekle"), ("okuyuver", "oku"), ("bölüver", "böl"), ("etsene", "et"), ("ediver", "et"), ("gidiver", "git"), ("açıversene", "aç")] {
            assert!(is_coaxing_for(&plain(said), &plain(order)), "{said}");
        }
        for (said, order) in [("çalıştırmasana", "çalıştır"), ("çalıştırmayıver", "çalıştır"), ("açsan", "aç"), ("açar", "aç"), ("aç", "aç"), ("Vancouver", "van"), ("Oliver", "ol"), ("sene", "aç")] {
            assert!(!is_coaxing_for(&plain(said), &plain(order)), "{said}");
        }
    }

    #[test]
    fn whoever_something_is_for_is_no_part_of_its_name() {
        let people = ["cocug", "kiz", "anne", "es", "ogl", "hala"];
        for word in ["cocuga", "cocuklara", "cocuguma", "kizlarina", "anneme", "anneye", "esime", "ogluma", "halaya"] {
            assert!(is_for(word, &people), "{word}");
        }
        for word in ["cocuk", "cocuklar", "anne", "esya", "kizil", "kelime", "dunya", "annemin", "hala"] {
            assert!(!is_for(word, &people), "{word}");
        }
    }

    #[test]
    fn the_same_noun_is_found_behind_its_endings() {
        let is_same = |a: &str, b: &str| is_same_word(&words(a).join(" "), &words(b).join(" "));
        for (a, b) in [("eve", "evi"), ("evin", "evi"), ("kargom", "kargolarını"), ("müziği", "müzik"), ("müzikten", "müziğini"), ("kitabıma", "kitapları"), ("dişçiden", "diş"), ("bankamdaki", "banka"), ("fıstıksız", "fıstığa"), ("yemeğine", "yemek"), ("salona", "salonu"), ("sesli", "ses"), ("düzenle", "düzenlemek")] {
            assert!(is_same(a, b), "{a}, {b}");
        }
        for (a, b) in [("kapat", "kapı"), ("para", "parola"), ("alarm", "alışveriş"), ("müze", "müzik"), ("sabah", "sabun"), ("hava", "havalimanı"), ("kart", "karanlık")] {
            assert!(!is_same(a, b), "{a}, {b}");
        }
    }
}
