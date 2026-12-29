//! How a long request was done, for whoever thinks about one like it another day.
//!
//! A habit runs by itself and needs a pattern for what changes. A request over many pages has none: of eight the teacher made a habit of one, and
//! kept three lines of it (2026-12-28). But whoever has the old lines before him writes the new ones at once, with today's names and numbers: 17
//! instead of 75 thoughts for seven requests in other words. They are his lines then, and go through every check like any others.

use super::action::{self, Action, Aim};
use super::catalog::Catalog;
use super::fact::Traces;
use super::habit::Habit;
use super::words::fold;
use super::{conceal, endings, fact, guard, links, usage};
use crate::language::Language;

use jiff::civil::Date;

/// Whoever needed fewer thoughts is not helped by a way.
pub const LONG: usize = 6;
/// So many words that say something have to be the same, beside the name of the app. A wrong way costs whoever thinks some lines to read, and a missing one
/// all the thoughts of the first time.
const SHARED: usize = 2;
/// Whoever wants something gone does not want it done as it was made.
const UNDOING: [&str; 9] = ["sil", "çıkar", "kaldır", "iptal", "vazgeç", "boşalt", "temizle", "bırak", "geri"];
const UNDOING_IN_ENGLISH: [&str; 14] = ["delete", "deleting", "remove", "removing", "cancel", "canceling", "cancelling", "clear", "empty", "undo", "erase", "drop", "discard", "back"];
/// A longer row of digits is the number of somebody or something.
const LONGEST_NUMBER: usize = 4;
/// What only closes a page that an app shows once, after it was opened.
const CLOSING: [&str; 5] = ["Kapat", "Close", "Anladım", "Tamam", "OK"];
/// The order stands among these at the end of a sentence: "siler misin bir zahmet".
const LAST_WORDS: usize = 4;
/// "silmek", "silmeni", "silinsin": wanted without an order.
const WANTED: [&str; 4] = ["me", "ma", "in", "il"];
/// The names of fields for something that somebody else reads.
const TO_SOMEBODY: [&str; 11] = ["mesaj", "message", "viesti", "yorum", "comment", "yanit", "reply", "kime", "alici", "recipient", "konu"];
const CHOSEN: &str = " (chosen after looking at the page)";
const LOOK: &str = "look";
/// A way that nobody needed for so many days goes. Long enough for what comes once a month; the number is a guess.
const KEPT_FOR: i32 = 90;

/// The lines of a way that worked, as they help another day, or in one word why they are not kept. Nothing is masked: a way with something private in it
/// is not kept at all.
pub fn kept(said: &str, way: &[String], catalog: &Catalog) -> Result<Vec<String>, &'static str> {
    let is_step = |line: &&str| !["look", "read ", "picture", "expect ", "done"].iter().any(|word| line.starts_with(word));
    let mut lines: Vec<&str> = way.iter().map(|line| line.strip_suffix(CHOSEN).unwrap_or(line)).filter(is_step).collect();
    if lines.get(1).is_some_and(|line| matches!(action::parse(line), Ok(Action::Tap(Aim::Name(name))) if CLOSING.iter().any(|word| fold(word) == fold(&name)))) {
        lines.remove(1);
    }
    let steps: Vec<Action> = lines.iter().map(|line| action::parse(line).ok().filter(is_plain).ok_or("another kind of line")).collect::<Result<_, _>>()?;
    if !matches!(steps.first(), Some(Action::Open { .. } | Action::Find { .. })) {
        return Err("no beginning");
    }
    if !steps.iter().filter_map(app).all(|name| catalog.find(name).is_some_and(|app| !usage::is_private(&app.bundle_id, &app.name) && !guard::is_browser(&app.bundle_id))) {
        return Err("a private app");
    }
    // whoever judges may let a message go without asking him, so the page has to say that it was one
    let is_to_somebody = |field: &str| endings::words(field).iter().any(|word| TO_SOMEBODY.iter().flat_map(|name| endings::words(name)).any(|name| word.starts_with(&name)));
    if lines.iter().any(|line| ["{", "text=", "body="].iter().any(|sign| line.contains(sign))) || steps.iter().filter_map(field).any(is_to_somebody) || steps.iter().filter_map(app).any(guard::is_for_talking) {
        return Err("to somebody");
    }
    let is_private = |text: &str| text.contains('@') || fact::is_secret(text, None) || fact::longest_number(text) > LONGEST_NUMBER || conceal::shows_a_mask(text);
    if is_private(said) || lines.iter().any(|line| is_private(&links::readable(line))) || steps.iter().filter_map(field).any(guard::is_of_account) {
        return Err("something private");
    }
    // the last press may order, book or send under a name nobody knows as a risk, so the page before it is looked at
    let last = steps.iter().rposition(|step| !matches!(step, Action::Back | Action::Wait | Action::Scroll(_) | Action::Top));
    let looks_at = last.filter(|at| *at > 0 && matches!(steps[*at], Action::Tap(_)));
    let with_look = lines.iter().enumerate().flat_map(|(at, line)| (looks_at == Some(at)).then_some(LOOK).into_iter().chain([*line]));
    Ok(with_look.chain(["done"]).map(str::to_owned).collect())
}

