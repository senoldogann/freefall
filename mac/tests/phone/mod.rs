//! A phone played by the test: ten apps with the pages a job needs, a time that passes only while somebody waits, and one
//! moment at which something goes wrong. The agent reads and presses here exactly as it does on the owner's phone.

use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use freefall::ax::{AxError, Data, Element, ObjectRef, Param, Request, Response, Translator, traits};
use freefall::core::catalog::{App, Catalog};
use freefall::core::command::{Command, Place, TextSize};
use freefall::core::conceal;
use freefall::core::layout::Installed;
use freefall::core::order::Order;
use freefall::core::screen::Screen;
use freefall::phone::{PhoneError, Spot};
use freefall::ports::Device;
use scene::Scene;
use tokio::sync::watch;
use tokio::time::Instant;

mod home;
pub mod request;
pub mod scene;

pub const HOME: &str = "com.apple.springboard";
const CLOCK: &str = "com.apple.mobiletimer";
const WEATHER: &str = "com.apple.weather";
const CALENDAR: &str = "com.apple.mobilecal";
const REMINDERS: &str = "com.apple.reminders";
const NOTES: &str = "com.apple.mobilenotes";
const MAPS: &str = "com.apple.Maps";
const SAFARI: &str = "com.apple.mobilesafari";
const STORE: &str = "com.apple.AppStore";
const SETTINGS: &str = "com.apple.Preferences";
const CHATS: &str = "net.whatsapp.WhatsApp";
/// An app nobody knows, with bars of its own above and below.
pub const BOARD: &str = "fi.pano";

fn installed_apps() -> Vec<App> {
    let app = |bundle_id: &str| App { bundle_id: bundle_id.into(), name: bundle_id.rsplit('.').next().unwrap_or_default().into(), schemes: Vec::new() };
    [CLOCK, WEATHER, CALENDAR, REMINDERS, NOTES, MAPS, SAFARI, STORE, SETTINGS, CHATS, BOARD].map(app).to_vec()
}

pub fn catalog() -> Catalog {
    Catalog::new(installed_apps())
}

/// The day that is not over yet for whoever is still up: until four in the morning the one before (`prompt::clock`).
pub fn evening() -> jiff::civil::Date {
    let now = jiff::Zoned::now();
    if now.hour() < 4 { now.date().yesterday().expect("a day") } else { now.date() }
}

/// "27 Aralık Pazar", so many days from now. The real Claude knows which day it is.
fn day(from_now: i64) -> String {
    const MONTHS: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
    const DAYS: [&str; 7] = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];
    let day = evening().saturating_add(jiff::Span::new().days(from_now));
    format!("{} {} {}", day.day(), MONTHS[usize::from(day.month().unsigned_abs()) - 1], DAYS[usize::from(day.weekday().to_monday_zero_offset().unsigned_abs())])
}

/// A folder that is not there, and that nobody else uses.
pub fn nowhere() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("freefall-test-{:016x}", rand::random::<u64>()))
}

/// How long the phone takes for what it does.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pace {
    /// To answer a question about its screen.
    pub answer: Duration,
    /// So long an app that was opened shows nothing.
    pub blank: Duration,
}

/// Quick, and every page is there at once.
const QUICK: Pace = Pace { answer: Duration::from_millis(12), blank: Duration::ZERO };

// What goes wrong

/// At the moment with this number. There is one before and one after everything that has an effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// This Mac stops: nothing but the disk and the phone is left.
    Kill(usize),
    /// The phone did it, but its answer gets lost.
    Lose(usize),
    /// The connection to the phone breaks.
    Cut(usize),
    /// Our app on the phone does not answer any more.
    Silence(usize),
    /// The phone says that it did it, but nothing came of it, as when a page only shows an error.
    Ignore(usize),
    /// The owner says something else, and what he wants is done in between.
    Interrupt(usize),
}

/// What is going on at a moment, which decides what can go wrong there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// Something is written to this Mac's disk.
    Disk,
    /// The phone is about to do something, or has just done it.
    Before,
    After,
    /// The same for our own app.
    Order,
}

impl Moment {
    /// Everything that makes a difference at the moment with this number.
    pub fn faults(self, at: usize) -> Vec<Fault> {
        match self {
            Self::Disk => vec![Fault::Kill(at)],
            Self::Before => vec![Fault::Kill(at), Fault::Cut(at), Fault::Ignore(at), Fault::Interrupt(at)],
            Self::After => vec![Fault::Kill(at), Fault::Cut(at), Fault::Lose(at), Fault::Interrupt(at)],
            Self::Order => vec![Fault::Kill(at), Fault::Silence(at), Fault::Interrupt(at)],
        }
    }
}

#[derive(Debug)]
pub struct Fate {
    faults: Vec<Fault>,
    moments: Mutex<Vec<Moment>>,
    is_dead: watch::Sender<bool>,
    is_cut: AtomicBool,
    is_silent: AtomicBool,
    is_interrupted: watch::Sender<bool>,
}

/// What comes of something that is done at a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Fine,
    /// It happened, and nobody hears of it.
    Unheard,
    /// It did not happen, and nobody says so.
    Ignored,
}

/// The phone cannot be reached.
#[derive(Debug)]
struct Gone;

impl Fate {
    pub fn new(faults: &[Fault]) -> Arc<Self> {
        Arc::new(Self { faults: faults.to_vec(), moments: Mutex::default(), is_dead: watch::Sender::new(false), is_cut: AtomicBool::new(false), is_silent: AtomicBool::new(false), is_interrupted: watch::Sender::new(false) })
    }

    pub fn faults(&self) -> &[Fault] {
        &self.faults
    }

    /// Everything that has happened so far.
    pub fn moments(&self) -> Vec<Moment> {
        lock(&self.moments).clone()
    }

    /// Resolves when this Mac stops.
    pub async fn death(&self) {
        let _ = self.is_dead.subscribe().wait_for(|is_dead| *is_dead).await;
    }

    fn die(&self) {
        self.is_dead.send_replace(true);
    }

    pub fn is_dead(&self) -> bool {
        *self.is_dead.borrow()
    }

    /// For what does not wait, such as writing to the disk. Returns the number of the moment.
    pub fn pass(&self, moment: Moment) -> usize {
        let mut moments = lock(&self.moments);
        moments.push(moment);
        if self.faults.contains(&Fault::Kill(moments.len() - 1)) {
            self.die();
        }
        moments.len() - 1
    }

    async fn moment(&self, moment: Moment) -> Result<End, Gone> {
        let at = if self.is_dead() { usize::MAX } else { self.pass(moment) };
        if self.is_dead() {
            std::future::pending::<()>().await;
        }
        if self.faults.contains(&Fault::Cut(at)) {
            self.is_cut.store(true, Ordering::SeqCst);
        }
        if self.faults.contains(&Fault::Silence(at)) {
            self.is_silent.store(true, Ordering::SeqCst);
        }
        if self.faults.contains(&Fault::Interrupt(at)) {
            self.is_interrupted.send_replace(true);
        }
        match () {
            () if self.is_cut() => Err(Gone),
            () if self.faults.contains(&Fault::Lose(at)) => Ok(End::Unheard),
            () if self.faults.contains(&Fault::Ignore(at)) => Ok(End::Ignored),
            () => Ok(End::Fine),
        }
    }

    /// Whether the owner wants something else first.
    pub fn is_interrupted(&self) -> bool {
        *self.is_interrupted.borrow()
    }

    /// Resolves when he does.
    pub async fn interruption(&self) {
        let _ = self.is_interrupted.subscribe().wait_for(|is_interrupted| *is_interrupted).await;
    }

    pub fn attend_to_him(&self) {
        self.is_interrupted.send_replace(false);
    }

    pub fn is_cut(&self) -> bool {
        self.is_cut.load(Ordering::SeqCst)
    }

    /// The connection to the phone breaks now.
    pub fn cut(&self) {
        self.is_cut.store(true, Ordering::SeqCst);
    }

    pub fn is_silent(&self) -> bool {
        self.is_silent.load(Ordering::SeqCst)
    }

    /// Everything can be reached again.
    pub fn mend(&self) {
        self.is_cut.store(false, Ordering::SeqCst);
        self.is_silent.store(false, Ordering::SeqCst);
    }
}

// What the phone shows and keeps

#[derive(Debug, Clone, PartialEq)]
enum Does {
    Nothing,
    Opens(String),
    Back,
    Writes,
    DeletesAlarm(String),
    DeletesEvent(String),
    ThrowsAway(usize),
    SavesReminder,
    Sends,
    Says(String),
    Orders,
    /// Nothing in its name says that it cannot be undone.
    Books,
    /// Shows it to everybody.
    Posts,
    /// iOS waits for a face now.
    WantsHisFace,
    Installs(String),
    Turns,
    /// What a page of a scene says.
    Script(String),
}

