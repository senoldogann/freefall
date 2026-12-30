//! What an English request is read by. Turkish tells the parts of a sentence apart by what hangs on a name; English only by the words around it, so what
//! a star stands for is looked at harder here. Whatever is not certain is left to somebody who thinks.

use super::habit::Word;
use super::words::fold;

/// Said before a request and of no part in it.
const OPENERS: [&[&str]; 10] = [&["hey", "freefall"], &["freefall"], &["hey"], &["okay"], &["ok"], &["please"], &["can", "you"], &["could", "you"], &["would", "you"], &["will", "you"]];
/// Only this much is taken off the end. "Thanks", "now" and "for me" may be what he wants written.
const CLOSER: &str = "please";

/// Words that begin another request or take the first one back.
const TURNS: [&str; 15] = ["and", "then", "but", "no", "wait", "actually", "sorry", "instead", "nevermind", "never", "scratch", "except", "after", "before", "or"];
/// What people have a phone do.
const ORDERS: [&str; 62] = [
    "open", "close", "call", "send", "write", "type", "play", "pause", "stop", "turn", "switch", "delete", "remove", "add", "create", "search", "find", "show", "go", "read", "buy", "order", "install", "download", "share",
    "message", "email", "unlock", "mute", "unmute", "take", "make", "reply", "remind", "set", "enable", "disable", "cancel", "book", "post", "follow", "text", "lock", "update", "check", "pay", "launch", "get", "tell",
    "ask", "quit", "kill", "shut", "start", "resume", "skip", "dim", "increase", "decrease", "raise", "lower", "uninstall",
];
/// These stand inside names, "Text Size" and "Software Update", so after the first word of a name they do not count.
const ALSO_IN_NAMES: [&str; 5] = ["text", "lock", "update", "check", "pay"];
/// Stand for somebody or something that only he and Claude can tell: "open it", "the second one".
const POINTERS: [&str; 50] = [
    "i", "me", "we", "us", "you", "he", "him", "she", "they", "them", "it", "myself", "yourself", "this", "that", "these", "those", "one", "ones", "something", "someone", "somebody", "anything", "anyone", "everything", "everyone",
    "all", "every", "some", "any", "first", "second", "third", "last", "next", "previous", "latest", "recent", "other", "another", "same", "who", "whom", "which", "what", "where", "how", "why", "here", "there",
];
/// "My mom" is somebody, "my bank" has to be found.
const WHOSE: [&str; 7] = ["my", "your", "his", "her", "its", "our", "their"];
const ARTICLES: [&str; 2] = ["a", "an"];
const PEOPLE: [&str; 30] = [
    "mom", "mum", "mother", "dad", "father", "wife", "husband", "boss", "brother", "sister", "son", "daughter", "partner", "girlfriend", "boyfriend", "grandma", "grandpa", "grandmother", "grandfather", "uncle", "aunt",
    "friend", "cousin", "niece", "nephew", "fiance", "fiancee", "flatmate", "roommate", "doctor",
];
/// Say when, and not what.
const TIMES: [&str; 14] = ["today", "tonight", "tomorrow", "yesterday", "now", "later", "soon", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
/// Say more about a thing than what it is called: "Spotify for kids".
const FURTHER: [&str; 19] = ["for", "from", "with", "in", "on", "at", "to", "about", "near", "by", "without", "like", "into", "as", "if", "when", "while", "because", "until"];
/// After "saying", these say what to write about and are not the text itself.
const ABOUT: [&str; 6] = ["something", "anything", "whatever", "that", "if", "whether"];
/// By which something is sent, and after which words: "saying hi on Telegram" is not all to be written.
const CARRIERS: [&str; 13] = ["whatsapp", "telegram", "instagram", "messenger", "signal", "imessage", "email", "mail", "sms", "messages", "snapchat", "discord", "slack"];
const BY: [&str; 6] = ["on", "via", "in", "by", "through", "using"];
/// Only after one of these are the words he said the words to write.
const DICTATING: [&str; 2] = ["saying", "says"];
/// With which something new is got.
const GETTING: [&str; 6] = ["download", "install", "get", "buy", "order", "purchase"];
/// Whoever wants something played means a song of that name and not his mother.
const WORKS: [&str; 6] = ["play", "listen", "watch", "download", "install", "stream"];
/// A name after one of these is somebody.
const TOWARDS: [&str; 8] = ["call", "text", "message", "email", "facetime", "ring", "send", "to"];
/// Say only that something is to be seen.
const SHOWING: [&str; 15] = ["open", "show", "go", "to", "find", "get", "view", "see", "the", "a", "page", "screen", "section", "me", "of"];

/// The request without what is added at its end and means nothing: "for me", "now", "please". Only for what writes, sends and searches nothing,
/// where these may belong to the text.
pub fn without_afterthoughts(said: &str) -> String {
    let words: Vec<&str> = said.split_whitespace().collect();
    let plain: Vec<String> = words.iter().map(|word| fold(&word.to_lowercase()).trim().to_owned()).collect();
    let mut end = words.len();
    loop {
        end -= match &plain[..end] {
            [_, .., last] if last == "please" || last == "now" => 1,
            [_, .., before, last] if before == "for" && last == "me" => 2,
            _ => break,
        };
    }
    words[..end].join(" ")
}

fn is_in(list: &[&str], word: &Word) -> bool {
    list.contains(&word.plain.as_str())
}

/// The request without what only is polite around it. Words in the middle stay, they may be part of a text.
pub(super) fn without_courtesies(mut words: Vec<Word>) -> Vec<Word> {
    let opener = |words: &[Word]| OPENERS.iter().find(|opener| words.len() > opener.len() && opener.iter().zip(words).all(|(said, word)| word.plain == *said)).map(|opener| opener.len());
    while let Some(length) = opener(&words) {
        words.drain(..length);
    }
    while words.len() > 1 && words.last().is_some_and(|word| word.plain == CLOSER) {
        words.pop();
    }
    words
}

pub(super) fn is_turn(word: &Word) -> bool {
    is_in(&TURNS, word) || word.plain == "dont"
}

pub(super) fn is_order(word: &Word) -> bool {
    is_in(&ORDERS, word)
}

pub(super) fn is_showing(word: &Word) -> bool {
    is_in(&SHOWING, word)
}

pub(super) fn is_work(word: &Word) -> bool {
    is_in(&WORKS, word)
}

pub(super) fn is_getting(word: &Word) -> bool {
    is_in(&GETTING, word)
}

pub(super) fn is_dictating(word: &Word) -> bool {
    is_in(&DICTATING, word)
}

pub(super) fn is_towards_somebody(word: &Word) -> bool {
    is_in(&TOWARDS, word)
}

/// "Anna's favorite game" and "Spotify for kids" are parts of a sentence and nothing one could look up under that name.
pub(super) fn is_one_thing(words: &[Word]) -> bool {
    let is_owned = |word: &Word| ["'s", "’s"].iter().any(|ending| word.said.ends_with(ending));
    let before = words.split_last().map_or(words, |(_, before)| before);
    !words.iter().any(is_turn) && !before.iter().any(is_owned) && (words.len() < 2 || !words.iter().any(|word| is_in(&FURTHER, word)))
}

/// "Spotify tomorrow" and "Mom call Dad" say more than what somebody or something is called.
pub(super) fn is_more_than_a_name(words: &[Word]) -> bool {
    words.len() > 1 && (words.iter().any(|word| is_in(&TIMES, word)) || words[1..].iter().any(|word| is_order(word) && !is_in(&ALSO_IN_NAMES, word)))
}

/// Whether the words point at something, or describe it: "the second one", "my bank", "a puzzle game".
pub(super) fn is_pointing(words: &[Word]) -> bool {
    match words {
        [whose, people @ ..] if is_in(&WHOSE, whose) && !people.is_empty() => !people.iter().all(|word| is_in(&PEOPLE, word)),
        _ => words.iter().any(|word| is_in(&POINTERS, word) || is_in(&WHOSE, word)) || words.first().is_some_and(|word| words.len() > 1 && is_in(&ARTICLES, word)),
    }
}

/// Whether what stands after "saying" only tells what to write about, or ends with where to send it.
pub(super) fn is_more_than_the_text(words: &[Word]) -> bool {
    let is_sent_so = matches!(words, [.., by, carrier] if is_in(&BY, by) && is_in(&CARRIERS, carrier));
    words.first().is_some_and(|word| is_in(&ABOUT, word)) || is_sent_so
}

/// "Download a puzzle game" and "get Spotify for the kids" say more than what something is called.
pub(super) fn is_wished_for(words: &[Word]) -> bool {
    words.len() > 1 && (words.first().is_some_and(|word| is_in(&ARTICLES, word) || ["some", "any"].contains(&word.plain.as_str())) || words.iter().any(|word| word.plain == "for"))
}

/// "Open the second one", "send it to them": one of what was just named. "What time is it" names nothing.
pub(super) fn chooses(said: &[Word]) -> bool {
    let is_one = |word: &Word| ["one", "ones", "other", "another", "first", "second", "third", "fourth"].contains(&word.plain.as_str());
    let is_meant = |two: &[Word]| is_order(&two[0]) && ["it", "that", "them", "him", "her"].contains(&two[1].plain.as_str());
    said.iter().any(is_one) || said.windows(2).any(is_meant)
}

/// "Your mom", as somebody says it who speaks to the owner.
pub(super) fn is_of_yours(said: &[Word]) -> bool {
    said.windows(2).any(|two| two[0].plain == "your" && is_in(&PEOPLE, &two[1]))
}
