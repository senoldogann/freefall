//! What the phone does at once, without anybody looking for it on its screen: every ability is a file here and a line in
//! `ALL`. The model's instructions, the sense of its lines, the sentences nobody has to think about, the question to the owner
//! and what he is told all come from that file, so a new one changes nothing else, and one that is taken out leaves nothing
//! behind.
//!
//! To add one: write its `Ability`, with a `Command` for what the phone has to be told. If it takes more than telling, such as
//! reading the screen in between, it gets a `Work` of its own and a line in `carry_out`.

mod appearance;
pub mod apps;
mod clipboard;
mod hack;
mod hands;
mod icons;
mod level;
mod light;
mod media;
mod pages;
mod places;
mod power;
mod screenshot;
mod sound;
mod switches;

use std::sync::LazyLock;

use jiff::civil::DateTime;

pub use apps::Which;
pub use hands::{at_hand, is_told_to_press};

use crate::ax::AxError;
use crate::core::action::{self, Action};
use crate::core::catalog::{App, Catalog};
use crate::core::english;
use crate::core::command::{Command, HackOp, Place};
use crate::core::conceal;
use crate::core::fact::{self, Name};
use crate::core::guard::Risk;
use crate::core::habit::{self, Fixed, Habit, Said};
use crate::core::words::fold;
use crate::language::{Both, Language};
use crate::phone::PhoneError;
use crate::ports::Device;
use crate::store::{Layouts, StoreError};

/// In the order in which the model reads about them.
const ALL: [&Ability; 18] = [
    &switches::SWITCH, &pages::PAGE, &switches::NOTIFICATIONS, &apps::CLOSE, &places::SHOW, &power::LOCK, &screenshot::SCREENSHOT, &sound::SOUND, &light::LIGHT, &media::MEDIA, &appearance::DARK, &appearance::TEXT, &appearance::DISPLAY, &clipboard::COPY, &icons::ICONS, &apps::UNINSTALL,
    &power::POWER, &hack::HACK,
];

pub struct Ability {
    /// The word that its lines begin with.
    verb: &'static str,
    /// What the model is told about it: a line to write, and what that does.
    manual: &'static [(&'static str, &'static str)],
    /// What a line asks for, from what stands behind the verb. `None` if nobody can tell.
    read: fn(&str) -> Option<Deed>,
    sayings: &'static [Saying],
    /// What people add without meaning anything else by it, such as "biraz".
    fillers: Spoken,
}

/// The words of each language, side by side so that nobody changes one and forgets the other. A phone knows those of its own.
#[derive(Debug, Clone, Copy)]
struct Spoken {
    turkish: &'static [&'static str],
    english: &'static [&'static str],
}

const fn spoken(turkish: &'static [&'static str], english: &'static [&'static str]) -> Spoken {
    Spoken { turkish, english }
}

impl Spoken {
    fn now(self) -> &'static [&'static str] {
        match Language::now() {
            Language::Turkish => self.turkish,
            Language::English => self.english,
        }
    }
}

/// What people say when they want it, with a star for what changes, and the lines that do it. `*1` is what the first star
/// was.
struct Saying {
    said: Spoken,
    lines: Lines,
}

enum Lines {
    /// Nothing in them is in a language.
    Same(&'static [&'static str]),
    /// They name what stands on the screen, or say something to the owner.
    Each(Spoken),
}

impl Lines {
    fn now(&self) -> &'static [&'static str] {
        match self {
            Self::Same(lines) => lines,
            Self::Each(lines) => lines.now(),
        }
    }
}