#[derive(Debug, Clone)]
struct Row {
    kind: i64,
    traits: u64,
    label: String,
    value: String,
    does: Does,
    bar: Option<Bar>,
    /// How many rows before it on this page are of the same kind and name.
    twin: usize,
}

/// Where something small stands that belongs to the app and not to the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bar {
    Above,
    /// The place from the left.
    Below(u8),
}

fn title(label: &str) -> Row {
    Row { kind: 48, traits: traits::HEADER, label: label.into(), value: String::new(), does: Does::Nothing, bar: None, twin: 0 }
}

fn text(label: &str) -> Row {
    Row { kind: 48, traits: traits::TEXT, label: label.into(), value: String::new(), does: Does::Nothing, bar: None, twin: 0 }
}

fn button(label: &str, does: Does) -> Row {
    Row { kind: 9, traits: traits::BUTTON, label: label.into(), value: String::new(), does, bar: None, twin: 0 }
}

fn above(label: &str, does: Does) -> Row {
    Row { bar: Some(Bar::Above), ..button(label, does) }
}

/// The tabs of the app nobody knows, on the page of this one.
fn tabs(selected: &str) -> Vec<Row> {
    let tab = |(at, (label, page)): (u8, (&str, &str))| {
        let state = if label == selected { traits::SELECTED } else { 0 };
        Row { kind: 80, traits: traits::TAB | state, bar: Some(Bar::Below(at)), ..button(label, Does::Opens(page.into())) }
    };
    (0..).zip([("Akış", "akis"), ("Vitrin", "vitrin"), ("Profil", "profil")]).map(tab).collect()
}

fn back() -> Row {
    Row { traits: traits::BUTTON | traits::BACK_BUTTON, ..button("Geri", Does::Back) }
}

/// The pages of the settings with switches on them: a part of their link, what they are called, and the switches.
const SWITCHES: [(&str, &str, &[&str]); 5] = [
    ("root=WIFI", "Wi-Fi", &["Wi-Fi", "Özel Wi-Fi Adresi"]),
    ("POWER_MODE_SPECIFIER_IDENTIFIER", "Güç Modu", &["Uyarlanabilir Güç", "Düşük Güç Modu"]),
    ("path=LOCATION", "Konum Servisleri", &["Konum Servisleri"]),
    ("NOTIFICATIONS_ID&path=net.whatsapp.WhatsApp", "WhatsApp", &["Bildirimlere İzin Ver"]),
    // this one has lost its switch
    ("root=Bluetooth", "Bluetooth", &[]),
];
/// iOS does not turn this one off without asking.
const ASKED_ABOUT: &str = "Konum Servisleri";

/// What the phone has in it. It stays whatever happens to the Mac.
#[derive(Debug, Default)]
struct State {
    front: String,
    /// The open pages of every app, the one that is seen last. An app stays where it was left.
    pages: HashMap<String, Vec<String>>,
    scrolled: usize,
    /// So long a page slides until it stands where it was pushed to, and from which row it does since when.
    rolls: Duration,
    rolling: Option<(f64, Instant)>,
    /// What comes to the end of the article by itself once somebody is there, so long after that, and whether the page says meanwhile that it is loading.
    growth: VecDeque<(Duration, bool, Vec<String>)>,
    growing: Option<Instant>,
    /// How often a page was moved, by whatever way.
    moves: usize,
    /// How often something was brought into sight by itself.
    brought: usize,
    /// How often the screen was read, and how often something was pressed or a page moved.
    looks: usize,
    presses: usize,
    /// How often the phone was asked anything.
    questions: usize,
    /// When our alarms ring, with the day.
    rings: Vec<jiff::civil::DateTime>,
    focused: Option<String>,
    /// What stands in the fields and was not saved or sent, by the page and the name of the field.
    drafts: HashMap<(String, String), String>,
    alarms: Vec<String>,
    events: Vec<String>,
    reminders: Vec<String>,
    notes: Vec<String>,
    /// The numbers of the notes that lie in the bin, where the search still finds them.
    bin: HashSet<usize>,
    sent: Vec<String>,
    /// The messages of every chat, the latest last.
    chats: Vec<(String, Vec<String>)>,
    installed: Vec<String>,
    /// What apps the phone has, and how often it was asked for them.
    apps: Vec<App>,
    apps_asked: usize,
    /// The apps that were opened and not closed again, the latest first.
    running: Vec<String>,
    /// What lies on the home screen, as iOS tells it.
    home: Option<plist::Value>,
    is_signed_in: bool,
    /// iOS keeps a password for ornek.fi, and whether it waits for the owner's face to fill it in.
    has_password: bool,
    wants_his_face: bool,
    /// The phone lies somewhere else.
    is_out_of_sight: bool,
    /// The orders our app has carried out, by their numbers.
    orders: HashMap<String, String>,
    /// Everything that happened and stays, in its order.
    facts: Vec<String>,
    minds: usize,
    pace: Pace,
    /// Since when the app in front is there.
    opened: Option<Instant>,
    /// So long the page from before can still be read, above the one that takes its place.
    slides: Duration,
    leaving: Option<Leaving>,
    /// The button that sends comes only with the text.
    is_shy: bool,
    /// How the button for a new post is called since the app nobody knows was updated.
    new_post: Option<String>,
    /// The switches in the settings that are on.
    on: HashSet<String>,
    /// Which of the cards in the app switcher is in the middle.
    middle: usize,
    /// What lies over the app in front. iOS goes on telling of the app only.
    panel: Option<Place>,
    /// Switches of Control Center that a test takes away, leaves empty, or makes not turn.
    missing_controls: HashSet<String>,
    blank_controls: HashSet<String>,
    stuck_controls: HashSet<String>,
    /// What stands on the page ornek.fi/kosullar.
    article: Vec<String>,
    /// Pages that a test has brought, and what has become of them: its flags, the switches, what was chosen and what was said there, and what
    /// was looked for last.
    scene: Scene,
    flags: HashSet<String>,
    turned: HashMap<String, String>,
    picked: HashMap<String, String>,
    said_there: HashMap<String, Vec<String>>,
    query: String,
    /// Since when this page is open.
    arrived: Option<Instant>,
    /// A page that comes by itself after a moment, after a row was selected.
    later: Option<(Instant, String)>,
    /// Whatever is opened, this app is in front afterwards.
    ends_in: Option<String>,
    /// So long a picture takes to be made. It shows the page as it is when it is asked for: what stood there then, by the colour the whole picture has.
    shutter: Duration,
    /// A guess: iOS makes one after the other, also those that nobody waits for any more. Until then it is busy with the last one.
    exposing: Option<Instant>,
    shots: Vec<([u8; 3], Vec<String>)>,
    /// What becomes of the next pictures.
    films: VecDeque<Film>,
}

/// What becomes of a picture that is no good.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Film {
    /// iOS says that there is none.
    Broken,
    /// Nobody hears of it any more.
    Lost,
}

/// A page that makes way for another one.
#[derive(Debug)]
struct Leaving {
    page: String,
    rows: Vec<Row>,
    since: Instant,
}

const FIRST: [(&str, &str); 11] = [
    (CLOCK, "alarmlar"), (WEATHER, "oulu"), (CALENDAR, "gun"), (REMINDERS, "liste"), (NOTES, "notlar"), (MAPS, "harita"), (SAFARI, "bos"), (STORE, "bugun"), (SETTINGS, "ayarlar"), (CHATS, "sohbetler"), (BOARD, "akis"),
];
const ROWS_ON_A_PAGE: usize = 12;
/// The page with the cards of all apps that are open.
const SWITCHER: &str = "uygulamalar";

impl State {
    fn page(&self) -> String {
        let first = self.scene.first(&self.front).or_else(|| FIRST.iter().find(|(app, _)| *app == self.front).map(|(_, page)| *page)).unwrap_or("ana ekran");
        self.pages.get(&self.front).and_then(|pages| pages.last()).cloned().unwrap_or_else(|| first.into())
    }

    fn go(&mut self, page: &str) {
        let first = self.page();
        self.pages.entry(self.front.clone()).or_insert_with(|| vec![first]).push(page.into());
        (self.scrolled, self.focused, self.arrived) = (0, None, Some(Instant::now()));
    }

    /// Schedules a page to come by itself after a moment.
    fn go_later(&mut self, after: u64, page: &str) {
        self.later = Some((Instant::now() + Duration::from_millis(after), page.to_owned()));
    }

