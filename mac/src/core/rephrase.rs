//! Other ways of saying a request that was learned: "Sezen Aksu'yu Spotify'dan aç" for "Spotify'da * çal".
//!
//! Somebody else thinks of them, and here is decided which of them can be trusted. One that is too wide would do the wrong thing at once,
//! while one that is missing only costs a thought.

use jiff::civil::DateTime;

use super::habit::{self, Case, Habit, Word};
use super::words::fold;

/// Looking a request up among 960 patterns took 5.5 ms (2026-12-26, release build), a thought takes more than a second.
const MOST: usize = 32;

/// Orders that undo each other. Whoever mixes them up turns off what was to be turned on.
const OPPOSITES: [(&[&str], &[&str]); 8] = [
    (&["ac", "baslat", "cal", "oynat", "goster", "calistir", "devam"], &["kapat", "durdur", "duraklat", "sondur", "gizle", "kes", "bitir"]),
    (&["ekle", "kaydet", "olustur", "yaz", "koy", "kur", "indir", "yukle"], &["sil", "kaldir", "cikar", "iptal", "bosalt"]),
    (&["artir", "yukselt", "buyut", "hizlandir"], &["azalt", "dusur", "kis", "kucult", "yavaslat"]),
    (&["kilitle"], &["ac"]),
    (&["bagla", "baglan"], &["kes", "ayril"]),
    (&["takip"], &["birak", "cik"]),
    (&["ara"], &["yaz", "sil", "kapat"]),
    (&["oku", "goster", "soyle", "bak"], &["yaz", "gonder", "sil", "paylas"]),
];

fn has(pattern: &[Word], orders: &[&str]) -> bool {
    pattern.iter().any(|word| orders.contains(&word.plain.as_str()))
}

fn is_opposite(a: &[Word], b: &[Word]) -> bool {
    OPPOSITES.iter().any(|(one, other)| (has(a, one) && has(b, other) && !has(a, other)) || (has(a, other) && has(b, one) && !has(b, other)))
}

fn stars(pattern: &[Word]) -> Vec<Option<&Case>> {
    pattern.iter().filter(|word| word.said == "*").map(|word| word.case.as_ref()).collect()
}

/// Which stars the lines write for somebody to read.
fn is_written(lines: &[String], index: usize) -> bool {
    lines.iter().any(|line| line.starts_with("type ") && line.contains(&format!("*{}", index + 1)))
}

/// A star that nothing ends may not stand before another one, or nobody knows where the first one is over.
fn can_be_told_apart(pattern: &[Word]) -> bool {
    pattern.windows(2).all(|two| !(two[0].said == "*" && two[0].case.is_none() && two[1].said == "*"))
}

/// "Geç kalacağım gönder" is clear, but "fotoğrafı gönder" would write the word "fotoğrafı". Only "diye" tells that what stands before it is
/// the text itself.
fn is_clear_what_is_written(pattern: &[Word], other: &[Word], lines: &[String]) -> bool {
    let is_said_by_him = other.iter().filter(|word| word.said != "*" && word.case.is_none()).all(|word| pattern.iter().any(|known| known.plain == word.plain));
    let mut index = 0;
    let is_quoted = other.iter().enumerate().filter(|(_, word)| word.said == "*").all(|(at, _)| {
        index += 1;
        !is_written(lines, index - 1) || other.get(at + 1).is_some_and(|next| next.plain == "diye")
    });
    is_said_by_him || is_quoted || !(0..stars(pattern).len()).any(|index| is_written(lines, index))
}

/// Whether every name that he said is in it, too: the app, the person, the thing.
fn has_the_names(pattern: &[Word], other: &[Word], lines: &[String]) -> bool {
    let done = fold(&habit::readable(lines));
    let is_name = |word: &&Word| word.said != "*" && !habit::is_order(word) && (word.case.is_some() || done.contains(&format!(" {}", word.plain)));
    let is_like = |a: &str, b: &str| a == b || a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count() >= 4;
    pattern.iter().filter(is_name).all(|name| other.iter().any(|word| is_like(&word.plain, &name.plain)))
}

/// Whether both lead to the same lines for the same names.
fn does_the_same(pattern: &str, other: &str, lines: &[String]) -> bool {
    let filled = |pattern: &str| {
        let book = [Habit { pattern: pattern.to_owned(), lines: lines.to_vec(), failed: 0, last: DateTime::default(), of: None, is_rephrased: false }];
        let said = ["Zorlu", "Kemer", "Mavi"].iter().fold(pattern.to_owned(), |said, name| said.replacen('*', name, 1));
        habit::recall(&book, &said, &[]).map(|(_, lines)| lines)
    };
    filled(pattern).is_some_and(|lines| filled(other) == Some(lines))
}

