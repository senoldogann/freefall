//! What a text has to look like before the network reads it. Numbers and signs are words already when it comes here.
//! The rules are the ones the makers of the weights found out (github.com/witetech/pocket-tts-turkish, frontend.py).

use crate::pieces::Pieces;

/// One sentence after the other: the network learned from single sentences.
pub fn sentences(text: &str, pieces: &Pieces) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = String::new();
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        current.push(letter);
        let is_end = letter == '\n' || ".!?…".contains(letter) && letters.peek().is_none_or(|next| next.is_whitespace());
        if is_end || letters.peek().is_none() {
            found.push(std::mem::take(&mut current));
        }
    }
    found.iter().map(|sentence| readable(sentence, pieces)).filter(|sentence| sentence.chars().any(char::is_alphanumeric)).collect()
}

/// Only letters the network knows, a small one first and a full stop at the end: a capital at the beginning is often
/// swallowed, and without an end the last word is repeated.
fn readable(sentence: &str, pieces: &Pieces) -> String {
    let mut fitting = String::new();
    for letter in sentence.chars() {
        match letter {
            'w' => fitting.push('v'),
            'W' => fitting.push('V'),
            'x' => fitting.push_str("ks"),
            'X' => fitting.push_str("Ks"),
            'q' => fitting.push('k'),
            'Q' => fitting.push('K'),
            '’' | '\'' => {}
            '…' => fitting.push('.'),
            _ => fitting.push(if pieces.knows(letter) { letter } else { ' ' }),
        }
    }
    let mut words = fitting.split_whitespace().collect::<Vec<_>>().join(" ");
    for mark in [".", ",", "!", "?", ":", ";"] {
        words = words.replace(&format!(" {mark}"), mark);
    }
    let mut letters = words.chars();
    let first = match (letters.next(), letters.clone().next()) {
        // "TRT" and "A" stay as they are
        (Some(first), Some(second)) if first.is_uppercase() && second.is_lowercase() => match first {
            'I' => "ı".to_string(),
            'İ' => "i".to_string(),
            other => other.to_lowercase().collect(),
        },
        (Some(first), _) => first.to_string(),
        (None, _) => return words,
    };
    let sentence = format!("{first}{}", letters.as_str());
    match sentence.chars().last() {
        Some('.' | '!' | '?') => sentence,
        Some(',' | ';' | ':' | '-') => format!("{}.", &sentence[..sentence.len() - 1]),
        _ => format!("{sentence}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces() -> Pieces {
        Pieces::new("abcçdefgğhıijklmnoöprsştuüvyzABCÇDEFGĞHIİJKLMNOÖPRSŞTUÜVYZ.,!?:;-".chars().map(String::from).collect())
    }

    #[test]
    fn every_sentence_stands_alone_and_ends() {
        assert_eq!(sentences("Tamam. Alarmı kurdum", &pieces()), ["tamam.", "alarmı kurdum."]);
        assert_eq!(sentences("İyi mi? Işık açık:", &pieces()), ["iyi mi?", "ışık açık."]);
        assert_eq!(sentences("TRT açıldı.", &pieces()), ["TRT açıldı."]);
    }

    #[test]
    fn foreign_letters_become_turkish_ones() {
        assert_eq!(sentences("WhatsApp'ı açtım 🎉", &pieces()), ["vhatsAppı açtım."]);
        assert_eq!(sentences("  \n ... ", &pieces()), [String::new(); 0]);
    }
}