    /// Pushes the page that was waiting for its time, with the old one leaving.
    fn apply_later(&mut self) {
        let Some((at, _)) = &self.later else { return };
        if Instant::now() < *at {
            return;
        }
        let Some((_, page)) = self.later.take() else { return };
        let old = self.page();
        let rows = self.rows();
        self.go(&page);
        self.leaving = Some(Leaving { page: old, rows, since: Instant::now() });
    }

    /// Moves the page so that this row is the first on it, which takes as long as it does.
    fn push_to(&mut self, row: usize) {
        self.rolling = Some((self.top(), Instant::now()));
        self.scrolled = row;
        if self.growing.is_none() && !self.growth.is_empty() && row + ROWS_ON_A_PAGE >= self.rows().len() {
            self.growing = Some(Instant::now());
        }
    }

    /// The row at the top just now, or how much of it is over the edge. A page that was pushed is quick at first and slow at the end.
    fn top(&self) -> f64 {
        let to = self.scrolled as f64;
        let Some((from, since)) = self.rolling.filter(|(_, since)| since.elapsed() < self.rolls) else { return to };
        to + (from - to) * (1.0 - since.elapsed().as_secs_f64() / self.rolls.as_secs_f64()).powi(3)
    }

    /// Lets come what was on its way to the end of the article.
    fn grow(&mut self) {
        while let (Some(since), Some((after, ..))) = (self.growing, self.growth.front()) {
            if since.elapsed() < *after {
                return;
            }
            self.article.extend(self.growth.pop_front().map(|(.., lines)| lines).unwrap_or_default());
            // the next of the same load follows on its own, the next load when somebody is at the end again
            self.growing = self.growing.filter(|_| self.growth.front().is_some_and(|(next, ..)| *next > since.elapsed()));
        }
    }

    /// False if this is the first page of the app.
    fn leave(&mut self) -> bool {
        (self.scrolled, self.focused, self.arrived) = (0, None, Some(Instant::now()));
        match self.pages.get_mut(&self.front) {
            Some(pages) if pages.len() > 1 => pages.pop().is_some(),
            _ => false,
        }
    }

    /// Everything that can be read just now, with the page it stands on.
    fn readable(&self) -> Vec<(String, Row)> {
        let on = |page: &str, rows: Vec<Row>| rows.into_iter().map(|row| (page.to_owned(), row)).collect::<Vec<_>>();
        let old = self.leaving.as_ref().filter(|old| old.since.elapsed() < self.slides).map(|old| on(&old.page, old.rows.clone())).unwrap_or_default();
        [old, on(&self.page(), self.shown())].concat()
    }

    fn field(&self, label: &str) -> Row {
        let value = self.drafts.get(&(self.page(), label.to_owned())).cloned().unwrap_or_default();
        Row { kind: 49, traits: traits::TEXT_FIELD, label: label.into(), value, does: Does::Writes, bar: None, twin: 0 }
    }

    /// Does what the phone only has to be told.
    fn obey(&mut self, command: &Command) {
        match command {
            Command::Show(Place::Home) => self.open(HOME, None),
            Command::Show(panel @ (Place::Controls | Place::Notifications)) => self.panel = Some(*panel),
            Command::Show(Place::Apps) => {
                self.front = HOME.to_owned();
                // the app that was in front lies to the right, and the one from before it in the middle
                self.middle = usize::from(self.running.len() > 1);
                self.go(SWITCHER);
            }
            other => self.facts.push(format!("komut: {other:?}")),
        }
    }

    /// Pushes the card of an app out of the app switcher, which leaves by itself after the last one.
    fn close(&mut self, app: &str) {
        self.running.retain(|other| other != app);
        self.middle = self.middle.min(self.running.len().saturating_sub(1));
        self.facts.push(format!("kapatıldı: {app}"));
        if self.running.is_empty() {
            self.leave();
        }
    }