fn is_another_way(pattern: &str, other: &str, lines: &[String]) -> bool {
    let (words, others) = (habit::wanted(pattern), habit::wanted(other));
    let (ends, other_ends) = (stars(&words), stars(&others));
    // "Barış Manço ara" may be said as "Barış Manço'yu ara", but where he said "eczaneyi" a star without an ending would look for "eczaneyi"
    let has_ending_left_out = |a: &Option<&Case>, b: &Option<&Case>| a.is_none() && *b == Some(&Case::Object);
    let has_same_stars = ends.len() == other_ends.len()
        && ends.iter().zip(&other_ends).enumerate().all(|(index, (a, b))| a == b || (has_ending_left_out(a, b) && !is_written(lines, index)));
    let literals = |words: &[Word]| words.iter().filter(|word| word.said != "*").count();
    let is_narrow = literals(&others) >= literals(&words) || (literals(&others) > 0 && others.iter().any(|word| word.said != "*" && habit::is_order(word)));
    !habit::is_same(pattern, other)
        && has_same_stars
        && is_narrow
        && can_be_told_apart(&others)
        && has_the_names(&words, &others, lines)
        && is_clear_what_is_written(&words, &others, lines)
        && !is_opposite(&words, &others)
        && does_the_same(pattern, other, lines)
}

/// The same words with what Turkish leaves open: whether a name has its ending ("Barış Manço ara", "Barış Manço'yu ara"), whether
/// something is done in an app or from it, and where in the sentence the app stands.
fn turned(pattern: &str) -> Vec<String> {
    let words: Vec<&str> = pattern.split_whitespace().collect();
    let with_end = |words: &[&str], at: usize, word: &str| words[..at].iter().copied().chain([word]).chain(words[at + 1..].iter().copied()).collect::<Vec<_>>().join(" ");
    let ends = words.iter().enumerate().filter_map(|(at, word)| match *word {
        "*" => Some(with_end(&words, at, "*'yi")),
        _ => None,
    });
    let place = words.iter().position(|word| !word.starts_with('*') && matches!(habit::wanted(word).first().and_then(|word| word.case.as_ref()), Some(Case::At | Case::From)));
    let places = place.into_iter().flat_map(|at| {
        let (name, ending) = words[at].split_once(['\'', '’']).unwrap_or((words[at], ""));
        let swapped = [("de", "den"), ("da", "dan"), ("te", "ten"), ("ta", "tan")].iter().find_map(|(at, from)| if ending == *at { Some(*from) } else if ending == *from { Some(*at) } else { None });
        let (app, rest) = words.split_at(at + 1);
        let star = rest.iter().position(|word| word.starts_with('*'));
        let after_star = star.map(|star| rest[..=star].iter().chain(app).chain(&rest[star + 1..]).copied().collect::<Vec<_>>().join(" "));
        // "Duolingo sayfasını App Store'da aç"
        let before_order = rest.split_last().filter(|(_, before)| !before.is_empty()).map(|(order, before)| before.iter().chain(app).chain([order]).copied().collect::<Vec<_>>().join(" "));
        let at_end = rest.iter().chain(app).copied().collect::<Vec<_>>().join(" ");
        swapped.map(|ending| with_end(&words, at, &format!("{name}'{ending}"))).into_iter().chain(after_star).chain(before_order).chain([at_end])
    });
    ends.chain(places).collect()
}

/// Those of somebody's proposals that mean the same as `pattern` for certain, and what follows from the words alone.
pub fn sound(pattern: &str, lines: &[String], proposals: &[String]) -> Vec<String> {
    let turned_once = turned(pattern);
    let turned_twice = turned_once.iter().flat_map(|other| turned(other));
    // what somebody thought of is more than what follows by itself, but every one of them can be said with and without an ending
    let all: Vec<String> = turned_once.iter().cloned().chain(proposals.iter().cloned()).chain(turned_twice).chain(proposals.iter().flat_map(|other| turned(other))).collect();
    all.iter().filter(|other| is_another_way(pattern, other, lines)).fold(Vec::new(), |mut kept: Vec<String>, other| {
        if kept.len() < MOST && !kept.iter().any(|known| habit::is_same(known, other)) {
            kept.push(other.clone());
        }
        kept
    })
}