/// Something to be done at once.
#[derive(Debug, Clone, PartialEq)]
pub struct Deed {
    pub work: Work,
    /// What the owner reads meanwhile.
    pub doing: String,
    /// What he is told afterwards. Empty where it shows by itself, or where only `carry_out` knows it.
    pub done: String,
    /// What he may have to agree to, and the words in which he is asked.
    pub risk: Option<(Risk, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Work {
    /// The phone only has to be told.
    Tell(Command),
    Close(Which),
    /// By the name of the app.
    Uninstall(String),
    Icons(icons::Wish),
    /// A page of an app, by its name.
    Page(String),
    /// A switch in the settings, and whether it is to be on.
    Switch(String, bool),
    /// Whether this app may send notifications.
    Notifications(String, bool),
    /// A low-level developer service call over the tunnel.
    Hack(HackOp),
}

impl Work {
    /// What iOS lays over the app for it, which is read in another way than an app.
    pub fn panel(&self) -> Option<Place> {
        match self {
            Self::Tell(Command::Show(place @ (Place::Controls | Place::Notifications))) => Some(*place),
            _ => None,
        }
    }

    /// Whether it needs the screen, which several requests may share (`here::turns`).
    pub fn takes_the_screen(&self) -> bool {
        match self {
            Self::Tell(command) => command.takes_the_screen(),
            Self::Hack(op) => op.takes_the_screen(),
            Self::Close(_) | Self::Uninstall(_) | Self::Icons(_) | Self::Page(_) | Self::Switch(..) | Self::Notifications(..) => true,
        }
    }

    /// Something else is on the screen afterwards, or may be if nothing came of it.
    pub fn moves_the_screen(&self) -> bool {
        matches!(self, Self::Tell(Command::Show(_)) | Self::Close(_) | Self::Icons(_) | Self::Page(_) | Self::Switch(..) | Self::Notifications(..))
    }
}

/// What an ability may need besides the phone.
pub struct Tools<'a> {
    pub catalog: &'a Catalog,
    /// How the home screen was before it was changed.
    pub layouts: &'a mut Layouts,
}

/// What came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// What stands in the deed.
    AsWritten,
    /// The owner hears this.
    Owner(String),
    /// The model has to read this before it goes on.
    Model(String),
}

/// Why nothing came of it.
#[derive(Debug)]
pub enum Trouble {
    /// For the model.
    Refused(String),
    Phone(PhoneError),
    Store(StoreError),
}

impl From<PhoneError> for Trouble {
    fn from(error: PhoneError) -> Self {
        Self::Phone(error)
    }
}

impl From<AxError> for Trouble {
    fn from(error: AxError) -> Self {
        Self::Phone(error.into())
    }
}