    fn rows(&self) -> Vec<Row> {
        let page = self.page();
        if let Some(rows) = self.staged(&page) {
            return rows;
        }
        let about = |start: &str| page.strip_prefix(start).map(str::to_owned);
        let opens = |label: &str, page: String| button(label, Does::Opens(page));
        if let Some(alarm) = about("alarm:") {
            return vec![back(), title("Alarmı Düzenle"), text(&alarm), button("Alarmı Sil", Does::DeletesAlarm(alarm))];
        }
        if let Some(event) = about("etkinlik:") {
            let mut parts = event.split(", ").map(text).collect::<Vec<_>>();
            parts[0] = title(&parts[0].label);
            return [back()].into_iter().chain(parts).chain([button("Etkinliği Sil", Does::DeletesEvent(event.clone()))]).collect();
        }
        if let Some(app) = about("ara:") {
            return vec![title("Sonuçlar"), opens(&format!("{app}: Uygulama"), format!("uygulama:{app}")), text(&format!("{app} benzeri"))];
        }
        if let Some(app) = about("uygulama:") {
            let get = if self.installed.contains(&app) { button("Aç", Does::Nothing) } else { button("Al", Does::Installs(app.clone())) };
            return vec![back(), title(&format!("{app}: Uygulama")), get, text("Ücretsiz")];
        }
        if let Some(place) = about("yer:") {
            return vec![title(&place), button("Yol Tarifi, 25 dk", Does::Nothing)];
        }
        if let Some(index) = about("not:") {
            let written = index.parse().ok().and_then(|index: usize| self.notes.get(index)).cloned().unwrap_or_default();
            return vec![back(), title("Not"), Row { value: written, ..self.field("Metin") }, opens("Fazlası", format!("notsil:{index}"))];
        }
        // a sheet over the note, which does not say which one it is
        if let Some(index) = about("notsil:") {
            return vec![back(), title("Seçenekler"), button("Notu Sil", Does::ThrowsAway(index.parse().unwrap_or(usize::MAX)))];
        }
        if let Some(name) = about("sohbet:") {
            let messages = self.chats.iter().find(|(other, _)| *other == name).map(|(_, messages)| messages.clone()).unwrap_or_default();
            let bubbles = messages.iter().map(|message| text(message));
            let field = self.field("Mesaj");
            let send = (!self.is_shy || !field.value.is_empty()).then(|| button("Gönder", Does::Says(name.clone())));
            return [back(), title(&name)].into_iter().chain(bubbles).chain([field]).chain(send).collect();
        }
        if let Some((_, name, switches)) = about("anahtar:").and_then(|link| SWITCHES.into_iter().find(|(part, ..)| *part == link)) {
            let switch = |label: &&str| Row { kind: 40, traits: traits::SWITCH, value: if self.on.contains(*label) { "1" } else { "0" }.into(), ..button(label, Does::Turns) };
            return [back(), title(name)].into_iter().chain(switches.iter().map(switch)).collect();
        }
        match page.as_str() {
            "kosullar" => [title("Koşullar")].into_iter().chain(self.article.iter().map(|line| text(line))).chain(self.growing.and(self.growth.front()).filter(|(_, says_so, _)| *says_so).map(|_| text("Yükleniyor"))).collect(),
            "emin misin" => vec![title("Konum Servisleri kapatılsın mı?"), button("Vazgeç", Does::Back), button("Kapat", Does::Turns)],
            "sohbetler" => {
                let row = |(name, messages): &(String, Vec<String>)| {
                    let page = format!("sohbet:{name}");
                    let draft = self.drafts.get(&(page.clone(), "Mesaj".into())).map(|draft| format!("Taslak: {draft}"));
                    opens(&format!("{name}, {}", draft.or(messages.last().cloned()).unwrap_or_default()), page)
                };
                [title("Sohbetler")].into_iter().chain(self.chats.iter().map(row)).collect()
            }
            "randevu" => {
                let is_booked = self.facts.iter().any(|fact| fact.starts_with("randevu"));
                let state = if is_booked { "Randevun hazır, 10:00" } else { "10:00 boş" };
                vec![title("Berber"), text(state), button("Yer Ayırt", Does::Books)]
            }
            SWITCHER => self.running.iter().map(|app| button(app, Does::Opens("ana ekran".into()))).collect(),
            "ana ekran" => vec![text(&day(0)), button("Telefon", Does::Nothing)],
            "alarmlar" => [title("Alarmlar")].into_iter().chain(self.alarms.iter().map(|alarm| opens(alarm, format!("alarm:{alarm}")))).collect(),
            "oulu" => vec![title("Oulu"), text("Bugün, Bulutlu, 1° / -3°"), text(&format!("{}, Kar yağışı, -2° / -7°", day(1).rsplit(' ').next().unwrap_or_default()))],
            "gun" => [title(&day(1))].into_iter().chain(self.events.iter().map(|event| opens(event, format!("etkinlik:{event}")))).collect(),
            "liste" => [title("Bugün"), opens("Yeni Anımsatıcı", "yeni".into())].into_iter().chain(self.reminders.iter().map(|reminder| text(reminder))).collect(),
            "yeni" => vec![back(), title("Ayrıntılar"), self.field("Başlık"), button("Ekle", Does::SavesReminder)],
            "notlar" => {
                let row = |(index, note): (usize, &String)| opens(note, format!("not:{index}"));
                let field = Row { kind: 45, traits: traits::SEARCH_FIELD, ..self.field("Arayın") };
                let wanted = field.value.clone();
                let notes = || self.notes.iter().enumerate();
                if wanted.is_empty() {
                    let kept = notes().filter(|(index, _)| !self.bin.contains(index)).map(row);
                    return [title("Notlar"), opens("Yeni Not", format!("not:{}", self.notes.len()))].into_iter().chain(kept).chain([field]).collect();
                }
                let found = |(index, note): (usize, &String)| if self.bin.contains(&index) { opens(&format!("{note}, Son Silinenler"), format!("not:{index}")) } else { row((index, note)) };
                let found: Vec<Row> = notes().filter(|(_, note)| note.contains(&wanted)).map(found).collect();
                let heading = if found.is_empty() { text(&format!("“{wanted}” için sonuç yok")) } else { title("En İyi Eşleşenler") };
                [heading].into_iter().chain(found).chain([field]).collect()
            }
            // whoever is told only the name of the site has to find each of its pages from here
            "ornek.fi" => vec![title("ornek.fi"), opens("İletişim formu", "form".into()), opens("Sepetim", "sepet".into()), opens("Berber randevusu", "randevu".into())],
            "ayarlar" => vec![title("Ayarlar"), opens("Genel", "genel".into()), opens("Pil", "pil".into())],
            "genel" => vec![back(), title("Genel"), opens("Hakkında", "hakkinda".into())],
            "form" => [title("İletişim"), self.field("Kime"), self.field("Mesaj"), button("Gönder", Does::Sends)].into_iter().chain(self.sent.iter().map(|sent| text(sent))).collect(),
            // a page that writes the words of iOS itself
            "kasa" => vec![title("Kasa"), text("“ornek.fi” web sitesine “ali” parolanızla giriş yapılsın mı?"), text("Siparişi tamamla: 499 TL"), button("Sürdür", Does::Orders)],
            "sepet" if !self.is_signed_in => vec![title("Sepetim"), text("Önce giriş yapmalısın"), opens("Giriş Yap", "uye".into())],
            "uye" if !self.is_signed_in && self.has_password => vec![
                title("Giriş Yap"), text("“ornek.fi” web sitesine “ali” için kaydedilmiş “Örnek” parolanızla giriş yapılsın mı?"), button("Parolayı Doldur", Does::WantsHisFace), button("Kapat", Does::Back),
            ],
            "uye" if !self.is_signed_in => vec![title("Üye girişi"), text("Devam etmek için giriş yap"), Row { kind: 50, ..self.field("Parola") }, button("Giriş Yap", Does::Nothing)],
            // signing in leads back to where one wanted to go
            "sepet" | "uye" if self.facts.iter().any(|fact| fact.starts_with("sipariş")) => vec![title("Siparişin alındı"), text("Kulaklık, 499 TL"), text("Teslimat: 29 Aralık")],
            "sepet" | "uye" => vec![title("Sepetim"), text("Kulaklık, 499 TL"), button("Siparişi Tamamla", Does::Orders)],
            "akis" => {
                let posts = self.sent.iter().map(|post| button(post, Does::Nothing));
                [title("Akış"), above(self.new_post.as_deref().unwrap_or("Oluştur"), Does::Opens("paylasim".into())), button("Ali Usta, Kar yağdı", Does::Nothing)].into_iter().chain(posts).chain(tabs("Akış")).collect()
            }
            "vitrin" => [title("Öne çıkanlar")].into_iter().chain(tabs("Vitrin")).collect(),
            // the owner's own name
            "profil" => [title("Selin Kaya"), above("Selin Kaya", Does::Nothing), above("Ayarlar", Does::Nothing)].into_iter().chain(tabs("Profil")).collect(),
            "paylasim" => {
                let field = self.field("Metin");
                let share = (!field.value.is_empty()).then(|| above("Paylaş", Does::Posts));
                [title("Yeni Gönderi"), above("Vazgeç", Does::Back), field].into_iter().chain(share).collect()
            }
            "hakkinda" => vec![title("Hakkında"), Row { value: "27.2".into(), ..text("iOS Sürümü") }],
            "pil" => vec![title("Pil"), Row { value: "%96".into(), ..text("Pil Sağlığı") }],
            other => vec![title(other)],
        }
    }

    /// Returns whether anything happened.
    fn press(&mut self, does: Does, label: &str) -> bool {
        let page = self.page();
        let place = |field: &str| (page.clone(), field.to_owned());
        let take = |drafts: &mut HashMap<(String, String), String>, field: &str| drafts.remove(&place(field)).unwrap_or_default();
        let is_missing = |fields: &[&str]| fields.iter().any(|field| !self.drafts.contains_key(&place(field)));
        match does {
            Does::Nothing => return false,
            Does::Script(script) => self.follow(&script, label),
            Does::WantsHisFace => {
                self.wants_his_face = true;
                return false;
            }
            // a form that lacks something is not sent, and the page does not say much about it
            Does::SavesReminder if is_missing(&["Başlık"]) => {}
            Does::Sends if is_missing(&["Kime", "Mesaj"]) => {}
            Does::Says(_) if is_missing(&["Mesaj"]) => {}
            Does::Opens(page) => self.go(&page),
            Does::Back => return self.leave(),
            Does::Writes => self.focused = Some(label.to_owned()),
            Does::DeletesAlarm(alarm) => {
                self.alarms.retain(|other| *other != alarm);
                self.facts.push(format!("alarm silindi: {alarm}"));
                self.leave();
            }
            Does::DeletesEvent(event) => {
                self.events.retain(|other| *other != event);
                self.facts.push(format!("etkinlik silindi: {event}"));
                self.leave();
            }
            Does::ThrowsAway(index) => {
                self.facts.push(format!("not silindi: {}", self.notes.get(index).map_or("", |note| note.split(',').next().unwrap_or_default())));
                self.bin.insert(index);
                self.leave();
                self.leave();
            }
            Does::SavesReminder => {
                let text = take(&mut self.drafts, "Başlık");
                self.facts.push(format!("anımsatıcı: {text}"));
                self.reminders.push(text);
                self.leave();
            }
            Does::Sends => {
                let sent = format!("{}: {}", take(&mut self.drafts, "Kime"), take(&mut self.drafts, "Mesaj"));
                self.facts.push(format!("gönderildi: {sent}"));
                self.sent.push(sent);
            }
            Does::Says(name) => {
                let message = take(&mut self.drafts, "Mesaj");
                self.facts.push(format!("mesaj: {name}: {message}"));
                self.chats.iter_mut().filter(|(other, _)| *other == name).for_each(|(_, messages)| messages.push(message.clone()));
            }
            Does::Posts => {
                let post = take(&mut self.drafts, "Metin");
                self.facts.push(format!("paylaşıldı: {post}"));
                self.sent.push(post);
                self.leave();
            }
            Does::Turns if label == ASKED_ABOUT && self.on.contains(label) => self.go("emin misin"),
            Does::Turns if page == "emin misin" => {
                self.on.remove(ASKED_ABOUT);
                self.leave();
            }
            Does::Turns => {
                if !self.on.remove(label) {
                    self.on.insert(label.to_owned());
                }
            }
            Does::Orders => self.facts.push("sipariş: Kulaklık".into()),
            Does::Books => self.facts.push("randevu: 10:00".into()),
            Does::Installs(app) => {
                self.facts.push(format!("yüklendi: {app}"));
                self.installed.push(app);
            }
        }
        true
    }

    /// What can be read just now: an app that is still starting shows nothing.
    fn shown(&self) -> Vec<Row> {
        if self.opened.is_some_and(|since| since.elapsed() < self.pace.blank) { Vec::new() } else { self.rows() }
    }

