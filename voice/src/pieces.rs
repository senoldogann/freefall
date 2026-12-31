//! Cuts a text into the pieces of words the network knows, the way SentencePiece does for a byte pair model.

use std::collections::HashMap;

/// Stands for a space; every word begins with it.
const SPACE: char = '▁';

pub struct Pieces {
    /// A piece and its number. The smaller the number, the earlier it was learned and the earlier it is joined.
    numbers: HashMap<String, u32>,
    /// No piece has a space after its first letter, so that nothing is ever joined across the beginning of a word.
    words_stand_alone: bool,
}

impl Pieces {
    /// The pieces in the order of their numbers.
    pub fn new(pieces: Vec<String>) -> Self {
        let words_stand_alone = !pieces.iter().any(|piece| piece.chars().skip(1).any(|letter| letter == SPACE));
        Self { numbers: pieces.into_iter().zip(0..).collect(), words_stand_alone }
    }

    pub fn len(&self) -> usize {
        self.numbers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.numbers.is_empty()
    }

    pub fn knows(&self, letter: char) -> bool {
        letter == ' ' || self.numbers.contains_key(letter.encode_utf8(&mut [0; 4]) as &str)
    }

    /// The numbers of the pieces of a text. Letters nobody taught the network are left out.
    pub fn cut(&self, text: &str) -> Vec<u32> {
        let words = text.split_whitespace().collect::<Vec<_>>().join(&SPACE.to_string());
        if words.is_empty() {
            return Vec::new();
        }
        let line = format!("{SPACE}{words}");
        let mut found = Vec::new();
        if self.words_stand_alone {
            // every word by itself: the same pieces, and a long sentence costs no more than its words
            let beginnings = line.match_indices(SPACE).map(|(at, _)| at);
            let ends = beginnings.clone().skip(1).chain([line.len()]);
            beginnings.zip(ends).for_each(|(from, to)| self.join(&line[from..to], &mut found));
        } else {
            self.join(&line, &mut found);
        }
        found
    }