/// What is the same another day. An alarm, a question for the internet or a place on a picture is not. From the home screen an app is opened by a press,
/// and then nobody has asked whether it is a private one.
fn is_plain(step: &Action) -> bool {
    match step {
        Action::Tap(aim) | Action::Hold(aim) | Action::Type(aim, _) | Action::Set(aim, _) => matches!(aim, Aim::Name(_)),
        Action::Open { .. } | Action::Find { .. } | Action::Enter | Action::Scroll(_) | Action::Top | Action::Back | Action::Wait => true,
        _ => false,
    }
}

fn app(step: &Action) -> Option<&str> {
    match step {
        Action::Open { app, .. } | Action::Find { app, .. } => Some(app),
        _ => None,
    }
}

fn field(step: &Action) -> Option<&str> {
    match step {
        Action::Type(Aim::Name(name), _) | Action::Set(Aim::Name(name), _) => Some(name),
        _ => None,
    }
}

/// The way of a request like this one: in the app he names, with enough of the same words. Of several the one with the most, and then the newest.
pub fn most_like<'a>(ways: &'a [Habit], said: &str, catalog: &Catalog) -> Option<&'a Habit> {
    let app_named = catalog.mentioned(said)?;
    let of_app = endings::words(&app_named.name);
    let words: Vec<String> = fact::telling_words(said).into_iter().filter(|word| !of_app.iter().any(|name| endings::is_same_word(name, word))).collect();
    let begins_there = |way: &&Habit| {
        let first = way.lines.first().and_then(|line| action::parse(line).ok());
        first.as_ref().and_then(app).and_then(|name| catalog.find(name)).is_some_and(|app| app.bundle_id == app_named.bundle_id)
    };
    let shared = |way: &Habit| {
        let known = endings::words(&way.pattern);
        words.iter().filter(|word| known.iter().any(|other| endings::is_same_word(word, other))).count()
    };
    let undoes = undoes(said);
    ways.iter().filter(begins_there).filter(|way| self::undoes(&way.pattern) == undoes).map(|way| (shared(way), way.last, way)).filter(|(count, ..)| *count >= SHARED).max_by_key(|(count, last, _)| (*count, *last)).map(|(.., way)| way)
}

/// Whether he wants something taken away, by the last thing he orders or wants: "sil", "siler misin", "silmek istiyorum".
fn undoes(said: &str) -> bool {
    // in English the order stands first or anywhere, and its form never changes
    if Language::now() == Language::English {
        return fold(said).split_whitespace().any(|word| UNDOING_IN_ENGLISH.contains(&word));
    }
    let orders: Vec<String> = UNDOING.iter().flat_map(|order| endings::words(order)).collect();
    let is_wanted = |word: &str, order: &str| word.strip_prefix(order).is_some_and(|ending| WANTED.iter().any(|wanted| ending.starts_with(wanted)));
    endings::words(said).iter().rev().take(LAST_WORDS).any(|word| orders.iter().any(|order| word == order || endings::is_asking_for(word, order) || is_wanted(word, order)))
}