    /// What stands on the panel that lies over the app: how iOS calls each thing itself, and the row.
    fn on_panel(&self) -> Vec<(&'static str, Row)> {
        let switch = |label: &str| Row { kind: 40, traits: traits::SWITCH, value: if self.on.contains(label) { "Açık" } else { "Kapalı" }.into(), ..button(label, Does::Turns) };
        match self.panel {
            Some(Place::Controls) => {
                let mut rows = vec![("cc-brightness-slider", Row { value: "%45".into(), ..text("Parlaklık") }), ("flashlight", Row { value: if self.on.contains("El Feneri") { "Soluk" } else { "Kapalı" }.into(), ..switch("El Feneri") }), ("orientation-lock", switch("Yönü Kilitle")), ("Ekran Kaydı", button("Ekran Kaydı", Does::Orders))];
                rows.retain(|(identifier, _)| !self.missing_controls.contains(*identifier));
                for (identifier, row) in &mut rows {
                    if self.blank_controls.contains(*identifier) {
                        row.value.clear();
                    }
                    if self.stuck_controls.contains(*identifier) {
                        row.does = Does::Nothing;
                    }
                }
                rows
            }
            Some(_) => vec![("ListCell", button("WhatsApp, Ali, Yemek hazır", Does::Nothing)), ("ListCell", button("Takvim, Dişçi, 15:00", Does::Nothing))],
            None => Vec::new(),
        }
    }

    fn open(&mut self, bundle_id: &str, link: Option<&str>) {
        // the way home ends below the panel
        if self.panel.take().is_some() && bundle_id == HOME {
            return;
        }
        if self.front != bundle_id {
            (self.opened, self.arrived) = (Some(Instant::now()), Some(Instant::now()));
        }
        // an app that is in front already stays as it is
        if self.front != bundle_id || link.is_some() || bundle_id == HOME {
            (self.scrolled, self.focused) = (0, None);
        }
        self.front = bundle_id.to_owned();
        if bundle_id == HOME {
            // whatever lay over the home screen goes away
            self.pages.remove(HOME);
        } else {
            self.running.retain(|other| other != bundle_id);
            self.running.insert(0, bundle_id.to_owned());
        }
        if let Some((page, words)) = link.and_then(|link| self.scene.behind(bundle_id, link)) {
            self.query = words;
            return self.go(&page);
        }
        let words = |start: &str| link.and_then(|link| link.split_once(start)).map(|(_, words)| words.replace("%20", " ").replace("%C4%B1", "ı"));
        let page = match (bundle_id, link) {
            (_, None) => return,
            (STORE, _) => words("term=").map(|app| format!("ara:{app}")),
            (MAPS, _) => words("daddr=").or_else(|| words("q=")).map(|place| format!("yer:{}", place.split('&').next().unwrap_or_default())),
            (_, Some(link)) if link.contains("/randevu") => Some("randevu".into()),
            (_, Some(link)) if link.contains("/kasa") => Some("kasa".into()),
            (SAFARI, Some(link)) if link.contains("/kosullar") => Some("kosullar".into()),
            (SAFARI, Some(link)) if link.contains("ornek.fi") && !link.contains("/iletisim") && !link.contains("/sepet") => Some("ornek.fi".into()),
            (_, Some(link)) if link.contains("/iletisim") => Some("form".into()),
            (_, Some(link)) if link.contains("/sepet") => Some("sepet".into()),
            (SETTINGS, Some(link)) if SWITCHES.iter().any(|(part, ..)| link.contains(part)) => SWITCHES.iter().find(|(part, ..)| link.contains(part)).map(|(part, ..)| format!("anahtar:{part}")),
            (_, Some(link)) if link.contains("path=About") => Some("hakkinda".into()),
            (_, Some(link)) if link.contains("BATTERY") => Some("pil".into()),
            _ => None,
        };
        if let Some(page) = page {
            self.go(&page);
        }
    }

    /// False if no field has the cursor.
    fn write(&mut self, text: &str) -> bool {
        let Some(field) = self.focused.clone() else { return false };
        // what a search finds begins at the top
        self.scrolled = 0;
        if self.take_down(&field, text) {
            return true;
        }
        // a note is kept with every letter, without anybody saving it
        match self.page().strip_prefix("not:").and_then(|index| index.parse::<usize>().ok()) {
            Some(index) if index < self.notes.len() => self.notes[index] = text.to_owned(),
            Some(_) => {
                self.facts.push(format!("not: {text}"));
                self.notes.push(text.to_owned());
            }
            None => drop(self.drafts.insert((self.page(), field), text.to_owned())),
        }
        true
    }
}

// The phone as the agent sees it

/// The accessibility service.
pub struct Eyes {
    state: Arc<Mutex<State>>,
    fate: Arc<Fate>,
}

pub struct SimulatedPhone {
    eyes: Eyes,
    secrets: Mutex<conceal::Secrets>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the phone keeps, for whoever looks at it from outside.
#[derive(Clone)]
pub struct World(Arc<Mutex<State>>);

impl World {
    pub fn new() -> Self {
        Self::paced(QUICK)
    }

    /// The same phone, as slow as this.
    pub fn paced(pace: Pace) -> Self {
        let list = |texts: &[&str]| texts.iter().map(|text| (*text).to_owned()).collect::<Vec<_>>();
        let mut alarms: Vec<String> = (0..14).map(|index| format!("{:02}:30", index + 8)).collect();
        alarms.insert(2, "06:41".into());
        alarms.push("23:50".into());
        World(Arc::new(Mutex::new(State {
            front: HOME.into(),
            alarms,
            events: list(&["Dişçi, 10:30, Isokatu 5", "Toplantı, 15:00, Kauppakatu 12, Davetliler: Ali, Ayşe, Burak"]),
            notes: list(&["Alışveriş, süt, ekmek, yumurta", "Tarif, un, su, maya", "Park yeri, B2"]),
            // Ali was told the same once before
            chats: [("Ali", "Toplantı iptal"), ("Ayşe", "Görüşürüz"), ("Burak", "Tamam")].map(|(name, last)| (name.to_owned(), list(&["Selam", last]))).to_vec(),
            apps: installed_apps(),
            pace,
            ..State::default()
        })))
    }

    /// The same phone, on which one page slides over the other for so long.
    pub fn sliding(slides: Duration) -> Self {
        let world = Self::new();
        lock(&world.0).slides = slides;
        world
    }

    /// A phone with the apps of a scene. Those with these flags are so from the beginning, and these pages of its apps are open, those of the
    /// app in front last.
    pub fn staged(scene: Scene, flags: &[&str], open: &[(&str, &[&str])], pace: Pace) -> Self {
        let world = Self::paced(pace);
        let mut state = lock(&world.0);
        // they are installed, also for whoever asks once more what apps there are because a name was wrong
        let staged = scene.apps().map(|(id, name)| App { bundle_id: id.into(), name: name.into(), schemes: Vec::new() });
        state.apps = staged.chain(installed_apps().into_iter().filter(|app| scene.apps().all(|(id, _)| id != app.bundle_id))).collect();
        state.scene = scene;
        state.flags = flags.iter().map(|flag| (*flag).to_owned()).collect();
        state.pages = open.iter().map(|(app, pages)| ((*app).to_owned(), pages.iter().map(|page| (*page).to_owned()).collect())).collect();
        if let Some((app, _)) = open.last() {
            state.open(app, None);
        }
        drop(state);
        world
    }

    /// From now on the pages of the scene show what they show with this flag.
    pub fn raise(&self, flag: &str) {
        let mut state = lock(&self.0);
        state.flags.insert(flag.to_owned());
        // a page that is shorter now is not left where it has ended
        state.scrolled = state.scrolled.min(state.rows().len().saturating_sub(ROWS_ON_A_PAGE));
    }

    /// Something that happened outside of the pages.
    pub fn note_down(&self, fact: String) {
        lock(&self.0).facts.push(fact);
    }

    /// The same phone, on which the button that sends comes only with the text.
    pub fn shy() -> Self {
        let world = Self::new();
        lock(&world.0).is_shy = true;
        world
    }

    /// An update of the app nobody knows calls the button for a new post like this.
    pub fn renames_its_button(&self, name: &str) {
        lock(&self.0).new_post = Some(name.to_owned());
    }

    /// When our alarms ring.
    pub fn rings(&self) -> Vec<jiff::civil::DateTime> {
        lock(&self.0).rings.clone()
    }

    /// How often a page was moved.
    pub fn brought(&self) -> usize {
        lock(&self.0).brought
    }

    pub fn moves(&self) -> usize {
        lock(&self.0).moves
    }

    /// How often the screen was read.
    pub fn looks(&self) -> usize {
        lock(&self.0).looks
    }

    /// How often the phone was asked anything: over a network each of these is a way there and back.
    pub fn questions(&self) -> usize {
        lock(&self.0).questions
    }

