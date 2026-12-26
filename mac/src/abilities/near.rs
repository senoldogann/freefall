//! "En yakın eczane nerede": our app knows it without the screen and without a thought (`Order::Near`). It stands here so that it comes before
//! a way over the map that was learned earlier.

use super::Saying;
use crate::core::words::fold;

pub const SAYINGS: &[Saying] = &[Saying {
    said: &[
        "En yakın * nerede", "En yakın * nerde", "En yakın * ne kadar uzakta", "En yakın * kaç metre", "En yakın * kaç kilometre", "En yakın * hangisi", "En yakın *'yi bul", "Bana en yakın * nerede",
        "Yakında * var mı", "Yakınlarda * var mı", "Yakınımda * var mı", "Buralarda * var mı", "Etrafta * var mı", "Yakınlarda nerede * var",
    ],
    lines: &["near \"*1\""],
}];

pub const FILLERS: &[&str] = &["bir", "bi", "acaba", "su", "an", "simdi", "peki"];

/// Whether this is a kind of place and nothing more: one word, or two that belong together, "otobüs durağı". "Açık eczane" and "ucuz otel" ask
/// for something that the map does not tell this way, and "toplantım" and "arkadaşım" are no places.
pub fn is_a_kind(name: &str) -> bool {
    let name = fold(name);
    let words: Vec<&str> = name.split_whitespace().collect();
    let ends_in = |word: &str, letters: &[char]| word.ends_with(letters);
    let is_mine = |word: &str| word.strip_suffix('m').is_some_and(|rest| ends_in(rest, &['a', 'e', 'i', 'o', 'u']));
    match words.as_slice() {
        [one] => !is_mine(one),
        [_, last] => ends_in(last, &['i', 'u']),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use crate::abilities::known;
    use crate::core::catalog::Catalog;

    #[test]
    fn only_a_kind_of_place_needs_no_thought() {
        let line = |said: &str| known(said, &[], &Catalog::new(Vec::new())).map(|lines| lines.join(" | "));
        for (said, expected) in [
            ("en yakın eczane nerede", "near \"eczane\""),
            ("En yakın marketi bul", "near \"market\""),
            ("en yakın otobüs durağı nerede", "near \"otobüs durağı\""),
            ("yakınlarda bir bankamatik var mı", "near \"bankamatik\""),
            ("en yakın Lidl nerede", "near \"Lidl\""),
        ] {
            assert_eq!(line(said).as_deref(), Some(expected), "{said}");
        }
        for said in [
            "en yakın açık eczane nerede", "en yakın ucuz otel hangisi", "en yakın arkadaşım nerede", "en yakın toplantım nerede", "en yakın eczaneye yol tarifi aç", "en yakın eczaneyi haritada göster",
            "Eiffel Kulesi'ne en yakın otel nerede", "yakında yağmur var mı diye bak", "en yakın eczane kaçta kapanıyor",
        ] {
            assert_eq!(line(said), None, "{said}");
        }
    }
}