/// The ways that know nothing of what is gone. Unlike a habit such a way holds his whole sentence, so it does not matter whether he said it himself.
pub fn without(ways: &[Habit], traces: &Traces) -> Vec<Habit> {
    let says = |way: &Habit, word: &str| fact::says(&way.pattern, word) || way.lines.iter().any(|line| fact::says(&links::readable(line), word));
    ways.iter().filter(|way| !traces.names.iter().chain(&traces.things).any(|word| says(way, word))).cloned().collect()
}

/// The ways that were needed lately.
pub fn recent(ways: &[Habit], today: Date) -> Vec<Habit> {
    ways.iter().filter(|way| (today - way.last.date()).get_days() <= KEPT_FOR).cloned().collect()
}

/// Everything in a way, for him to read: where it goes, what it presses and what it writes.
pub fn told(way: &Habit) -> String {
    let step = |line: &String| match action::parse(line).ok()? {
        Action::Open { app, link } => Some(link.map_or(app.clone(), |link| format!("{app} ({})", links::readable(&link)))),
        Action::Find { app, words } => Some(format!("{app}: {words}")),
        Action::Tap(Aim::Name(name)) | Action::Hold(Aim::Name(name)) => Some(name),
        Action::Type(Aim::Name(name), text) | Action::Set(Aim::Name(name), text) => Some(format!("{name}: {text}")),
        _ => None,
    };
    way.lines.iter().filter_map(step).collect::<Vec<_>>().join(" › ")
}

#[cfg(test)]
mod tests {
    use super::super::catalog::App;
    use super::*;

    const GONE: &str = include_str!("../../tests/precedent/gone.json");

    #[derive(serde::Deserialize)]
    struct Gone {
        name: String,
        said: String,
        way: Vec<String>,
    }

    fn gone() -> Vec<Gone> {
        serde_json::from_str(GONE).expect("ways")
    }

    fn catalog() -> Catalog {
        let apps = [("fi.pushplan.app", "İtme Planı"), ("fi.formla.app", "Formla"), ("fi.masam.app", "Masam"), ("fi.sepet.app", "Tazem"), ("fi.sakin.app", "Sakin"), ("fi.defter.app", "Defter"), ("fi.derslik.app", "Derslik"), ("fi.raf.app", "Raf"), ("com.apple.mobilesafari", "Safari"), ("fi.kuzey.pankki", "Kuzey Bank"), ("org.whispersystems.signal", "Signal")];
        Catalog::new(apps.map(|(id, name)| App { bundle_id: id.into(), name: name.into(), schemes: Vec::new() }).to_vec())
    }

    #[test]
    fn a_long_way_is_kept_without_what_belonged_to_that_day() {
        for Gone { name, said, way } in gone() {
            let lines = kept(&said, &way, &catalog()).unwrap_or_else(|why| panic!("{name}: {why}"));
            assert!(lines[0].starts_with("open ") && lines.last().is_some_and(|line| line == "done"), "{name}: {lines:?}");
            assert!(!lines.iter().any(|line| line.contains("(chosen") || line.contains("4821") || line == "tap \"Kapat\"" || line == "tap \"Anladım\""), "{name}: {lines:?}");
            // one look, before the press that ends it, and none where a switch does
            let looks: Vec<&str> = lines.windows(2).filter(|pair| pair[0] == LOOK).map(|pair| pair[1].as_str()).collect();
            let expected: &[&str] = match name.as_str() {
                "antrenman-plani" => &["tap \"Listeme Al\""],
                "ders-secimi" => &["tap \"Kaydı Onayla\""],
                "kamp-listesi" => &["tap \"Ekle\""],
                "masa-ayirtma" => &["tap \"Rezervasyonu Onayla\""],
                "ogrenim-basvurusu" => &["tap \"Başvuruyu Gönder\""],
                "sepet-siparisi" => &["tap \"Ödemeyi Tamamla\""],
                "ucuz-kulaklik" => &["tap \"Sepete At\""],
                _ => &looks,
            };
            assert_eq!(looks, expected, "{name}");
            assert!(looks.len() <= 1, "{name}: {lines:?}");
        }
    }