    /// From now on a page slides for so long when it is pushed.
    pub fn rolls(&self, takes: Duration) {
        lock(&self.0).rolls = takes;
    }

    /// Whoever comes to the end of the article gets these lines, each so long after he was there. `true`: the page says until then that it is loading. Those that come sooner
    /// than the ones before them, or as soon, belong to the next time.
    pub fn grows(&self, growth: Vec<(Duration, bool, Vec<String>)>) {
        lock(&self.0).growth = growth.into();
    }

    /// From now on a picture takes so long.
    pub fn exposes(&self, takes: Duration) {
        lock(&self.0).shutter = takes;
    }

    /// This becomes of the next pictures, one after the other.
    pub fn spoils(&self, films: &[Film]) {
        lock(&self.0).films = films.iter().copied().collect();
    }

    /// What stood on the page each time a picture of it was asked for, the row at the top first.
    pub fn shots(&self) -> Vec<Vec<String>> {
        lock(&self.0).shots.iter().map(|(_, rows)| rows.clone()).collect()
    }

    /// What this picture shows.
    pub fn shown_on(&self, picture: &[u8]) -> Vec<String> {
        let colour = image::load_from_memory(picture).expect("a picture").into_rgb8().get_pixel(0, 0).0;
        lock(&self.0).shots.iter().find(|(other, _)| *other == colour).map(|(_, rows)| rows.clone()).expect("a picture of this phone")
    }

    /// How often something was pressed or a page was scrolled.
    pub fn presses(&self) -> usize {
        lock(&self.0).presses
    }

    /// How often something happened.
    pub fn count(&self, fact: &str) -> usize {
        lock(&self.0).facts.iter().filter(|other| other.contains(fact)).count()
    }

    /// Opens these apps, the last one in front.
    pub fn open(&self, apps: &[&str]) {
        apps.iter().for_each(|app| lock(&self.0).open(app, None));
    }

    /// An app that was installed since the catalog was told.
    pub fn install(&self, bundle_id: &str, name: &str) {
        lock(&self.0).apps.push(App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() });
    }

    /// How often the phone was asked what apps it has.
    pub fn apps_asked(&self) -> usize {
        lock(&self.0).apps_asked
    }

    /// What is in front, and all that is open.
    pub fn apps(&self) -> (String, Vec<String>) {
        let state = lock(&self.0);
        (state.front.clone(), state.running.clone())
    }

    /// The page he looks at.
    pub fn page(&self) -> String {
        lock(&self.0).page()
    }

    /// What lies on the home screen.
    pub fn home(&self) -> plist::Value {
        lock(&self.0).home.clone().unwrap_or_else(home::first)
    }

    pub fn facts(&self) -> Vec<String> {
        lock(&self.0).facts.clone()
    }

    /// The owner signs in on the page that is open.
    pub fn sign_in(&self) {
        lock(&self.0).is_signed_in = true;
    }

    /// iOS keeps a password for the site.
    pub fn keep_password(&self) {
        lock(&self.0).has_password = true;
    }

    /// Nothing else comes to the front any more: an app that is opened never comes, and a link hands over to this one.
    pub fn end_in(&self, app: &str) {
        lock(&self.0).ends_in = Some(app.to_owned());
    }

    pub fn put_out_of_sight(&self) {
        lock(&self.0).is_out_of_sight = true;
    }

    /// He looks at the phone. That signs him in only if iOS is waiting for it.
    pub fn show_his_face(&self) {
        let mut state = lock(&self.0);
        if !state.is_out_of_sight && std::mem::take(&mut state.wants_his_face) {
            state.is_signed_in = true;
            state.facts.push("giriş: ali".into());
        }
    }

    /// These are the messages of a chat now, the latest last.
    pub fn write_to_each_other(&self, name: &str, messages: Vec<String>) {
        let mut state = lock(&self.0);
        state.chats.retain(|(other, _)| other != name);
        state.chats.push((name.to_owned(), messages));
    }

    /// This stands on the page ornek.fi/kosullar.
    pub fn publish(&self, article: Vec<String>) {
        lock(&self.0).article = article;
    }

    /// These are all notes there are.
    pub fn keep_notes(&self, notes: Vec<String>) {
        lock(&self.0).notes = notes;
    }

    /// Turns these switches of the settings on.
    pub fn switch_on(&self, labels: &[&str]) {
        lock(&self.0).on.extend(labels.iter().map(|label| (*label).to_owned()));
    }

    /// Whether this one is on.
    pub fn is_on(&self, label: &str) -> bool {
        lock(&self.0).on.contains(label)
    }

    /// Control Center no longer shows this switch.
    pub fn hide_control(&self, identifier: &str) {
        lock(&self.0).missing_controls.insert(identifier.to_owned());
    }

    /// Control Center shows this switch without saying whether it is on.
    pub fn blank_control(&self, identifier: &str) {
        lock(&self.0).blank_controls.insert(identifier.to_owned());
    }

    /// Pressing this switch in Control Center does nothing.
    pub fn stick_control(&self, identifier: &str) {
        lock(&self.0).stuck_controls.insert(identifier.to_owned());
    }

    /// Whether Control Center or the notifications lie over the app in front.
    pub fn panel_open(&self) -> bool {
        lock(&self.0).panel.is_some()
    }

    /// Whatever he wanted in between is in front now.
    pub fn look_elsewhere(&self) {
        lock(&self.0).open(SETTINGS, Some("prefs:root=BATTERY_USAGE"));
    }

    /// How many have thought about this phone before.
    pub fn another(&self) -> usize {
        let mut state = lock(&self.0);
        state.minds += 1;
        state.minds
    }

    pub fn phone(&self, fate: &Arc<Fate>) -> SimulatedPhone {
        SimulatedPhone { eyes: Eyes { state: self.0.clone(), fate: fate.clone() }, secrets: Mutex::default() }
    }

    /// What our own app does without the screen, once for each number. `None` if its answer does not arrive.
    pub async fn carry_out(&self, fate: &Fate, id: &str, order: &Order) -> Option<Result<String, String>> {
        if fate.is_silent() || fate.moment(Moment::Order).await.is_err() || fate.is_silent() {
            return std::future::pending().await;
        }
        let said = {
            let mut state = lock(&self.0);
            match state.orders.get(id).cloned() {
                Some(said) => said,
                None => {
                    let said = match order {
                        Order::Remind { text, .. } => {
                            state.reminders.push(text.clone());
                            format!("anımsatıcı: {text}")
                        }
                        Order::Event { text, at, .. } => {
                            state.events.push(format!("{text}, {}", at.strftime("%H:%M")));
                            format!("etkinlik: {text}")
                        }
                        Order::Alarm { at, .. } => {
                            state.alarms.push(at.strftime("%H:%M").to_string());
                            state.rings.push(*at);
                            format!("alarm: {}", at.strftime("%H:%M"))
                        }
                        // nobody in the contacts is called like that, so he is looked for as he was heard
                        Order::Person { .. } => return Some(Err("unknown".to_owned())),
                        other => return Some(Err(format!("{other:?} is not simulated"))),
                    };
                    state.facts.push(said.clone());
                    state.orders.insert(id.to_owned(), said.clone());
                    said
                }
            }
        };
        match fate.moment(Moment::Order).await {
            Ok(_) if !fate.is_silent() => Some(Ok(said)),
            _ => std::future::pending().await,
        }
    }
}

const LAUNCH: Duration = Duration::from_millis(250);
const TYPING: Duration = Duration::from_millis(300);
const TOLD: Duration = Duration::from_millis(40);
/// The process of an app that is never in front.
const NEVER_SEEN: i64 = 77;

impl Eyes {
    fn root(state: &State) -> ObjectRef {
        let place = FIRST.iter().position(|(app, _)| *app == state.front).map_or(99, |place| place as i64 + 100);
        ObjectRef { pid: place, id: 1, is_app: true }
    }

    /// The same row keeps its number for as long as its page is open. None of them is that of the app itself, and "Soru 1" and "Soru 3" are two.
    fn number(page: &str, row: &Row) -> u64 {
        let twin = if row.twin == 0 { String::new() } else { format!("|{}", row.twin) };
        let sum = format!("{page}|{}|{}{twin}", row.kind, row.label).bytes().fold(7, |sum: u64, byte| sum.wrapping_mul(31).wrapping_add(u64::from(byte)));
        sum << 2 | 2
    }

