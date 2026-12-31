//! How a name was compared before the names of the tables were read only once, kept word for word, and many things that may be
//! said, so that the tests can hold the two lookups against each other.

use super::{ENGLISH_PAGE_WORDS, PAGE_WORDS};
use crate::core::endings;
use crate::language::Language;

pub(in crate::abilities) fn parts(name: &str) -> (Vec<String>, bool) {
    let mut words = endings::words(name);
    let page_words: &[&str] = match Language::now() {
        Language::Turkish => &PAGE_WORDS,
        Language::English => {
            words.retain(|word| word != "and");
            &ENGLISH_PAGE_WORDS
        }
    };
    let is_page = words.len() > 1 && words.last().is_some_and(|last| page_words.contains(&last.as_str()));
    words.truncate(words.len() - usize::from(is_page));
    (words, is_page)
}

pub(in crate::abilities) fn is_meant(name: &str, said: &str) -> bool {
    let ((name, needs_word), (said, has_word)) = (parts(name), parts(said));
    let is_it = match Language::now() {
        Language::Turkish => endings::is_form_of(&said, &name, false),
        Language::English => said == name,
    };
    (has_word || !needs_word) && is_it
}

/// What Turkish and English hang on a name, what people add, and marks that dictation writes.
const BEHIND: [&str; 62] = [
    "i", "u", "yi", "yu", "e", "a", "ye", "ya", "de", "da", "den", "dan", "in", "un", "nin", "nun", "le", "la", "yle", "yla", "ni", "nu", "nde", "nda", "m", "im", "um", "miz", "muz", "imiz", "umuz", "imi",
    "'i", "’ı", "‘e", "`de", "'ye", "'nin", "' ı", ".", "?", "!", ",", "\"", " ayarları", " ayarlarını", " ayarı", " sayfası", " sayfasını", " bölümü", " menüsü", " settings", " setting", " page", " section", " menu",
    " and", " ayarları ayarları", " aç", " please", "'", " ",
];

const ALONE: [&str; 40] = [
    "", " ", "   ", "'", "’", ".", "?!", "İ", "ı", "I", "i", "İ'", "ayarları", "ayarlarım", "sayfası", "settings", "page", "menu", "and", "& and", "&", "aç", "kapat", "open", "komşunun köpeği", "komşunun köpeğini", "Spotify", "Spotify'ı",
    "Safari", "Kamera", "Camera", "Pil Sağlık", "yarın hava nasıl", "the neighbour's dog", "what time is it", "Ahmet'e yaz", "👍", "Wi Fi", "Wi‑Fi", "wi-fi’yi",
];

/// The old lookup takes milliseconds in a debug build, so there only every so many of the sentences are tried. All of them:
/// `cargo test --release --lib as_it_was`.
const EVERY: usize = if cfg!(debug_assertions) { 11 } else { 1 };

/// Every name of a page and of a switch as it is, written in other ways, cut off where a sentence is still being heard, and with
/// endings; then names made of pieces of them, the same at every run.
pub(in crate::abilities) fn sentences() -> Vec<String> {
    let names: Vec<&str> = super::every_name().chain(crate::abilities::switches::every_name()).collect();
    let mut all: Vec<String> = Vec::new();
    for (at, name) in names.iter().enumerate() {
        let capitals = name.chars().map(|letter| if letter == 'i' { "İ".to_owned() } else { letter.to_uppercase().to_string() }).collect::<String>();
        all.extend([(*name).to_owned(), name.to_lowercase(), name.to_uppercase(), capitals, name.replace('i', "ı"), name.replace(' ', "  "), name.replace(' ', "-"), name.replace('&', "and"), name.replace('&', "ve")]);
        all.extend([format!("\"{name}\""), format!("({name})"), format!("benim {name}"), format!("{name} {name}")]);
        // as it comes in while it is spoken
        all.extend(name.char_indices().skip(1).step_by(3).map(|(end, _)| name[..end].to_owned()));
        // a few for each name, and every one of them for some
        all.extend((0..5).map(|turn| format!("{name}{}", BEHIND[(at * 5 + turn) % BEHIND.len()])));
    }
    let words: Vec<&str> = names.iter().flat_map(|name| name.split_whitespace()).collect();
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut below = move |limit: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % limit as u64) as usize
    };
    for _ in 0..2500 {
        let mut said = match below(4) {
            0 => names[below(names.len())].to_owned(),
            _ => (0..1 + below(4)).map(|_| words[below(words.len())]).collect::<Vec<_>>().join(" "),
        };
        // a letter lost, doubled or changed
        let letters: Vec<char> = said.chars().collect();
        let at = below(letters.len());
        match below(5) {
            0 => said = letters.iter().enumerate().filter(|(index, _)| *index != at).map(|(_, letter)| letter).collect(),
            1 => said.push(letters[at]),
            2 => said = letters.iter().enumerate().map(|(index, letter)| if index == at { ['k', 'ğ', 'b', 'ı', 'İ', '\'', ' ', 'd'][below(8)] } else { *letter }).collect(),
            _ => {}
        }
        for _ in 0..below(3) {
            said.push_str(BEHIND[below(BEHIND.len())]);
        }
        all.push(said);
    }
    ALONE.iter().map(|said| (*said).to_owned()).chain(all.into_iter().step_by(EVERY)).collect()
}