/// The habits without other ways of saying them that would not be taken any more. What decides about them has changed since then.
pub fn checked(habits: &[Habit]) -> Vec<Habit> {
    let is_sound = |habit: &Habit| habit.of.as_ref().is_none_or(|of| is_another_way(of, &habit.pattern, &habit.lines));
    habits.iter().filter(|habit| is_sound(habit)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn only_what_means_the_same_for_certain_is_taken() {
        let play = ["find \"Spotify\" \"*1\"", "tap \"Oynat\""];
        let write = ["find \"WhatsApp\" \"*1\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\""];
        let show = ["find \"Harita\" \"*1\""];
        for (pattern, lines, other, is_taken) in [
            ("Spotify'da * çal", &play[..], "Spotify'dan * oynat", true),
            ("Spotify'da * çal", &play, "Spotify'dan *'yi aç", true),
            ("Spotify'da * çal", &play, "* çal Spotify'dan", true),
            // somebody else's app, no app, and the opposite
            ("Spotify'da * çal", &play, "YouTube'da * çal", false),
            ("Spotify'da * çal", &play, "* çal", false),
            ("Spotify'da * çal", &play, "Spotify'da * durdur", false),
            ("Spotify'da * çal", &play, "Spotify'da *", false),
            ("Spotify'da * çal", &play, "Spotify'da * * çal", false),
            ("WhatsApp'tan *'ye * yaz", &write, "*'ye WhatsApp'tan * yaz", true),
            ("WhatsApp'tan *'ye * yaz", &write, "WhatsApp'tan *'ye * diye mesaj at", true),
            // "fotoğrafı gönder" is no text, and the two may not change places
            ("WhatsApp'tan *'ye * yaz", &write, "WhatsApp'tan *'ye * gönder", false),
            ("WhatsApp'tan *'ye * yaz", &write, "WhatsApp'tan * diye *'ye yaz", false),
            ("Haritalar'da *'yi göster", &show, "Haritada *'yi bul", true),
            ("Haritalar'da *'yi göster", &show, "* nerede", false),
            ("Haritalar'da *'yi göster", &show, "Haritalar'da bana * göster", false),
        ] {
            assert_eq!(is_another_way(pattern, other, &list(lines)), is_taken, "{other}");
        }
    }

    #[test]
    fn what_turkish_leaves_open_needs_nobody_to_think() {
        let lines = list(&["find \"YouTube\" \"*1\""]);
        let kept = sound("YouTube'da * ara", &lines, &[]);
        for other in ["YouTube'da *'yi ara", "YouTube'dan * ara", "*'yi YouTube'da ara", "* ara YouTube'da"] {
            assert!(kept.iter().any(|known| habit::is_same(known, other)), "{other} is not in {kept:?}");
        }
        // what is written stays what he dictates, without an ending
        let write = list(&["find \"WhatsApp\" \"*1\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\""]);
        let kept = sound("WhatsApp'tan *'ye * yaz", &write, &[]);
        assert!(kept.iter().any(|known| known == "*'ye WhatsApp'tan * yaz") && !kept.iter().any(|known| known.contains("*'yi")), "{kept:?}");
    }

    #[test]
    fn a_question_without_names_has_to_say_as_much() {
        let lines = list(&["open \"Ayarlar\" at \"prefs:root=DISPLAY\"", "answer value of \"Otomatik Kilit\""]);
        let kept = sound("Ekran kaç dakikada kilitleniyor", &lines, &list(&["ekran ne zaman kilitleniyor", "ekran ne kadar sürede kapanıyor", "ekran", "Ekran kaç dakikada kilitleniyor"]));
        assert_eq!(kept, ["ekran ne zaman kilitleniyor", "ekran ne kadar sürede kapanıyor"]);
    }

    #[test]
    fn what_was_said_in_other_words_belongs_to_what_was_learned() {
        let now = DateTime::default();
        let book = habit::learned(&[], "Spotify'da * çal", list(&["find \"Spotify\" \"*1\"", "tap \"Oynat\""]), now);
        let more = habit::rephrased(&book, "Spotify'da * çal", &list(&["Spotify'dan * oynat"]));
        let known = |habits: &[Habit]| habit::recall(habits, "Spotify'dan Sezen Aksu oynat", &[]);
        assert_eq!((known(&book), known(&more).map(|(pattern, lines)| (pattern, lines[0].clone()))), (None, Some(("Spotify'dan * oynat".into(), "find \"Spotify\" \"Sezen Aksu\"".into()))));
        // it goes with what it belongs to, learned anew or forgotten, but not the other way round
        assert_eq!(habit::forgotten(&more, "Spotify'da * çal").len(), 0);
        assert_eq!(habit::forgotten(&more, "Spotify'dan * oynat").len(), 1);
        assert_eq!(habit::learned(&more, "Spotify'da * çal", vec!["look".into()], now).len(), 1);
        assert_eq!(habit::origin(&more, "Spotify'dan * oynat"), "Spotify'da * çal");
        // what broke twice in other words is not said to be broken in his own
        let broken = habit::used(&habit::used(&more, "Spotify'dan * oynat", false, now), "Spotify'dan * oynat", false, now);
        assert_eq!(broken.len(), 1);
    }
}