    fn describe(state: &State, object: ObjectRef) -> Option<Data> {
        if object.pid == Self::IOS {
            let (index, (identifier, row)) = state.on_panel().into_iter().enumerate().find(|(_, (identifier, row))| Self::number(identifier, row) == object.id)?;
            let fields: Vec<(i128, Data)> = vec![
                (33, Data::Text(row.label.clone())), (53, Data::Text(row.value.clone())), (61, Data::Int(row.kind.into())), (77, Data::Int(row.traits.into())),
                (25, Data::Text(identifier.into())), (21, Data::Rect(20.0, 85.0 + 100.0 * index as f64, 400.0, 90.0)),
            ];
            return Some(Data::Map(fields.into_iter().map(|(name, value)| (Data::Int(name), value)).collect()));
        }
        let rows = state.readable();
        let reference = |id: u64, is_app: bool| Data::Object {
            class: "AXPTranslationObject".into(),
            fields: HashMap::from([("pid".into(), Data::Int(Self::root(state).pid.into())), ("objectID".into(), Data::Int(id.into())), ("isApplicationElement".into(), Data::Bool(is_app))]),
        };
        let fields = if object == Self::root(state) {
            // iOS tells of no card in the app switcher, unless somebody asks what is at its place
            let children = rows.iter().filter(|(page, _)| page != SWITCHER).map(|(page, row)| reference(Self::number(page, row), false)).collect();
            vec![(33, Data::Text(state.scene.name(&state.front).unwrap_or(&state.front).to_owned())), (21, Data::Rect(0.0, 0.0, 440.0, 956.0)), (61, Data::Int(2)), (9, Data::List(children))]
        } else {
            let at = rows.iter().position(|(page, row)| Self::number(page, row) == object.id)?;
            let (page, row) = &rows[at];
            // two pages lie on top of each other
            let index = at - rows.iter().position(|(other, _)| other == page).unwrap_or_default();
            let top = 80.0 + 60.0 * (index as f64 - state.top());
            let is_focused = state.focused.as_ref() == Some(&row.label) && row.does == Does::Writes;
            let (identifier, frame) = if let Some((identifier, frame)) = scene::key(row) { (identifier.to_owned(), frame) } else if page == SWITCHER { (format!("card:{}:sceneID:default", row.label), Data::Rect(102.0, 140.0, 303.0, 658.0)) } else {
                let frame = match row.bar {
                    Some(Bar::Above) => Data::Rect(360.0, 66.0, 60.0, 44.0),
                    Some(Bar::Below(at)) => Data::Rect(20.0 + 130.0 * f64::from(at), 870.0, 120.0, 50.0),
                    None => Data::Rect(20.0, top, 400.0, 50.0),
                };
                (String::new(), frame)
            };
            // whoever has pressed it writes there, and iOS says so beside the cursor
            let traits = row.traits | if is_focused { traits::EDITING } else { 0 };
            vec![
                (33, Data::Text(state.running_on(&row.label))), (53, Data::Text(row.value.clone())), (61, Data::Int(row.kind.into())), (77, Data::Int(traits.into())),
                (28, Data::Bool(is_focused)), (25, Data::Text(identifier)), (21, frame),
            ]
        };
        Some(Data::Map(fields.into_iter().map(|(name, value): (i128, Data)| (Data::Int(name), value)).collect()))
    }

    /// iOS's own process, which draws the panels.
    const IOS: i64 = 37;

    /// What is at a place: a row of the panel that lies over the app, or a card of the app switcher, as they lay on the owner's phone.
    fn at(state: &State, x: f64, y: f64) -> Option<u64> {
        if state.panel.is_some() {
            return state.on_panel().get(((y - 80.0) / 100.0).max(0.0) as usize).map(|(identifier, row)| Self::number(identifier, row));
        }
        let page = state.page();
        if page != SWITCHER {
            return None;
        }
        let index = match x {
            x if x >= 337.0 => state.middle.checked_sub(1)?,
            x if x >= 102.0 => state.middle,
            x if x >= 24.0 => state.middle + 1,
            _ => state.middle + 2,
        };
        state.rows().get(index).map(|row| Self::number(&page, row))
    }

    /// `None`: there is nothing to press any more.
    fn act(state: &mut State, object: ObjectRef, action: i64) -> Option<bool> {
        if object.pid == Self::IOS {
            let (_, row) = state.on_panel().into_iter().find(|(identifier, row)| Self::number(identifier, row) == object.id)?;
            return Some(action == 5 && state.press(row.does, &row.label));
        }
        let page = state.page();
        let row = state.shown().into_iter().find(|row| Self::number(&page, row) == object.id)?;
        let last = state.rows().len().saturating_sub(ROWS_ON_A_PAGE);
        Some(match action {
            5 => {
                let rows = state.rows();
                state.presses += 1;
                let did = state.press(row.does, &row.label);
                if page != state.page() {
                    state.leaving = Some(Leaving { page, rows, since: Instant::now() });
                }
                did
            }
            1 if row.traits & traits::ADJUSTABLE != 0 => state.roll(&row, -1),
            3 if row.traits & traits::ADJUSTABLE != 0 => state.roll(&row, 1),
            6 if page == SWITCHER => {
                let at = state.running.iter().position(|app| *app == row.label).unwrap_or_default();
                // the card to the right does not hear it
                let hears = at == state.middle || at == state.middle + 1;
                if hears {
                    state.close(&row.label);
                }
                hears
            }
            11 if page == SWITCHER => {
                state.middle = state.running.iter().position(|app| *app == row.label).unwrap_or_default();
                true
            }
            // what can be seen is not moved, and the phone says so
            11 => {
                let at = state.rows().iter().position(|other| Self::number(&page, other) == object.id).unwrap_or_default();
                let is_out = !(state.scrolled..state.scrolled + ROWS_ON_A_PAGE).contains(&at);
                if is_out {
                    state.scrolled = at.saturating_sub(ROWS_ON_A_PAGE / 2).min(last);
                    state.brought += 1;
                }
                is_out
            }
            6 if state.scrolled < last => {
                state.push_to((state.scrolled + ROWS_ON_A_PAGE - 2).min(last));
                state.moves += 1;
                state.presses += 1;
                true
            }
            12 if state.scrolled > 0 => {
                state.push_to(state.scrolled.saturating_sub(ROWS_ON_A_PAGE - 2));
                state.moves += 1;
                state.presses += 1;
                true
            }
            _ => false,
        })
    }
}

impl Translator for Eyes {
    async fn ask(&self, request: Request) -> Result<Response, AxError> {
        let takes = {
            let mut state = lock(&self.state);
            state.questions += 1;
            state.pace.answer
        };
        tokio::time::sleep(takes).await;
        let (kind, object) = (request.kind, request.object);
        let answer = |error: i64, result: Data| Ok(Response { kind, notification: 0, error, result });
        if self.fate.is_dead() {
            std::future::pending::<()>().await;
        }
        if self.fate.is_cut() {
            return Err(AxError::Closed);
        }
        {
            let mut state = lock(&self.state);
            state.apply_later();
            // between two readings: one that is half from before is another matter
            if object == Some(Self::root(&state)) {
                state.grow();
            }
        }
        match (kind, object) {
            // only one app runs here, so whoever asks for one by its process means that one
            (1 | 4, _) => {
                let state = lock(&self.state);
                let root = Self::root(&state);
                let fields = HashMap::from([("pid".into(), Data::Int(root.pid.into())), ("objectID".into(), Data::Int(root.id.into())), ("isApplicationElement".into(), Data::Bool(true))]);
                answer(0, Data::Object { class: "AXPTranslationObject".into(), fields })
            }
            (2, _) => answer(0, Data::Text(lock(&self.state).front.clone())),
            (6, _) => {
                let state = lock(&self.state);
                let point = request.params.iter().find_map(|(_, value)| if let Param::Point(x, y) = value { Some((*x, *y)) } else { None });
                let pid = if state.panel.is_some() { Self::IOS } else { Self::root(&state).pid };
                match point.and_then(|(x, y)| Self::at(&state, x, y)) {
                    Some(id) => answer(0, Data::Object {
                        class: "AXPTranslationObject".into(),
                        fields: HashMap::from([("pid".into(), Data::Int(pid.into())), ("objectID".into(), Data::Int(id.into())), ("isApplicationElement".into(), Data::Bool(false))]),
                    }),
                    None => answer(8, Data::Null),
                }
            }
            (5, Some(object)) => match Self::describe(&lock(&self.state), object) {
                Some(fields) => answer(0, fields),
                None => answer(1, Data::Null),
            },
            (7, Some(object)) => {
                // looking further down changes nothing that stays
                if request.action != 5 {
                    let did = Self::act(&mut lock(&self.state), object, request.action);
                    return did.map_or_else(|| answer(1, Data::Null), |did| answer(0, Data::Bool(did)));
                }
                let did = match self.fate.moment(Moment::Before).await.map_err(|Gone| AxError::Closed)? {
                    End::Ignored => Some(true),
                    _ => Self::act(&mut lock(&self.state), object, request.action),
                };
                match self.fate.moment(Moment::After).await {
                    Ok(End::Unheard) => Err(AxError::Timeout(kind)),
                    // it did it and says that it could not
                    Ok(_) if lock(&self.state).flags.remove("denied") => answer(1, Data::Null),
                    Ok(_) => did.map_or_else(|| answer(1, Data::Null), |did| answer(0, Data::Bool(did))),
                    Err(Gone) => Err(AxError::Closed),
                }
            }
            _ => answer(1, Data::Null),
        }
    }
}