impl From<StoreError> for Trouble {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

pub async fn carry_out<D: Device>(work: &Work, phone: &mut D, tools: &mut Tools<'_>) -> Result<Told, Trouble> {
    match work {
        Work::Tell(command) => Ok(if phone.perform(command).await? { Told::AsWritten } else { Told::Owner(say!("Zaten öyle, daha fazlası yok.", "It already is, there is no more.")) }),
        Work::Close(which) => apps::close(which, phone, tools.catalog).await.map(Told::Owner),
        Work::Uninstall(name) => apps::uninstall(name, phone, tools.catalog).await.map(|()| Told::AsWritten),
        Work::Icons(wish) => icons::arrange(wish, phone, tools).await,
        Work::Page(name) => pages::show(name, phone, tools.catalog).await.map(|()| Told::AsWritten),
        Work::Switch(name, is_on) => switches::turn(name, *is_on, phone).await.map(|()| Told::AsWritten),
        Work::Notifications(app, is_on) => switches::let_notify(app, *is_on, phone, tools.catalog).await.map(|()| Told::AsWritten),
        Work::Hack(op) => {
            let out = phone.hack(op).await?;
            let safe = match op {
                HackOp::ClipboardRead | HackOp::Syslog | HackOp::WebEval(..) | HackOp::Ls(..) => conceal::without_numbers(&out, false),
                _ => out,
            };
            Ok(Told::Model(safe))
        }
    }
}

/// All that the model has to know about them.
pub fn manual() -> String {
    let line = |(line, meaning): &(&str, &str)| format!("{line:<27} {meaning}");
    ALL.iter().flat_map(|ability| ability.manual).map(line).collect::<Vec<_>>().join("\n")
}

/// What a line asks for: `None` if it is about none of these, and `Some(None)` if it is but makes no sense.
pub fn read(verb: &str, rest: &str) -> Option<Option<Deed>> {
    ALL.into_iter().find(|ability| ability.verb == verb).map(|ability| (ability.read)(rest))
}

/// What people say for the same lines, as habits, so that it is known in all the ways in which habits are: politely, and with every
/// ending.
fn habits_for(said: Spoken, lines: &Lines) -> Vec<Fixed> {
    let in_one = || {
        let lines: Vec<String> = lines.now().iter().map(|line| (*line).to_owned()).collect();
        said.now().iter().map(|said| Fixed::new(Habit::new(said, lines.clone(), DateTime::default()))).collect::<Vec<_>>()
    };
    [Language::Turkish, Language::English].into_iter().flat_map(|language| language.within(in_one)).collect()
}

/// The sayings of every ability, each with the words that say nothing in them.
static HABITS: LazyLock<Vec<(Spoken, Vec<Fixed>)>> = LazyLock::new(|| {
    let habits = |sayings: &[Saying]| sayings.iter().flat_map(|saying| habits_for(saying.said, &saying.lines)).collect();
    ALL.into_iter().map(|ability| (ability.fillers, ability.sayings)).chain([(hands::FILLERS, hands::SAYINGS)]).map(|(fillers, sayings)| (fillers, habits(sayings))).collect()
});

/// The lines for a request that asks for one of these and for nothing else, so that nobody has to think about it. `names` are
/// those that the owner uses for something that is called otherwise.
pub fn known(said: &str, names: &[Name], catalog: &Catalog) -> Option<Vec<String>> {
    let said = meant_to_say(said);
    let pieces: Vec<(&str, String)> = said.split_whitespace().map(|word| (word, fold(&word.to_lowercase()).trim().to_owned())).collect();
    let whole = Said::new(&said);
    HABITS.iter().find_map(|(fillers, habits)| {
        let bare: Vec<&str> = pieces.iter().filter(|(_, plain)| !fillers.now().contains(&plain.as_str())).map(|(word, _)| *word).collect();
        // most requests have nothing to take out, and are read only once
        let shorter = (bare.len() < pieces.len()).then(|| Said::new(&bare.join(" ")));
        let said = shorter.as_ref().unwrap_or(&whole);
        // one by one, because only what a star stands for tells whether it is the right one
        let fits = habits.iter().filter_map(|habit| habit::recall_fixed(std::slice::from_ref(habit), said, names).map(|(_, lines)| (habit, lines))).filter(|(_, lines)| lines.iter().all(|line| is_certain(line, catalog)));
        fits.max_by_key(|(habit, _)| habit.weight()).map(|(_, lines)| lines)
    })
}

/// The lines for a request that only wants an app open. That is no ability, because it comes to the front as he left it.
pub fn opening(said: &str, names: &[Name], catalog: &Catalog) -> Option<Vec<String>> {
    let said = &meant_to_say(said);
    let (name, app) = match Language::now() {
        Language::Turkish => habit::app_to_open(said).and_then(|name| catalog.to_open(fact::meant(names, &name).unwrap_or(&name)).map(|app| (name, app))),
        Language::English => opening_in_english(said, names, catalog),
    }?;
    Some(vec![format!("open \"{}\"", app.name), format!("done \"{}\"", say!("{name} açık.", "{name} is open."))])
}

/// What he calls the app, and the app: "open the Clock app", "open my calendar", "get Spotify open" or nothing but "Spotify".
fn opening_in_english<'a>(said: &str, names: &[Name], catalog: &'a Catalog) -> Option<(String, &'a App)> {
    let meant = |name: &'_ str| fact::meant(names, name).unwrap_or(name).to_owned();
    // "open the camera", and "The Guardian" is an app
    let either = |name: String| {
        let rest = name.split_once(' ').filter(|(first, _)| ["the", "my"].iter().any(|word| first.eq_ignore_ascii_case(word))).map(|(_, rest)| rest.to_owned());
        std::iter::once(name).chain(rest)
    };
    if let Some(name) = habit::app_called_app(said) {
        // "the Clock app" is no alarm and no time, so the words that otherwise count for more than an app do not here
        return either(name).find_map(|name| catalog.exactly_called(&meant(&name)).next().map(|app| (name, app)));
    }
    if let Some(name) = habit::app_to_open(said) {
        return either(name).find_map(|name| catalog.to_open(&meant(&name)).map(|app| (name, app)));
    }
    // by its own name only: what he calls "music" is not opened by the word alone, and "mail" may be what has come
    let name = habit::bare_name(said);
    let app = catalog.to_open(&name).filter(|_| !name.eq_ignore_ascii_case("mail"))?;
    Some((name, app))
}

/// Whether the name of an app may be what he answers to a question he has just heard, and not a wish to see it.
pub fn may_be_an_answer(said: &str, before: Option<(&str, &str)>) -> bool {
    let was_asked = before.is_some_and(|(_, heard)| heard.trim_end().ends_with('?'));
    Language::now() == Language::English && was_asked && habit::app_to_open(said).is_none() && habit::app_called_app(said).is_none()
}

/// An English request without what is added at its end. Nothing here writes, sends or searches.
fn meant_to_say(said: &str) -> String {
    match Language::now() {
        Language::Turkish => said.to_owned(),
        Language::English => english::without_afterthoughts(said),
    }
}