    /// Joins the letters of a text into pieces and adds their numbers to what was found.
    fn join(&self, text: &str, found: &mut Vec<u32>) {
        /// Of two neighbours that make no piece together.
        const NEVER: u32 = u32::MAX;
        let number = |from: usize, to: usize| self.numbers.get(&text[from..to]).copied();
        // where every part begins, and where the last one ends
        let mut edges: Vec<usize> = text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
        // the number of the piece that each part would make with the next one
        let mut pairs: Vec<u32> = edges.windows(3).map(|edges| number(edges[0], edges[2]).unwrap_or(NEVER)).collect();
        // the pair that was learned first is joined first, of two alike the left one, until nothing can be joined
        while let Some((_, at)) = pairs.iter().zip(0..).min().filter(|(pair, _)| **pair != NEVER) {
            edges.remove(at + 1);
            pairs.remove(at);
            // only the neighbours of the new part have changed
            for beside in at.saturating_sub(1)..pairs.len().min(at + 1) {
                pairs[beside] = number(edges[beside], edges[beside + 2]).unwrap_or(NEVER);
            }
        }
        found.extend(edges.windows(2).filter_map(|edges| number(edges[0], edges[1])));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces() -> Pieces {
        Pieces::new(["ar", "▁y", "▁yar", "ın", "▁", "y", "a", "r", "ı", "n"].map(String::from).to_vec())
    }

    #[test]
    fn what_was_learned_first_is_joined_first() {
        assert_eq!(pieces().cut("yarın"), [2, 3]);
        assert_eq!(pieces().cut("ay"), [4, 6, 5]);
    }

    #[test]
    fn spaces_count_once_and_unknown_letters_not_at_all() {
        assert_eq!(pieces().cut("  yar   yar "), pieces().cut("yar yar"));
        assert_eq!(pieces().cut("yarq"), [2]);
        assert!(pieces().cut(" ").is_empty());
    }

    /// The slow and plain way, as it was: all pairs of the whole text anew for every join.
    fn plainly(pieces: &Pieces, text: &str) -> Vec<u32> {
        let words = text.split_whitespace().collect::<Vec<_>>().join(&SPACE.to_string());
        if words.is_empty() {
            return Vec::new();
        }
        let mut parts: Vec<String> = std::iter::once(SPACE).chain(words.chars()).map(String::from).collect();
        while let Some((_, at)) = parts.windows(2).enumerate().filter_map(|(at, pair)| Some((pieces.numbers.get(&pair.concat())?, at))).min() {
            let right = parts.remove(at + 1);
            parts[at].push_str(&right);
        }
        parts.iter().filter_map(|part| pieces.numbers.get(part).copied()).collect()
    }

    /// The same numbers on every run.
    fn dice() -> impl FnMut(usize) -> usize {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        move |below| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % below as u64) as usize
        }
    }

    fn texts() -> Vec<String> {
        const WORDS: &str = "yarın saat on dörtte diş doktoru randevun var alarmı kurdum ışık İstanbul IŞIK çağrı öğle göğüs şemsiye \
                             the meeting is tomorrow at nine please remind me nothing was sent WhatsApp Safari TRT 14:00 3,5 %20 \
                             1.234.567 ₺250 Ayşe'ye \"deneme\" (evet) - ... ?! a o 🎉 👨‍👩‍👧 café ▁ x▁y ▁▁ q";
        let words: Vec<&str> = WORDS.split_whitespace().collect();
        let gaps = [" ", " ", " ", " ", "  ", "", ", ", ". ", "\n", "\t ", "\u{a0}", "\u{3000}"];
        let mut roll = dice();
        let mut texts: Vec<String> = (0..600).map(|_| (0..1 + roll(14)).map(|_| format!("{}{}", words[roll(words.len())], gaps[roll(gaps.len())])).collect()).collect();
        texts.extend(["", " ", "\n\t ", "a", " a ", "   yar    yar   ", "▁", "▁ ▁", "a▁b", "🎉", "e\u{301}", "\0"].map(String::from));
        // one very long word, the same letter again and again, and a text nobody would say in one breath
        texts.push("muvaffakiyetsizleştiricileştiriveremeyebileceklerimizdenmişsinizcesine".repeat(4));
        texts.extend([2, 3, 7, 200, 201].map(|length| "a".repeat(length)));
        texts.push("ab".repeat(150));
        texts
    }

    /// Every letter of the texts and, in no order that means anything, many runs of letters out of them.
    fn vocabulary(texts: &[String], across_words: bool) -> Vec<String> {
        let lines: Vec<Vec<char>> = texts.iter().map(|text| std::iter::once(SPACE).chain(text.split_whitespace().collect::<Vec<_>>().join("▁").chars()).collect()).collect();
        let mut found: Vec<String> = lines.iter().flatten().map(|letter| letter.to_string()).collect();
        found.sort();
        found.dedup();
        // one letter nobody knows, and runs of one letter, where only the order of joining tells the pieces
        found.retain(|letter| letter != "q");
        found.extend(["aa", "aaa", "aaaaa", "ab", "ba", "abab"].map(String::from));
        let mut roll = dice();
        while found.len() < 3_000 {
            let line = &lines[roll(lines.len())];
            let from = roll(line.len());
            let run = &line[from..line.len().min(from + 2 + roll(5))];
            if across_words || !run[1..].contains(&SPACE) {
                found.push(run.iter().collect());
            }
        }
        for at in (1..found.len()).rev() {
            found.swap(at, roll(at + 1));
        }
        found
    }

    #[test]
    fn every_text_is_cut_as_the_plain_way_cuts_it() {
        let texts = texts();
        for across_words in [false, true] {
            let pieces = Pieces::new(vocabulary(&texts, across_words));
            assert_eq!(pieces.words_stand_alone, !across_words);
            for text in &texts {
                assert_eq!(pieces.cut(text), plainly(&pieces, text), "across words: {across_words}, {text:?}");
            }
            let long = texts.join(" ").chars().take(5_000).collect::<String>();
            assert_eq!(pieces.cut(&long), plainly(&pieces, &long), "across words: {across_words}");
        }
    }

    #[test]
    fn a_piece_that_reaches_into_the_next_word_is_still_found() {
        let pieces = Pieces::new(["▁", "a", "b", "a▁", "a▁b", "▁a"].map(String::from).to_vec());
        assert!(!pieces.words_stand_alone);
        assert_eq!(pieces.cut("a b"), [0, 4]);
        assert_eq!(pieces.cut("a b"), plainly(&pieces, "a b"));
        assert!(!Pieces::new(vec!["▁▁".into()]).words_stand_alone);
    }
}