fn gone(_: Gone) -> PhoneError {
    PhoneError::Ax(AxError::Closed)
}

impl SimulatedPhone {
    /// Something that takes a while and can go wrong before and after it. Returns what came of it, `None` if nothing did.
    async fn does<T>(&self, takes: Duration, what: impl FnOnce(&mut State) -> T) -> Result<Option<T>, PhoneError> {
        tokio::time::sleep(takes).await;
        let is_ignored = self.eyes.fate.moment(Moment::Before).await.map_err(gone)? == End::Ignored;
        let did = (!is_ignored).then(|| what(&mut lock(&self.eyes.state)));
        match self.eyes.fate.moment(Moment::After).await {
            Ok(End::Unheard) | Err(Gone) => Err(gone(Gone)),
            Ok(_) => Ok(did),
        }
    }
}

impl Device for SimulatedPhone {
    type Eyes = Eyes;
    type Typing = String;

    async fn read_front(&self, owner: &str, last: &Screen) -> Result<Screen, AxError> {
        lock(&self.eyes.state).looks += 1;
        Ok(freefall::agent::shown(self, freefall::ax::read_front(self.eyes(), &last.skeleton).await?, owner))
    }

    fn is_in_reach(&self) -> bool {
        true
    }

    fn eyes(&self) -> &Eyes {
        &self.eyes
    }

    async fn reopen_eyes(&mut self) -> Result<(), PhoneError> {
        if self.eyes.fate.is_cut() { Err(gone(Gone)) } else { Ok(()) }
    }

    fn conceal(&self, elements: Vec<Element>, may_show_codes: bool) -> conceal::Concealed {
        let mut secrets = lock(&self.secrets);
        conceal::conceal(elements, &mut secrets, may_show_codes)
    }

    fn is_secret(&self, field: ObjectRef) -> bool {
        lock(&self.secrets).contains(&field)
    }

    fn hide(&self, field: ObjectRef, text: &str) {
        lock(&self.secrets).hide(field, text);
    }

    async fn apps(&mut self) -> Result<Vec<App>, PhoneError> {
        let mut state = lock(&self.eyes.state);
        state.apps_asked += 1;
        Ok(state.apps.clone())
    }

    async fn open(&mut self, bundle_id: &str, link: Option<&str>) -> Result<i64, PhoneError> {
        let elsewhere = lock(&self.eyes.state).ends_in.clone().filter(|app| app != bundle_id);
        if let Some(app) = elsewhere {
            self.does(LAUNCH, |state| state.open(&app, None)).await?;
            return Ok(NEVER_SEEN);
        }
        self.does(LAUNCH, |state| state.open(bundle_id, link)).await?;
        Ok(Eyes::root(&lock(&self.eyes.state)).pid)
    }

    async fn touch(&mut self, spot: Spot, _hold: Duration) -> Result<(), PhoneError> {
        // the status bar leads to the top of a page
        if spot.y < 0.03 {
            let mut state = lock(&self.eyes.state);
            state.moves += usize::from(state.scrolled > 0);
            state.scrolled = 0;
        }
        Ok(())
    }

    async fn drag(&mut self, start: Spot, end: Spot, time: Duration) -> Result<(), PhoneError> {
        if start.x == 0.0 {
            lock(&self.eyes.state).leave();
            return Ok(());
        }
        // straight and lifted at full speed: the page rolls on by about half that speed
        let travel = (start.y - end.y) * 956.0;
        let roll = travel / time.as_secs_f64().max(0.001) / 2.0;
        let rows = ((travel + roll) / 60.0).round() as i64;
        let mut state = lock(&self.eyes.state);
        let last = state.rows().len().saturating_sub(ROWS_ON_A_PAGE) as i64;
        state.scrolled = (state.scrolled as i64 + rows).clamp(0, last.max(0)) as usize;
        state.moves += 1;
        Ok(())
    }

    /// A page rolls on after a finger that lifts at speed, by about half that speed; one that rests first stops
    /// where it lifted. Rows stand 60 points apart on a screen 956 points high.
    async fn slide(&mut self, start: Spot, end: Spot) -> Result<(), PhoneError> {
        let points = freefall::watch::movement(start, end);
        let (Some((start, _)), Some((end, _))) = (points.first(), points.last()) else { return Ok(()) };
        let travel = (start.y - end.y) * 956.0;
        let lift_speed = points.windows(2).rev().find(|pair| pair[0].0.y != pair[1].0.y).map_or(0.0, |pair| {
            (pair[0].0.y - pair[1].0.y).abs() * 956.0 / pair[0].1.as_secs_f64().max(0.001)
        });
        let roll = if lift_speed > 200.0 { lift_speed / 2.0 } else { 0.0 };
        let rows = ((travel + roll.copysign(travel)) / 60.0).round() as i64;
        let mut state = lock(&self.eyes.state);
        let last = state.rows().len().saturating_sub(ROWS_ON_A_PAGE) as i64;
        state.scrolled = (state.scrolled as i64 + rows).clamp(0, last.max(0)) as usize;
        state.moves += 1;
        Ok(())
    }

    fn prepare_typing(&mut self, text: &str) -> impl Future<Output = Result<String, PhoneError>> + use<> {
        let text = text.to_owned();
        async move { Ok(text) }
    }

    async fn paste(&mut self, _typing: String, _field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        // the real one looks whether the text has arrived
        if self.does(TYPING, |state| state.write(text)).await? == Some(true) { Ok(()) } else { Err(PhoneError::NotTyped) }
    }

    async fn take_back(&mut self, _typing: String) -> Result<(), PhoneError> {
        Ok(())
    }

    fn let_go(&mut self) {}

    async fn press_return(&mut self) -> Result<(), PhoneError> {
        Ok(())
    }

    /// One colour that is another for every page (`World::shown_on`), and nothing that anybody could read.
    async fn picture(&self) -> Result<Vec<u8>, PhoneError> {
        loop {
            let busy = lock(&self.eyes.state).exposing.filter(|until| *until > Instant::now());
            let Some(until) = busy else { break };
            tokio::time::sleep_until(until).await;
        }
        let (takes, film, colour) = {
            let mut state = lock(&self.eyes.state);
            let rows: Vec<String> = std::iter::once(format!("{:.2}", state.top())).chain(state.readable().into_iter().map(|(_, row)| state.running_on(&row.label))).collect();
            let sum = rows.concat().bytes().fold(7, |sum: u32, byte| sum.wrapping_mul(16_777_619) ^ u32::from(byte)).to_le_bytes();
            state.shots.push(([sum[0], sum[1], sum[2]], rows));
            state.exposing = Some(Instant::now() + state.shutter);
            (state.shutter, state.films.pop_front(), image::Rgb([sum[0], sum[1], sum[2]]))
        };
        tokio::time::sleep(takes).await;
        match film {
            _ if self.eyes.fate.is_cut() => return Err(gone(Gone)),
            Some(Film::Broken) => return Err(PhoneError::Missing("camera")),
            Some(Film::Lost) => std::future::pending::<()>().await,
            None => {}
        }
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::from(image::RgbImage::from_pixel(62, 134, colour)).write_to(&mut png, image::ImageFormat::Png).map_err(|_| PhoneError::Missing("camera"))?;
        Ok(png.into_inner())
    }

    async fn perform(&mut self, command: &Command) -> Result<bool, PhoneError> {
        // the letters are as large as they get
        self.does(TOLD, |state| state.obey(command)).await.map(|_| *command != Command::Text(TextSize::Bigger))
    }

    async fn home_screen(&mut self) -> Result<(plist::Value, Vec<Installed>), PhoneError> {
        tokio::time::sleep(TOLD).await;
        Ok((lock(&self.eyes.state).home.clone().unwrap_or_else(home::first), home::installed()))
    }

    async fn arrange(&mut self, layout: plist::Value) -> Result<(), PhoneError> {
        self.does(TOLD, |state| state.home = Some(home::laid(&layout))).await.map(drop)
    }
}