/// Whether nobody else can be meant: "Saati kapat" may be about an app or about an alarm.
fn is_certain(line: &str, catalog: &Catalog) -> bool {
    let is_app = |name: &String| catalog.to_open(name).is_some();
    match action::parse(line) {
        Ok(Action::Deed(Deed { work: Work::Close(Which::Only(names) | Which::AllBut(names)), .. })) => names.iter().all(is_app),
        Ok(Action::Deed(Deed { work: Work::Uninstall(name) | Work::Notifications(name, _), .. })) => is_app(&name),
        Ok(Action::Deed(Deed { work: Work::Page(name), .. })) => pages::is_there(&name, catalog),
        Ok(Action::Deed(Deed { work: Work::Switch(name, _), .. })) => switches::switch(&name).is_some(),
        parsed => parsed.is_ok(),
    }
}

/// One that the phone only has to be told, and that nobody has to agree to.
fn tell(command: Command, doing: Both, done: impl Into<String>) -> Deed {
    Deed { work: Work::Tell(command), doing: doing.into(), done: done.into(), risk: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever adds an ability is told here what does not fit.
    #[test]
    fn every_line_that_is_written_down_can_be_read() {
        for ability in ALL {
            for (line, _) in ability.manual {
                assert!(matches!(action::parse(line), Ok(Action::Deed(_))), "{line}");
                assert!(line.starts_with(ability.verb), "{line} belongs to {}", ability.verb);
            }
            let in_each = [(ability.fillers, ability.sayings), (hands::FILLERS, hands::SAYINGS)];
            for (fillers, saying) in in_each.into_iter().flat_map(|(fillers, sayings)| sayings.iter().map(move |saying| (fillers, saying))) {
                for language in [Language::Turkish, Language::English] {
                    language.within(|| {
                        assert!(saying.lines.now().iter().all(|line| action::parse(&line.replace("*1", "50")).is_ok()), "{:?}", saying.lines.now());
                        assert!(saying.said.now().iter().all(|said| habit::literal_words(said) > 0), "{:?}", saying.said.now());
                    });
                }
                // a word that is taken out of what he says cannot be asked for
                let is_taken_out = |word: &str| fillers.english.contains(&fold(&word.to_lowercase()).trim());
                assert!(!saying.said.english.iter().any(|said| said.split_whitespace().any(is_taken_out)), "{:?}", saying.said.english);
            }
            assert!((ability.read)("something nobody has written").is_none(), "{}", ability.verb);
        }
    }

    /// The sayings as they are written down, for `known_one_by_one`.
    fn sayings() -> Vec<(Spoken, Vec<Habit>)> {
        let habits = |sayings: &[Saying]| {
            let of = |saying: &Saying| {
                let lines: Vec<String> = saying.lines.now().iter().map(|line| (*line).to_owned()).collect();
                saying.said.now().iter().map(|said| Habit::new(said, lines.clone(), DateTime::default())).collect::<Vec<_>>()
            };
            [Language::Turkish, Language::English].into_iter().flat_map(|language| language.within(|| sayings.iter().flat_map(of).collect::<Vec<_>>())).collect()
        };
        ALL.into_iter().map(|ability| (ability.fillers, habits(ability.sayings))).chain([(hands::FILLERS, habits(hands::SAYINGS))]).collect()
    }

    /// `known` as it was when it read every pattern, and what he said, anew for each of them. What takes its place has to say the same.
    fn known_one_by_one(sayings: &[(Spoken, Vec<Habit>)], said: &str, names: &[Name], catalog: &Catalog) -> Option<Vec<String>> {
        let said = &meant_to_say(said);
        sayings.iter().find_map(|(fillers, habits)| {
            let bare = |word: &&str| !fillers.now().contains(&fold(&word.to_lowercase()).trim());
            let said = said.split_whitespace().filter(bare).collect::<Vec<_>>().join(" ");
            let fits = habits.iter().filter_map(|habit| habit::recall(std::slice::from_ref(habit), &said, names)).filter(|(_, lines)| lines.iter().all(|line| is_certain(line, catalog)));
            fits.max_by_key(|(pattern, _)| habit::literal_words(pattern)).map(|(_, lines)| lines)
        })
    }

    fn installed() -> Catalog {
        let app = |(bundle_id, name): (&str, &str)| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
        Catalog::new([("net.whatsapp.WhatsApp", "WhatsApp"), ("com.spotify.client", "Spotify"), ("com.apple.mobilenotes", "Notes"), ("com.apple.camera", "Camera"), ("com.apple.Preferences", "Settings")].map(app).to_vec())
    }

    /// Every saying of every ability, also in the middle of the sentence, politely, in capitals and with more behind it.
    #[test]
    fn reading_what_he_said_once_changes_nothing() {
        let (catalog, sayings) = (installed(), sayings());
        let names = [("müzikçalar", "Spotify"), ("my chats", "WhatsApp")].map(|(said, means)| Name { said: said.into(), means: means.into() });
        const STARS: [&str; 9] = ["Spotify", "WhatsApp", "müzikçalar", "my chats", "Wi-Fi", "Uçak modu", "battery settings", "40", "İstanbul ılıca"];
        let mut was_known = 0;
        for language in [Language::Turkish, Language::English] {
            language.within(|| {
                for (at, habit) in sayings.iter().flat_map(|(_, habits)| habits).filter(|habit| habit.language == language).enumerate() {
                    let plain = habit.pattern.replace('*', STARS[at % STARS.len()]);
                    let other = match at % 8 {
                        0 => format!("Lütfen {plain} mısın?"),
                        1 => format!("hey freefall can you {plain} for me please"),
                        2 => plain.to_uppercase(),
                        3 => plain.replace('\'', "’").replace('i', "ı"),
                        4 => format!("biraz the {plain}!"),
                        5 => format!("{plain} ve sonra and then {plain}"),
                        6 => plain.replace('\'', ""),
                        _ => plain.chars().take(plain.chars().count() / 2).collect(),
                    };
                    for said in [plain, other] {
                        let known = known(&said, &names, &catalog);
                        assert_eq!(known, known_one_by_one(&sayings, &said, &names, &catalog), "{said}");
                        was_known += usize::from(known.is_some());
                    }
                }
            });
        }
        assert!(was_known > 400, "{was_known}");
    }

    #[test]
    fn what_is_no_sentence_is_read_the_same_too() {
        let (catalog, sayings) = (installed(), sayings());
        let odd = [
            "", " \t\n", "*", "*'i", "'", "’’", "...", "“”", "'i kapat", "Spotify''ı kapat", "Spotify'ı'ı kapat", "\"\" kapat", "\\ kapat", "\u{307}", "i\u{307} kapat", "👩‍👩‍👧 kapat", "\u{feff}Sesi aç", "Sesi\u{a0}aç", "Sesi aç\u{200b}", "ß kapat", "İ", "ı",
            "mısın", "lütfen", "lütfen mısın", "please", "please please", "now", "for me", "can you", "the", "biraz daha", "tüm açık", "Sesi mısın aç", "Sesi aç mısın mısın", "Close close Spotify",
        ].map(str::to_owned);
        let words = |count: usize| ["Spotify", "çok", "Ali'ye", "tüm", "the", "lütfen", "hava"].into_iter().cycle().take(count).collect::<Vec<_>>().join(" ");
        let long = [words(13), format!("{} kapat", words(12)), format!("close {}", words(500)), format!("Uygulamaları {} kapat", "tüm ".repeat(500)), "lütfen ".repeat(500) + "sesi aç"];
        for language in [Language::Turkish, Language::English] {
            language.within(|| {
                for said in odd.iter().chain(&long) {
                    assert_eq!(known(said, &[], &catalog), known_one_by_one(&sayings, said, &[], &catalog), "{said:?}");
                }
            });
        }
    }

    /// As the app sends it, word after word, a thousand times.
    #[test]
    fn a_stream_of_unfinished_sentences_is_answered_like_each_of_them() {
        let (catalog, sayings) = (installed(), sayings());
        let whole: Vec<&str> = "Telefondaki tüm uygulamaları kapat ve sonra Spotify'ı aç lütfen".split(' ').collect();
        let expected: Vec<_> = (1..=whole.len()).map(|count| known_one_by_one(&sayings, &whole[..count].join(" "), &[], &catalog)).collect();
        assert_eq!(expected.iter().flatten().count(), 1);
        for at in 0..1000 {
            let count = at % whole.len();
            assert_eq!(known(&whole[..=count].join(" "), &[], &catalog), expected[count], "{count}");
        }
    }

    #[test]
    fn no_two_abilities_share_a_word() {
        let mut verbs: Vec<&str> = ALL.iter().map(|ability| ability.verb).collect();
        verbs.sort_unstable();
        verbs.dedup();
        assert_eq!(verbs.len(), ALL.len());
    }
}
