//! What there is to learn from a way that worked, before anybody is asked to make a habit of it.

use super::action::{self, Action};
use super::job::Alone; use super::words::fold;

/// Why nothing is learned from something that was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nothing {
    /// It did not work, or it goes on as a job.
    Unfinished,
    /// He only wanted it known.
    Telling,
    OnlyOpened,
    /// Already the first step was one that is another one the next time, such as an alarm or a question for the internet.
    NoWay,
    /// Already the first step was one that nobody saw the effect of.
    Unseen,
    /// The teacher finds nothing in it that comes back.
    Declined,
    /// The teacher's lines cannot be carried out.
    Unreadable,
    /// They do something else than what worked.
    Unproven,
    /// They would do for everybody what is right for one.
    ForOne,
    /// They would do it for requests that nobody has made, such as "* sayfasını aç" for one app that he did not name.
    TooWide,
    /// They speak of something he had only heard just before.
    Elsewhere,
    /// It is known already, and better than this.
    Worse,
}

impl Nothing {
    /// For the log, which never tells what was said.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Unfinished => "unfinished",
            Self::Telling => "telling",
            Self::OnlyOpened => "only opened",
            Self::NoWay => "no way before an order",
            Self::Unseen => "no way before a doubt",
            Self::Declined => "declined",
            Self::Unreadable => "unreadable",
            Self::Unproven => "unproven",
            Self::ForOne => "for one",
            Self::TooWide => "too wide",
            Self::Elsewhere => "about what he heard before",
            Self::Worse => "worse",
        }
    }
}

/// The lines that can be the same the next time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stretch {
    pub lines: Vec<String>,
    /// It ends only because nobody saw whether the next step worked. The next time that may be clear.
    pub is_cut: bool,
}

/// What our app or somebody else does by itself carries a date that will be over the next time or asks for what is new, and what is handed on
/// was read that day.
const NEW_EACH_TIME: [&str; 10] = ["alarm ", "timer ", "remind ", "event ", "agenda ", "weather ", "near ", "schedule ", "web ", "keep "];

/// Whether a way does something with a word that he had only heard before and did not say: the next time it would be another one.
pub fn is_about(way: &[String], heard: &str, said: &str) -> bool {
    const SHORT: usize = 4;
    let words = |text: &str| fold(&text.replace("%20", " ")).split_whitespace().filter(|word| word.chars().count() >= SHORT).map(str::to_owned).collect::<Vec<_>>();
    let (heard, said) = (words(heard), words(said));
    way.iter().filter(|line| !line.starts_with("done ") && !line.starts_with("answer ")).flat_map(|line| words(line)).any(|word| heard.contains(&word) && !said.contains(&word))
}

/// Whether a way leads to a place on the map of which he said nothing: it was heard some time before, and the next time it is another one.
pub fn is_to_an_unsaid_place(way: &[String], said: &str) -> bool {
    let said = fold(said);
    let places = way.iter().filter_map(|line| line.split_once("\"maps:").map(|(_, link)| link)).flat_map(|link| link.split(['?', '&'])).filter_map(|field| field.strip_prefix("q=").or_else(|| field.strip_prefix("daddr=")));
    places.map(|place| fold(&place.replace("%20", " "))).any(|place| !place.split_whitespace().any(|word| said.contains(&format!(" {word}"))))
}

/// The part of a way that can be known the next time: all of it, or what comes before somebody has to think again. `gap` tells after how many
/// lines something was done that nobody saw the effect of.
pub fn stretch(way: &[String], gap: Option<usize>) -> Result<Stretch, Nothing> {
    let new = way.iter().position(|line| NEW_EACH_TIME.iter().any(|order| line.starts_with(order)));
    let is_cut = gap.is_some_and(|gap| new.is_none_or(|new| gap <= new));
    let lines = match (if is_cut { gap } else { new }, is_cut) {
        (Some(0), true) => return Err(Nothing::Unseen),
        (Some(0), false) => return Err(Nothing::NoWay),
        (Some(end), _) => until_a_look(&way[..end]),
        (None, _) => straight(way),
    };
    let is_only_open = lines.iter().filter(|line| !line.starts_with("done")).all(|line| line.starts_with("open ") && !line.contains("\" at \""));
    if is_only_open { Err(Nothing::OnlyOpened) } else { Ok(Stretch { lines, is_cut }) }
}