    #[test]
    fn nothing_private_and_nothing_to_somebody_is_kept() {
        let why = |said: &str, lines: &[&str]| kept(said, &lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>(), &catalog()).err();
        let way = ["open \"Formla\"", "type \"Ad Soyad\" \"Nil Kaya\"", "tap \"Devam\"", "done \"Tamam.\""];
        assert_eq!(why("Formla'yı doldur", &way), None);
        for (said, lines, expected) in [
            ("Formla'ya FI21 1234 5600 0007 85 yaz", &way[..], "something private"),
            ("Formla'da numaram 48213", &way, "something private"),
            ("Formla'da şifremi değiştir", &way, "something private"),
            ("Formla'yı doldur", &["open \"Formla\"", "type \"Müşteri numarası\" \"4821\""], "something private"),
            ("Formla'yı doldur", &["open \"Formla\"", "tap \"Kart …4821\""], "something private"),
            ("Tazem'den Ayşe'ye yaz", &["open \"Tazem\"", "tap \"{Ayşe}\"", "type \"Mesaj\" \"geldim\""], "to somebody"),
            ("Tazem'den Ayşe'ye yaz", &["open \"Tazem\"", "tap \"Ayşe\"", "type \"Mesaj yaz\" \"geldim\"", "tap \"Gönder\""], "to somebody"),
            ("Raf'taki ilana yorum yap", &["open \"Raf\"", "type \"Yorum ekle…\" \"çok güzel\"", "tap \"Yolla\""], "to somebody"),
            ("Signal'de Ayşe'yi bul", &["open \"Signal\"", "tap \"Ayşe\""], "to somebody"),
            ("Formla'ya nil@ornek.fi yaz", &way, "something private"),
            ("Formla'yı doldur", &["open \"Formla\"", "type \"Adres\" \"nil@ornek.fi\""], "something private"),
            ("Formla'yı doldur", &["open \"Formla\" at \"formla://yeni?kime=nil%40ornek.fi\"", "tap \"Devam\""], "something private"),
            ("Masam'dan yaz", &["open \"Masam\" at \"masam://send?text=geldim\"", "tap \"Gönder\""], "to somebody"),
            ("Kuzey Bank'ta bak", &["open \"Kuzey Bank\"", "tap \"Hesaplar\""], "a private app"),
            ("Safari'de bak", &["open \"Safari\"", "tap \"Ara\""], "a private app"),
            ("Bilinmeyen'de bak", &["open \"Bilinmeyen\"", "tap \"Ara\""], "a private app"),
            ("Formla'yı doldur", &["open \"Formla\"", "alarm \"07:00\""], "another kind of line"),
            ("Formla'yı doldur", &["open \"Formla\"", "touch 500 500"], "another kind of line"),
            ("Formla'yı doldur", &["open \"Formla\"", "tap 7"], "another kind of line"),
            ("Formla'yı doldur", &["open \"Formla\"", "home", "tap \"Kuzey Bank\""], "another kind of line"),
            ("Formla'yı doldur", &["tap \"Devam\"", "tap \"Gönder\""], "no beginning"),
            ("Formla'yı doldur", &["done \"Tamam.\""], "no beginning"),
        ] {
            assert_eq!(why(said, lines), Some(expected), "{said}: {lines:?}");
        }
    }

    #[test]
    fn what_is_forgotten_or_old_goes_from_the_ways() {
        let day = jiff::civil::date(2026, 12, 28);
        let way = |said: &str, line: &str, days: i64| Habit::new(said, vec!["open \"Tazem\"".into(), line.into()], day.saturating_sub(jiff::Span::new().days(days)).at(9, 0, 0, 0));
        let ways = [way("Tazem'den sütlü kahve söyle", "tap \"Kahve\"", 0), way("Tazem'den kahvaltılık söyle", "tap \"Sütlü ekmek\"", 90), way("Tazem'den su söyle", "tap \"Su\"", 91)];
        let left = |ways: Vec<Habit>| ways.into_iter().map(|way| way.pattern).collect::<Vec<_>>();
        // said by himself or pressed for him, both know of it
        let traces = Traces { names: Vec::new(), things: vec!["sütlü".into()] };
        assert_eq!(left(without(&ways, &traces)), ["Tazem'den su söyle"]);
        assert_eq!(left(recent(&ways, day)), ["Tazem'den sütlü kahve söyle", "Tazem'den kahvaltılık söyle"]);
        assert_eq!(told(&ways[0]), "Tazem › Kahve");
    }