/// Whether somebody has to look at what these lines lead to.
pub fn ends_open(lines: &[String]) -> bool {
    lines.last().is_some_and(|line| line == "look" || line.starts_with("read "))
}

/// These lines, and then somebody looks at what they led to.
fn until_a_look(lines: &[String]) -> Vec<String> {
    lines.iter().cloned().chain((!ends_open(lines)).then(|| "look".to_owned())).collect()
}

/// The same lines for somebody who has to read what they lead to and to hand it on, and who writes himself how it ended.
pub fn to_be_read(lines: &[String]) -> Vec<String> {
    let is_end = |line: &&String| ["done", "answer", "expect "].iter().any(|word| line.starts_with(word));
    let end = lines.iter().rposition(|line| !is_end(&line)).map_or(0, |last| last + 1);
    until_a_look(&lines[..end])
}

/// What is known for a part of a job, asked for with the words it has of its own. It has to stay in the app of the part, where its proof will be
/// looked for, and what others need of it is read by whoever hands it on.
pub fn for_part<T>(part: &Alone, is_its_app: impl Fn(&str) -> bool, known: impl Fn(&str) -> Option<(T, Vec<String>)>) -> Option<(T, Vec<String>)> {
    let (from, lines) = part.short.iter().chain([&part.said]).filter_map(|said| known(said)).find(|(_, lines)| stays_in(lines, &is_its_app))?;
    Some((from, if part.is_handed_on { to_be_read(&lines) } else { lines }))
}

const SETTINGS: &str = "Ayarlar";

/// Whether these lines begin somewhere, whatever is on the screen, and go to no other app than this one. What the phone does at once belongs to
/// its settings: "sesi kapat" in YouTube is about a video, and "her şeyi kapat" in Safari about its tabs.
fn stays_in(lines: &[String], is_app: impl Fn(&str) -> bool) -> bool {
    let begins = lines.first().is_some_and(|line| matches!(action::parse(line), Ok(Action::Open { .. } | Action::Find { .. } | Action::Deed(_))));
    begins && lines.iter().all(|line| match action::parse(line) {
        Ok(Action::Open { app, .. } | Action::Find { app, .. }) => is_app(&app),
        Ok(Action::Deed(_)) => is_app(SETTINGS),
        parsed => parsed.is_ok(),
    })
}

/// A look that led to nothing but "done" only made sure, which the next time nobody has to do.
fn straight(way: &[String]) -> Vec<String> {
    let follows_done = |at: usize| way.get(at + 1).is_some_and(|line| line.starts_with("done"));
    way.iter().enumerate().filter(|(at, line)| line.trim() != "look" || !follows_done(*at)).map(|(_, line)| line.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_he_did_not_say_is_not_learned() {
        let way = |link: &str| vec![format!("open \"Harita\" at \"{link}\""), "done \"Açık.\"".to_owned()];
        for (link, said, is_unsaid) in [
            ("maps://?daddr=BİM, Ata Sk.", "yol tarifi aç", true), ("maps://?q=Yliopiston%20Apteekki&dirflg=w", "haritada göster", true),
            ("maps://?daddr=Kadıköy&dirflg=d", "Kadıköy'e yol tarifi aç", false), ("maps://?q=Ayasofya, İstanbul", "Ayasofya'yı haritada göster", false),
        ] {
            assert_eq!(is_to_an_unsaid_place(&way(link), said), is_unsaid, "{link}");
        }
        assert!(!is_to_an_unsaid_place(&["open \"Saat\"".to_owned()], "saati aç"));
    }

    #[test]
    fn what_he_had_only_heard_is_not_learned() {
        let heard = "En yakını Yliopiston Apteekki, 60 metre, Mannerheimintie.";
        let map = list(&["open \"Harita\" at \"maps://?q=Yliopiston%20Apteekki\"", "done \"Açık.\""]);
        assert!(is_about(&map, heard, "haritada göster") && !is_about(&map, heard, "Yliopiston Apteekki sayfasını haritada göster") && !is_about(&map, "Saat 12.40.", "haritada göster"));
        assert!(!is_about(&list(&["find \"App Store\" \"Spotify\"", "done \"Yliopiston\""]), heard, "Spotify sayfasını aç"));
    }

    fn list(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn a_way_is_learned_up_to_where_somebody_has_to_think_again() {
        let learned = |way: &[&str], gap: Option<usize>| stretch(&list(way), gap).map(|stretch| (stretch.lines.join(" | "), stretch.is_cut));
        let whole = |text: &str| Ok((text.to_owned(), false));
        for (way, expected) in [
            // looking only to make sure is not learned
            (&["find \"Harita\" \"eczane\"", "look", "done \"Açık.\""][..], whole("find \"Harita\" \"eczane\" | done \"Açık.\"")),
            (&["find \"Harita\" \"eczane\"", "look", "tap \"X\"", "done \"Açık.\""], whole("find \"Harita\" \"eczane\" | look | tap \"X\" | done \"Açık.\"")),
            (&["open \"Netflix\"", "look", "done \"Açık.\""], Err(Nothing::OnlyOpened)),
            (&["open \"Netflix\"", "look", "web \"kaç sezon\"", "answer \"Üç.\""], whole("open \"Netflix\" | look")),
            (&["open \"Netflix\"", "tap \"Listem\"", "web \"kaç sezon\"", "answer \"Üç.\""], whole("open \"Netflix\" | tap \"Listem\" | look")),
            (&["open \"Hava Durumu\"", "read down 5", "keep tahmin \"kar\"", "done \"Kar.\""], whole("open \"Hava Durumu\" | read down 5")),
            (&["web \"kaç sezon\"", "answer \"Üç.\""], Err(Nothing::NoWay)),
        ] {
            assert_eq!(learned(way, None), expected, "{way:?}");
        }
        let way = ["open \"Spotify\"", "tap \"Oynat\"", "look", "web \"kim söylüyor\"", "done \"Çalıyor.\""];
        assert_eq!(learned(&way, Some(1)), Ok(("open \"Spotify\" | look".to_owned(), true)));
        assert_eq!(learned(&way, Some(4)), whole("open \"Spotify\" | tap \"Oynat\" | look"));
        assert_eq!(learned(&way, Some(0)), Err(Nothing::Unseen));
    }

    #[test]
    fn whoever_hands_something_on_reads_it_first() {
        let read = |way: &[&str]| to_be_read(&list(way)).join(" | ");
        assert_eq!(read(&["open \"Hava Durumu\"", "look"]), "open \"Hava Durumu\" | look");
        assert_eq!(read(&["open \"Ayarlar\"", "tap \"Hakkında\"", "answer value of \"iOS Sürümü\""]), "open \"Ayarlar\" | tap \"Hakkında\" | look");
        assert_eq!(read(&["find \"Harita\" \"eczane\"", "expect \"eczane\"", "done \"Açık.\""]), "find \"Harita\" \"eczane\" | look");
        let stays = |way: &[&str]| stays_in(&list(way), |app| app == "WhatsApp");
        assert!(stays(&["find \"WhatsApp\" \"Ali\"", "tap \"Ali\"", "look"]) && !stays(&["find \"Mesajlar\" \"Ali\"", "tap \"Ali\""]) && !stays(&["tap \"Ali\""]) && !stays(&[]));
        assert!(!stays(&["sound 0"]) && !stays(&["close all"]) && stays_in(&list(&["dark on"]), |app| app == SETTINGS));
    }
}