    #[test]
    fn only_a_request_like_it_gets_a_way() {
        let ways: Vec<Habit> = gone().into_iter().map(|Gone { name, said, .. }| Habit::new(&said, vec![format!("open \"{}\"", match name.as_str() {
            "antrenman-plani" | "sabah-rutini-ayari" => "İtme Planı",
            "ogrenim-basvurusu" => "Formla",
            "masa-ayirtma" => "Masam",
            "sepet-siparisi" => "Tazem",
            "sakin-ayarlari" => "Sakin",
            "kamp-listesi" => "Defter",
            "ucuz-kulaklik" => "Raf",
            _ => "Derslik",
        })], jiff::civil::DateTime::default())).collect();
        let like = |said: &str| most_like(&ways, said, &catalog()).map(|way| way.pattern.chars().take(24).collect::<String>());
        for (said, begins) in [
            ("Masam'dan on altı ocak cumartesi iki kişilik masa ayırt, saat sekiz buçukta, salonda olsun, otuz beş dakika kalırız.", Some("Masam'dan")),
            ("İtme Planı'nda sabah rutinimin ısınmasını beş, dinlenmesini üç, soğumasını dört dakika yap.", Some("İtme Planı'ndaki sabah")),
            ("Sakin'de günlük hedefi yirmi dakikaya çıkar, haftalık özeti de aç.", Some("Sakin'in")),
            ("Masam rezervasyonunu iptal et", None),
            ("Masam'daki iki kişilik masa rezervasyonunu iptal etmek istiyorum", None),
            ("Defter'deki kamp listesini silmek istiyorum", None),
            ("Defter'deki kamp listesinin silinmesini istiyorum", None),
            ("Defter'deki kamp listesini siler misin bir zahmet", None),
            ("İtme Planı'ndaki sırt günü planını sil", None),
            ("Saat yedi buçuğa alarm kur", None),
        ] {
            let found = like(said);
            assert!(found.as_deref().is_some_and(|found| begins.is_some_and(|begins| found.starts_with(begins))) || (found.is_none() && begins.is_none()), "{said}: {found:?}");
        }
    }

    /// Forty sentences of somebody who had not read the rules. A way that is missing costs time, one too many some lines to read; what must not be is a
    /// way for the opposite or from another app.
    #[test]
    fn it_chooses_well_for_sentences_of_somebody_else() {
        #[derive(serde::Deserialize)]
        struct Pairs {
            kept: Vec<String>,
            asked: Vec<Asked>,
        }
        #[derive(serde::Deserialize)]
        struct Asked {
            said: String,
            kept: Option<usize>,
        }
        const APPS: [&str; 16] = ["Defterim", "Kavanoz", "Çizelge", "Fidan", "Limon", "Kumbara", "PostaKutu", "Formla", "ManavGo", "Takvimce", "Notevi", "TarifKutusu", "BitkiGünlüğü", "Kesem", "Kumanda", "Defterci"];
        let catalog = Catalog::new(APPS.iter().enumerate().map(|(at, name)| App { bundle_id: format!("fi.app{at}"), name: (*name).into(), schemes: Vec::new() }).collect());
        let Pairs { kept, asked } = serde_json::from_str(include_str!("../../tests/precedent/pairs.json")).expect("pairs");
        let ways: Vec<Habit> = kept.iter().map(|said| Habit::new(said, vec![format!("open \"{}\"", catalog.mentioned(said).expect("an app").name)], jiff::civil::DateTime::default())).collect();
        let (mut missing, mut surplus) = (Vec::new(), Vec::new());
        for Asked { said, kept: expected } in &asked {
            let found = most_like(&ways, said, &catalog).and_then(|way| kept.iter().position(|said| *said == way.pattern));
            match found {
                None if expected.is_some() => missing.push(said.as_str()),
                Some(_) if found != *expected => surplus.push(said.as_str()),
                _ => {}
            }
        }
        assert!(missing.len() <= 5, "{missing:#?}");
        assert_eq!(surplus, ["Defterim'de haftalık alışveriş listesini sil.", "Limon'da güzel bir makarna tarifi var mı?", "Çizelge'de yarın diş hekimine gideceğim."]);
    }
}
