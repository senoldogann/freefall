//! What Freefall keeps on this Mac: plans, habits, what it remembers of the owner and how he uses the phone in sealed
//! files, and the keys and the passcode in the Keychain.
//!
//! Plans and habits were in plain files before there were sealed ones. They stay there, where the version before finds
//! them, until this one is installed in its place (`seal_up`), and go back there for a version before it (`unseal`).

use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use hmac::{Hmac, Mac};
use jiff::civil::DateTime;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::brains::Kept;
#[cfg(feature = "direct")]
use crate::brain::{Count, Till};
use crate::core::along::Prints;
use crate::core::atlas::Atlas;
use crate::core::catalog::App;
use crate::core::fact::Memory;
use crate::core::habit::{self, Habit, HabitBook};
use crate::core::provider::{Provider, Secret};
use crate::core::job::Job;
use crate::core::schedule::{self, Edge, Owed, Plan, Said, When};
use crate::core::settings::Settings;
use crate::core::usage::Diary;
use crate::seal::{Broken, Seal};
use crate::way::Anywhere;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("cannot use {path}: {source}")]
    File { path: PathBuf, source: std::io::Error },
    #[error("{path} is damaged: {source}")]
    Damaged { path: PathBuf, source: serde_json::Error },
    #[error("{path} cannot be opened: {source}")]
    Sealed { path: PathBuf, source: Broken },
    #[error("the key of our files in the Keychain has {0} bytes instead of 32")]
    Key(usize),
    #[error("the companion pairing key is not 32 bytes")]
    PairKey,
    #[error("the companion's protected version in the Keychain is not understood")]
    PairVersion,
    #[error("cannot write down how the home screen was: {0}")]
    Layout(#[from] plist::Error),
    #[error("the Keychain refused: {0}")]
    Keychain(#[from] security_framework::base::Error),
}

pub(crate) fn folder() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/Freefall")
}

/// Something in a file only the owner can read. It is replaced as a whole, so that a crash leaves the old one or the new
/// one.
struct Shelf<T> {
    path: PathBuf,
    /// `None` for what is no secret, and for plans and habits that are not sealed yet.
    seal: Option<Seal>,
    content: T,
}

impl<T: Serialize + DeserializeOwned + Default> Shelf<T> {
    fn load(name: &str) -> Result<Self, StoreError> {
        Self::open(folder().join(name), None)
    }

    fn open(path: PathBuf, seal: Option<Seal>) -> Result<Self, StoreError> {
        let mut shelf = Self { path, seal, content: T::default() };
        if let Some(bytes) = read(&shelf.path)? {
            let bytes = if let Some(seal) = &shelf.seal { opened(&shelf.path, &bytes, seal)? } else { bytes };
            shelf.content = serde_json::from_slice(&bytes).map_err(|source| StoreError::Damaged { path: shelf.path.clone(), source })?;
        }
        Ok(shelf)
    }

    fn sealed(folder: &Path, name: &str, seal: &Seal) -> Result<Self, StoreError> {
        Self::open(places(folder, name).1, Some(seal.clone()))
    }

    /// The same for what may still be in a plain file.
    fn unseal(folder: &Path, name: &str, seal: &Seal) -> Result<Self, StoreError> {
        let (plain, sealed) = places(folder, name);
        if read(&sealed)?.is_none() && read(&plain)?.is_some() {
            return Self::open(plain, None);
        }
        // left by a crash or by an older version that was only tried; nobody would forget what is in it
        remove(&plain)?;
        Self::sealed(folder, name, seal)
    }

    fn replace(&mut self, content: T) -> Result<(), StoreError> {
        self.write(serde_json::to_vec_pretty(&content))?;
        self.content = content;
        Ok(())
    }

    fn write(&self, content: serde_json::Result<Vec<u8>>) -> Result<(), StoreError> {
        let bytes = content.map_err(|source| StoreError::Damaged { path: self.path.clone(), source })?;
        write(&self.path, &if let Some(seal) = &self.seal { closed(&self.path, &bytes, seal)? } else { bytes })
    }
}

/// The plain and the sealed file of this name.
fn places(folder: &Path, name: &str) -> (PathBuf, PathBuf) {
    (folder.join(name).with_extension("json"), folder.join(name).with_extension("sealed"))
}

const ONCE_PLAIN: [&str; 2] = ["plans", "habits"];

/// Seals plans and habits. Nobody else may use them meanwhile. After a crash in the middle of it the next call goes on.
pub(crate) fn seal_up(folder: &Path, seal: &Seal) -> Result<(), StoreError> {
    for name in ONCE_PLAIN {
        let (plain, sealed) = places(folder, name);
        if let (None, Some(content)) = (read(&sealed)?, read(&plain)?) {
            write(&sealed, &closed(&sealed, &content, seal)?)?;
            // the plain one goes only when the new one can be read
            opened(&sealed, &read(&sealed)?.unwrap_or_default(), seal)?;
        }
        remove(&plain)?;
    }
    Ok(())
}

/// Puts plans and habits back where a version that knows no sealed files looks for them.
pub(crate) fn unseal(folder: &Path, seal: &Seal) -> Result<(), StoreError> {
    for name in ONCE_PLAIN {
        let (plain, sealed) = places(folder, name);
        if let Some(content) = read(&sealed)? {
            write(&plain, &opened(&sealed, &content, seal)?)?;
            remove(&sealed)?;
        }
    }
    Ok(())
}

/// The name a file is sealed under.
fn name(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn opened(path: &Path, bytes: &[u8], seal: &Seal) -> Result<Vec<u8>, StoreError> {
    seal.open(&name(path), bytes).map_err(|source| StoreError::Sealed { path: path.to_owned(), source })
}

fn closed(path: &Path, bytes: &[u8], seal: &Seal) -> Result<Vec<u8>, StoreError> {
    seal.close(&name(path), bytes).map_err(|source| StoreError::Sealed { path: path.to_owned(), source })
}

/// `None` if there is no such file.
fn read(path: &Path) -> Result<Option<Vec<u8>>, StoreError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(StoreError::File { path: path.to_owned(), source }),
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    let failed = |source| StoreError::File { path: path.to_owned(), source };
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(failed)?;
    let fresh = path.with_extension("new");
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&fresh).map_err(failed)?;
    file.write_all(bytes).map_err(failed)?;
    // what counts as done must be on the disk before it is done
    file.sync_all().map_err(failed)?;
    std::fs::rename(&fresh, path).map_err(failed)
}

fn remove(path: &Path) -> Result<(), StoreError> {
    match std::fs::remove_file(path) {
        Err(source) if source.kind() != std::io::ErrorKind::NotFound => Err(StoreError::File { path: path.to_owned(), source }),
        _ => Ok(()),
    }
}

/// What the owner chose in the app last.
pub struct Choices(Shelf<Settings>);

impl Choices {
    pub fn load() -> Result<Self, StoreError> {
        let choices = Self(Shelf::load("settings.json")?);
        choices.now().language.becomes_usual();
        Ok(choices)
    }

    pub fn now(&self) -> Settings {
        self.0.content
    }

    pub fn want_the_mac(&mut self) -> Result<(), StoreError> {
        self.change(Settings { works_alone: false, ..self.now() })
    }

    pub fn change(&mut self, settings: Settings) -> Result<(), StoreError> {
        settings.language.becomes_usual();
        if settings == self.0.content { Ok(()) } else { self.0.replace(settings) }
    }
}

/// Whether other programs of this Mac may hand something to the phone (`crate::programs`). Off until he says so here; no app changes it.
pub fn agents_are_on() -> Result<bool, StoreError> {
    Shelf::<bool>::load("agents.json").map(|switch| switch.content)
}

pub fn switch_agents(is_on: bool) -> Result<(), StoreError> {
    Shelf::<bool>::load("agents.json")?.replace(is_on)
}

/// Whom he lets think.
pub struct Thoughts(Shelf<Kept>);

impl Thoughts {
    pub fn load() -> Result<Self, StoreError> {
        Shelf::load("brain.json").map(Self)
    }

    pub fn now(&self) -> &Kept {
        &self.0.content
    }

    pub fn change(&mut self, kept: Kept) -> Result<(), StoreError> {
        self.0.replace(kept)
    }
}

/// The plans of a time and those of a place are in a file each: a version from before reads the first and does not know the second, so it neither loses nor misreads one.
pub struct Plans {
    clock: Shelf<Vec<Plan>>,
    place: Shelf<Vec<Plan>>,
    /// Both, as `all` hands them out.
    all: Vec<Plan>,
}

const PLACE_PLANS: &str = "place_plans";

impl Plans {
    /// Where nobody keeps any. Whoever writes one down all the same gets an error.
    pub fn none() -> Self {
        let nowhere = || Shelf { path: PathBuf::new(), seal: None, content: Vec::new() };
        Self { clock: nowhere(), place: nowhere(), all: Vec::new() }
    }

    pub fn load(seal: &Seal) -> Result<Self, StoreError> {
        Self::load_from(&folder(), seal)
    }

    pub fn load_from(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        let clock = Shelf::<Vec<Plan>>::unseal(folder, "plans", seal)?;
        let place = Shelf::<Vec<Plan>>::sealed(folder, PLACE_PLANS, seal)?;
        let all = clock.content.iter().chain(&place.content).cloned().collect();
        Ok(Self { clock, place, all })
    }

    /// Whether anybody keeps them here.
    pub fn is_kept(&self) -> bool {
        !self.clock.path.as_os_str().is_empty()
    }

    pub fn all(&self) -> &[Plan] {
        &self.all
    }

    /// Writes only the file that has changed.
    fn replace(&mut self, plans: Vec<Plan>) -> Result<(), StoreError> {
        let (place, clock): (Vec<Plan>, Vec<Plan>) = plans.into_iter().partition(|plan| matches!(plan.when, When::Place { .. }));
        if clock != self.clock.content {
            self.clock.replace(clock)?;
        }
        if place != self.place.content {
            self.place.replace(place)?;
        }
        self.all = self.clock.content.iter().chain(&self.place.content).cloned().collect();
        Ok(())
    }

    pub fn add(&mut self, when: When, task: &str, words: &str, now: DateTime) -> Result<(), StoreError> {
        self.replace(schedule::add(self.all(), when, task, words, now))
    }

    /// He has arrived at this place or left it, as the app on his phone says.
    pub fn reach(&mut self, place: &str, edge: Edge, at: DateTime) -> Result<(), StoreError> {
        self.replace(schedule::reached(self.all(), place, edge, at))
    }

    /// Call before a plan is carried out: what is not on the disk would be done again after a crash.
    pub fn begin(&mut self, id: u32, now: DateTime) -> Result<(), StoreError> {
        self.replace(schedule::begun(self.all(), id, now))
    }

    /// Returns whether there was such a plan.
    pub fn remove(&mut self, id: u32) -> Result<bool, StoreError> {
        let kept: Vec<Plan> = self.all().iter().filter(|plan| plan.id != id).cloned().collect();
        let was_there = kept.len() < self.all().len();
        self.replace(kept)?;
        Ok(was_there)
    }
}

/// The reports that are owed for plans that came due, sealed like the plans and beside them.
pub struct Debts(Shelf<Vec<Owed>>);

impl Debts {
    pub fn load(seal: &Seal) -> Result<Self, StoreError> {
        Self::at(&folder(), seal)
    }

    pub(crate) fn at(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::sealed(folder, "owed", seal).map(Self)
    }

    pub fn all(&self) -> &[Owed] {
        &self.0.content
    }

    /// Call before `Plans::begin`: a debt that is not on the disk would be lost with the plan, and one written after
    /// it could be lost alone. This way round, a plan that comes due again replaces its debt.
    pub fn owe(&mut self, plan: &Plan, now: DateTime) -> Result<(), StoreError> {
        self.0.replace(schedule::owed(self.all(), plan, now))
    }

    pub fn settle(&mut self, plan: u32, result: Said) -> Result<(), StoreError> {
        self.0.replace(schedule::settled(self.all(), plan, result))
    }

    pub fn told(&mut self, plan: u32, at: DateTime) -> Result<(), StoreError> {
        self.0.replace(schedule::told(self.all(), plan, at))
    }

    pub fn told_latest(&mut self, plan: u32) -> Result<(), StoreError> {
        self.0.replace(schedule::told_latest(self.all(), plan))
    }

    /// Drops what is too old to tell.
    pub fn keep(&mut self, now: DateTime) -> Result<(), StoreError> {
        let kept = schedule::kept(self.all(), now);
        if kept.len() == self.all().len() { Ok(()) } else { self.0.replace(kept) }
    }
}

/// Where jobs are kept. What it has taken is there after a crash.
pub trait Keep {
    fn all(&self) -> &[Job];
    fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError>;
}

/// What is not finished, on the disk.
pub struct Jobs(Shelf<Vec<Job>>);

impl Jobs {
    pub fn load(seal: &Seal) -> Result<Self, StoreError> {
        Self::load_from(&folder(), seal)
    }

    pub fn load_from(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::unseal(folder, "jobs", seal).map(Self)
    }
}

impl Keep for Jobs {
    fn all(&self) -> &[Job] {
        &self.0.content
    }

    fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
        self.0.replace(jobs)
    }
}

/// What thinking has cost on a day, in the sums of `brain::Purse`. Without a key it is still told that something was spent, so it is sealed like the rest.
#[cfg(feature = "direct")]
pub struct Spent(Shelf<Option<(jiff::civil::Date, u64)>>);

#[cfg(feature = "direct")]
impl Spent {
    pub fn load_from(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::sealed(folder, "spent", seal).map(Self)
    }

    pub fn till(self) -> Till {
        let (day, used) = self.0.content.unwrap_or_else(|| (self.today(), 0));
        Till::new(day, used, self)
    }
}

#[cfg(feature = "direct")]
impl Count for Spent {
    fn today(&self) -> jiff::civil::Date {
        crate::clock::now().date()
    }

    fn write(&mut self, day: jiff::civil::Date, used: u64) -> bool {
        let written = self.0.replace(Some((day, used)));
        if let Err(error) = &written {
            tracing::warn!(%error, "what was spent is not written down");
        }
        written.is_ok()
    }
}

/// The same for as long as this program runs, for whoever does single tasks and is not started again.
#[derive(Default)]
pub struct Passing(Vec<Job>);

impl Keep for Passing {
    fn all(&self) -> &[Job] {
        &self.0
    }

    fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
        self.0 = jobs;
        Ok(())
    }
}

pub struct Habits(Shelf<HabitBook>);

impl Habits {
    pub fn load(seal: &Seal) -> Result<Self, StoreError> {
        Self::load_from(&folder(), seal)
    }

    pub fn load_from(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::unseal(folder, "habits", seal).map(Self)
    }

    /// How long requests were done (`core::precedent`), each under his own words. They stand apart, because a Mac from before would carry them out like habits.
    pub fn ways(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::sealed(folder, "ways", seal).map(Self)
    }

    pub fn all(&self) -> &HabitBook {
        &self.0.content
    }

    pub fn learn(&mut self, pattern: &str, lines: Vec<String>, now: DateTime) -> Result<(), StoreError> {
        self.0.replace(self.all().learned(pattern, lines, now))
    }

    pub fn learn_so_far(&mut self, pattern: &str, lines: Vec<String>, now: DateTime) -> Result<(), StoreError> {
        self.0.replace(self.all().learned_so_far(pattern, lines, now))
    }

    pub fn rephrase(&mut self, pattern: &str, others: &[String]) -> Result<(), StoreError> {
        self.0.replace(habit::rephrased(self.all(), pattern, others).into())
    }

    pub fn use_one(&mut self, pattern: &str, has_worked: bool, now: DateTime) -> Result<(), StoreError> {
        self.0.replace(habit::used(self.all(), pattern, has_worked, now).into())
    }

    pub fn forget(&mut self, pattern: &str) -> Result<(), StoreError> {
        self.0.replace(habit::forgotten(self.all(), pattern).into())
    }

    /// Puts these in the place of all.
    pub fn take_over(&mut self, habits: Vec<Habit>) -> Result<(), StoreError> {
        if habits == **self.all() { Ok(()) } else { self.0.replace(habits.into()) }
    }

    /// Leaves only these.
    pub fn keep(&mut self, habits: Vec<Habit>) -> Result<(), StoreError> {
        if habits.len() == self.all().len() { Ok(()) } else { self.0.replace(habits.into()) }
    }
}

/// How the home screen was: as iOS told it, and which apps were only in the App Library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Before {
    layout: String,
    pub library: Vec<String>,
}

impl Before {
    pub fn new(layout: &plist::Value, library: Vec<String>) -> Result<Self, StoreError> {
        let mut text = Vec::new();
        layout.to_writer_xml(&mut text)?;
        Ok(Self { layout: String::from_utf8_lossy(&text).into_owned(), library })
    }

    pub fn layout(&self) -> Result<plist::Value, StoreError> {
        Ok(plist::from_bytes(self.layout.as_bytes())?)
    }
}

/// So many changes of the home screen can be undone, one after another.
const MOST_LAYOUTS: usize = 5;

/// How the home screen was before it was changed, the latest last.
pub struct Layouts(Shelf<Vec<Before>>);

impl Layouts {
    /// The same as `Plans::none`.
    pub fn none() -> Self {
        Self(Shelf { path: PathBuf::new(), seal: None, content: Vec::new() })
    }

    pub fn load(seal: &Seal) -> Result<Self, StoreError> {
        Self::load_from(&folder(), seal)
    }

    pub fn load_from(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::sealed(folder, "layouts", seal).map(Self)
    }

    pub fn last(&self) -> Option<&Before> {
        self.0.content.last()
    }

    pub fn keep(&mut self, before: Before) -> Result<(), StoreError> {
        let surplus = (self.0.content.len() + 1).saturating_sub(MOST_LAYOUTS);
        self.0.replace(self.0.content.iter().skip(surplus).cloned().chain([before]).collect())
    }

    pub fn drop_last(&mut self) -> Result<(), StoreError> {
        let left = self.0.content.len().saturating_sub(1);
        self.0.replace(self.0.content[..left].to_vec())
    }
}

/// The apps that were on the phone when it was last here, for whoever is asked to open one while nobody can enter it.
pub struct Apps(Shelf<Vec<App>>);

impl Apps {
    pub fn load(seal: &Seal) -> Result<Self, StoreError> {
        Shelf::sealed(&folder(), "apps", seal).map(Self)
    }

    pub fn all(&self) -> &[App] {
        &self.0.content
    }

    pub fn replace(&mut self, apps: Vec<App>) -> Result<(), StoreError> {
        if apps == self.0.content { Ok(()) } else { self.0.replace(apps) }
    }
}

/// What is remembered about the owner.
pub struct Facts(Shelf<Memory>);

impl Facts {
    pub fn load_from(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::sealed(folder, "facts", seal).map(Self)
    }

    pub fn now(&self) -> &Memory {
        &self.0.content
    }

    pub fn change(&mut self, memory: Memory) -> Result<(), StoreError> {
        if memory == self.0.content { Ok(()) } else { self.0.replace(memory) }
    }
}

/// What his apps look like. What is learned is written down when nobody waits; if this ends before, it is learned again.
pub struct Maps {
    shelf: Shelf<Atlas>,
    is_written: bool,
}

impl Maps {
    pub fn load_from(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Ok(Self { shelf: Shelf::sealed(folder, "maps", seal)?, is_written: true })
    }

    pub fn now(&self) -> &Atlas {
        &self.shelf.content
    }

    pub fn learn(&mut self, atlas: Atlas) {
        self.is_written &= atlas == self.shelf.content;
        self.shelf.content = atlas;
    }

    /// Writes down what was learned since the last time, once: a disk that refuses is not asked again before there is more.
    pub fn write_down(&mut self) -> Result<(), StoreError> {
        if std::mem::replace(&mut self.is_written, true) { Ok(()) } else { self.shelf.write(serde_json::to_vec(&self.shelf.content)) }
    }

    pub fn forget_if_changed(&mut self, atlas: Atlas) -> Result<(), StoreError> {
        if atlas == self.shelf.content { Ok(()) } else { self.forget(atlas) }
    }

    /// Leaves only this, and what is gone from it is gone from the disk when this comes back.
    pub fn forget(&mut self, atlas: Atlas) -> Result<(), StoreError> {
        self.learn(atlas);
        let done = self.write_down();
        // this must not stay there, so it is tried once more
        self.is_written = done.is_ok();
        done
    }
}

/// What this Mac knows of the copies that lie on the phone, and what it owes the phone because of them. All of it is still owed after this program was started anew.
pub struct Copies {
    handed: Shelf<Handed>,
    /// So many things were forgotten here since then. Whoever has packed before the last one has packed something that has to go.
    forgotten: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Handed {
    /// Which memory of his this is: a number made up the first time something is handed over. Files that begin anew, because their key is lost, are another one, and what is
    /// not in them was not forgotten.
    origin: Option<String>,
    /// Something of it may lie on the phone.
    is_there: bool,
    /// Something was forgotten here since it was joined there last.
    #[serde(default)]
    owes_joining: bool,
    /// He wants everything forgotten, also what the phone has learned by itself.
    #[serde(default)]
    owes_everything: bool,
    /// The phone works alone and has not heard yet that this Mac is out of it.
    #[serde(default)]
    owes_farewell: bool,
}

impl Copies {
    pub(crate) fn at(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Ok(Self { handed: Shelf::sealed(folder, "handed", seal)?, forgotten: 0 })
    }

    fn change(&mut self, handed: Handed) -> Result<(), StoreError> {
        if handed == self.handed.content { Ok(()) } else { self.handed.replace(handed) }
    }

    fn now(&self) -> Handed {
        self.handed.content.clone()
    }

    /// Call before anything is handed over: nobody may hear whether it arrived. Returns the number of this memory.
    pub fn hand_over(&mut self) -> Result<String, StoreError> {
        let origin = self.now().origin.unwrap_or_else(|| format!("{:032x}", rand::random::<u128>()));
        self.change(Handed { origin: Some(origin.clone()), is_there: true, ..self.now() })?;
        Ok(origin)
    }

    /// Call before something is forgotten here: if this program ends in between, both are joined once for nothing.
    pub fn owe_joining(&mut self) -> Result<(), StoreError> {
        self.forgotten += 1;
        self.change(Handed { owes_joining: self.handed.content.is_there, ..self.now() })
    }

    /// Call before everything is forgotten here. A phone may have learned alone without this Mac, and one that has nothing says so at once.
    pub fn owe_everything(&mut self) -> Result<(), StoreError> {
        self.forgotten += 1;
        self.change(Handed { owes_everything: true, ..self.now() })
    }

    pub fn owes_joining(&self) -> bool {
        self.handed.content.owes_joining
    }

    pub fn owes_everything(&self) -> bool {
        self.handed.content.owes_everything
    }

    /// How often something was forgotten since this program was started.
    pub fn forgotten(&self) -> u64 {
        self.forgotten
    }

    /// The phone has nothing any more.
    pub fn let_go(&mut self) -> Result<(), StoreError> {
        self.change(Handed { is_there: false, owes_joining: false, owes_everything: false, ..self.now() })
    }

    /// The phone has all that is known here now, and nothing of what was forgotten. What it has learned by itself is not touched by that.
    pub fn joined(&mut self) -> Result<(), StoreError> {
        self.change(Handed { is_there: true, owes_joining: false, ..self.now() })
    }

    pub fn owes_farewell(&self) -> bool {
        self.handed.content.owes_farewell
    }

    /// Whether he wants this Mac, as the app says. One that is to go owes the app its last word.
    pub fn heard(&mut self, settings: &Settings) -> Result<(), StoreError> {
        self.change(Handed { owes_farewell: settings.works_alone, ..self.now() })
    }

    /// Call when the last word was said on a line that was there.
    pub fn said_farewell(&mut self) -> Result<(), StoreError> {
        self.change(Handed { owes_farewell: false, ..self.now() })
    }
}

/// What the Mac had when the phone took it over last (`crate::along`), in prints of which nobody learns what it was.
pub(crate) struct Taken(Shelf<Last>);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Last {
    /// Of `origin`
    from: String,
    /// By the name of their file.
    prints: BTreeMap<String, Prints>,
    /// What a taking was about to write and did not come to its end with.
    #[serde(default)]
    begun: BTreeMap<String, Prints>,
}

impl Taken {
    pub fn at(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::sealed(folder, "taken", seal).map(Self)
    }

    /// Of one kind. Nothing if it was another memory, or never.
    pub fn of(&self, origin: &str, kind: &str) -> Prints {
        self.last(origin).prints.get(kind).cloned().unwrap_or_default()
    }

    /// The same of a taking that did not come to its end.
    pub fn begun(&self, origin: &str, kind: &str) -> Prints {
        self.last(origin).begun.get(kind).cloned().unwrap_or_default()
    }

    /// Call before anything of this is written: whatever of it lies here if that stops is from the Mac.
    pub fn begin(&mut self, origin: &str, news: &BTreeMap<String, Prints>) -> Result<(), StoreError> {
        let mut last = self.last(origin);
        for (kind, prints) in news {
            let known = last.prints.get(kind).cloned().unwrap_or_default();
            last.begun.entry(kind.clone()).or_default().extend(prints.difference(&known).cloned());
        }
        last.begun.retain(|_, prints| !prints.is_empty());
        self.write(last)
    }

    /// Call when all of this kind is written. The others stay as they were.
    pub fn keep(&mut self, origin: &str, kind: &str, news: &BTreeMap<String, Prints>) -> Result<(), StoreError> {
        let mut last = self.last(origin);
        last.begun.remove(kind);
        last.prints.insert(kind.to_owned(), news.get(kind).cloned().unwrap_or_default());
        self.write(last)
    }

    /// What is known of this memory, which is nothing if it was another one.
    fn last(&self, origin: &str) -> Last {
        if self.0.content.from == origin { self.0.content.clone() } else { Last { from: origin.to_owned(), ..Last::default() } }
    }

    fn write(&mut self, last: Last) -> Result<(), StoreError> {
        if last == self.0.content { Ok(()) } else { self.0.replace(last) }
    }
}

/// Takes away all that the phone has learned and taken over. What was taken goes last: if this ends in the middle, the rest still counts as forgotten.
pub fn forget_everything(folder: &Path) -> Result<(), StoreError> {
    for name in ["facts", "habits", "ways", "maps", "taken"] {
        let (plain, sealed) = places(folder, name);
        remove(&sealed)?;
        remove(&plain)?;
    }
    Ok(())
}

/// Which app he used when.
pub struct Usage(Shelf<Diary>);

impl Usage {
    pub(crate) fn at(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::sealed(folder, "usage", seal).map(Self)
    }

    pub fn now(&self) -> &Diary {
        &self.0.content
    }

    pub fn change(&mut self, diary: Diary) -> Result<(), StoreError> {
        if diary == self.0.content { Ok(()) } else { self.0.replace(diary) }
    }
}

/// What this Mac and the app on the phone know and nobody else: 32 bytes, made up the first time.
pub fn shared_key() -> Result<Vec<u8>, StoreError> {
    const SERVICE: &str = "dev.freefall.key";
    pairing_key(security_framework::passwords::get_generic_password(SERVICE, "app"), |key| {
        security_framework::passwords::set_generic_password(SERVICE, "app", key)
    })
}

fn check_pairing_key(key: &[u8]) -> Result<(), StoreError> {
    if key.len() == 32 { Ok(()) } else { Err(StoreError::PairKey) }
}

fn pairing_key(value: security_framework::base::Result<Vec<u8>>, keep: impl FnOnce(&[u8]) -> security_framework::base::Result<()>) -> Result<Vec<u8>, StoreError> {
    if let Some(key) = if_kept(value)? {
        check_pairing_key(&key)?;
        return Ok(key);
    }
    let key: [u8; 32] = rand::random();
    keep(&key)?;
    Ok(key.to_vec())
}

const COMPANION_VERSION: &str = "dev.freefall.companion-version";
const COMPANION_MARKER: &[u8] = b"1";

/// The marker belongs to a pairing generation, not to an address, a route or something from the greeting.
/// Keep the account derivation independent of the protocol version, and never put the account or key in a log.
fn companion_account(key: &[u8]) -> Result<String, StoreError> {
    check_pairing_key(key)?;
    let mut code = Hmac::<Sha256>::new_from_slice(key).expect("any length will do");
    code.update(b"freefall/companion/pairing-generation");
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(code.finalize().into_bytes()))
}

fn companion_marker(value: security_framework::base::Result<Vec<u8>>) -> Result<bool, StoreError> {
    match if_kept(value)? {
        None => Ok(false),
        Some(marker) if marker == COMPANION_MARKER => Ok(true),
        Some(_) => Err(StoreError::PairVersion),
    }
}

fn keep_companion_marker(value: security_framework::base::Result<Vec<u8>>, keep: impl FnOnce(&[u8]) -> security_framework::base::Result<()>) -> Result<(), StoreError> {
    if !companion_marker(value)? {
        keep(COMPANION_MARKER)?;
    }
    Ok(())
}

/// Before admitting an old greeting, inspect the durable marker for this exact pairing.
pub(crate) fn companion_is_sealed(key: &[u8]) -> Result<bool, StoreError> {
    let account = companion_account(key)?;
    companion_marker(security_framework::passwords::get_generic_password(COMPANION_VERSION, &account))
}

/// After a verified protected greeting and before sending Ready, remember that this pair speaks protected records.
pub(crate) fn seal_companion(key: &[u8]) -> Result<(), StoreError> {
    let account = companion_account(key)?;
    keep_companion_marker(security_framework::passwords::get_generic_password(COMPANION_VERSION, &account), |marker| {
        security_framework::passwords::set_generic_password(COMPANION_VERSION, &account, marker)
    })
}

/// What our files are sealed with. It is made up only if there has never been one: a Keychain that only refuses has it
/// still, and a new one in its place would cost the owner everything that is remembered.
pub fn seal() -> Result<Seal, StoreError> {
    const SERVICE: &str = "dev.freefall.files";
    let key = match if_kept(security_framework::passwords::get_generic_password(SERVICE, "mac"))? {
        Some(key) => <[u8; 32]>::try_from(key.as_slice()).map_err(|_| StoreError::Key(key.len()))?,
        None => {
            // before there is a new key, or a crash in between would leave files that nothing opens
            set_aside(&folder())?;
            let key: [u8; 32] = rand::random();
            security_framework::passwords::set_generic_password(SERVICE, "mac", &key)?;
            key
        }
    };
    Ok(Seal::new(&key))
}

/// Nobody can open what was sealed with a key that is lost. It must not keep Freefall from starting, and it is not ours
/// to throw away.
fn set_aside(folder: &Path) -> Result<(), StoreError> {
    let failed = |path: &Path, source| StoreError::File { path: path.to_owned(), source };
    let entries = match std::fs::read_dir(folder) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        entries => entries.map_err(|source| failed(folder, source))?,
    };
    for entry in entries {
        let path = entry.map_err(|source| failed(folder, source))?.path();
        if path.extension().is_some_and(|extension| extension == "sealed") {
            tracing::warn!(file = %path.display(), "sealed with a key that is lost, starting without it");
            std::fs::rename(&path, path.with_extension("lost")).map_err(|source| failed(&path, source))?;
        }
    }
    Ok(())
}

const INTRODUCTION: &str = "dev.freefall.introduction";

/// The key the phone knows this Mac by when it comes from anywhere. Whoever has it can use the phone's developer services.
pub fn introduction(udid: &str) -> Result<Option<Vec<u8>>, StoreError> {
    if_kept(security_framework::passwords::get_generic_password(INTRODUCTION, udid))
}

/// Only what was never kept is nothing. A Keychain that refuses, because it is locked or does not know this program, may hold it all the same,
/// and a new one in its place would cost what is there.
fn if_kept(found: security_framework::base::Result<Vec<u8>>) -> Result<Option<Vec<u8>>, StoreError> {
    const NOT_FOUND: i32 = -25300;
    match found {
        Ok(item) => Ok(Some(item)),
        Err(error) if error.code() == NOT_FOUND => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn keep_introduction(udid: &str, record: &[u8]) -> Result<(), StoreError> {
    Ok(security_framework::passwords::set_generic_password(INTRODUCTION, udid, record)?)
}

/// Where the phone was in a private network when its app last told.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Place {
    address: Option<Ipv4Addr>,
    port: Option<u16>,
}

/// Nothing until the Mac was introduced and the app has told the address.
pub fn anywhere(udid: &str) -> Result<Option<Anywhere>, StoreError> {
    let place = Shelf::<Place>::load("place.json")?.content;
    let Some(address) = place.address else { return Ok(None) };
    Ok(introduction(udid)?.map(|record| Anywhere { address, port: place.port, record }))
}

pub fn keep_place(address: Ipv4Addr, port: Option<u16>) -> Result<(), StoreError> {
    Shelf::<Place>::load("place.json")?.replace(Place { address: Some(address), port })
}

const BRAIN: &str = "dev.freefall.brain";

/// The name of a provider in the Keychain.
fn account(provider: Provider) -> String {
    format!("{provider:?}").to_lowercase()
}

/// The key he gave for a provider.
pub fn brain_key(provider: Provider) -> Option<Secret> {
    let bytes = security_framework::passwords::get_generic_password(BRAIN, &account(provider)).ok()?;
    String::from_utf8(bytes).ok().map(|key| Secret::new(&key))
}

pub fn keep_brain_key(provider: Provider, key: &Secret) -> Result<(), StoreError> {
    Ok(security_framework::passwords::set_generic_password(BRAIN, &account(provider), key.reveal().as_bytes())?)
}

pub fn drop_brain_key(provider: Provider) -> Result<(), StoreError> {
    drop_key(security_framework::passwords::delete_generic_password(BRAIN, &account(provider)))
}

/// A key that is already gone is dropped. A Keychain that could not be read or locked the item is not called a success.
fn drop_key(removed: security_framework::base::Result<()>) -> Result<(), StoreError> {
    const NOT_FOUND: i32 = -25300;
    match removed {
        Ok(()) => Ok(()),
        Err(error) if error.code() == NOT_FOUND => Ok(()),
        Err(error) => Err(error.into()),
    }
}

const KEYCHAIN_SERVICE: &str = "dev.freefall.passcode";

/// The phone's passcode, if the owner gave it.
pub fn passcode(udid: &str) -> Option<String> {
    let bytes = security_framework::passwords::get_generic_password(KEYCHAIN_SERVICE, udid).ok()?;
    String::from_utf8(bytes).ok()
}

pub fn keep_passcode(udid: &str, passcode: &str) -> Result<(), StoreError> {
    Ok(security_framework::passwords::set_generic_password(KEYCHAIN_SERVICE, udid, passcode.as_bytes())?)
}

pub fn forget_passcode(udid: &str) -> Result<(), StoreError> {
    Ok(security_framework::passwords::delete_generic_password(KEYCHAIN_SERVICE, udid)?)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn a_pairing_key_is_only_created_when_the_item_is_missing() {
        use security_framework::base::Error;

        let held = vec![7; 32];
        assert_eq!(pairing_key(Ok(held.clone()), |_| panic!("already held")).expect("held"), held);
        for code in [-25308, -25293] {
            assert!(matches!(pairing_key(Err(Error::from_code(code)), |_| panic!("not missing")), Err(StoreError::Keychain(error)) if error.code() == code));
        }
        for length in [0, 31, 33] {
            assert!(matches!(pairing_key(Ok(vec![7; length]), |_| panic!("invalid key")), Err(StoreError::PairKey)));
        }
        let mut written = Vec::new();
        let new = pairing_key(Err(Error::from_code(-25300)), |key| {
            written = key.to_vec();
            Ok(())
        }).expect("created");
        assert_eq!(new.len(), 32);
        assert_eq!(new, written);
        assert!(matches!(pairing_key(Err(Error::from_code(-25300)), |_| Err(Error::from_code(-25308))), Err(StoreError::Keychain(error)) if error.code() == -25308));
    }

    #[test]
    fn only_a_missing_marker_permits_the_old_protocol() {
        use security_framework::base::Error;

        assert!(!companion_marker(Err(Error::from_code(-25300))).expect("missing"));
        assert!(companion_marker(Ok(b"1".to_vec())).expect("sealed"));
        for bytes in [b"".as_slice(), b"0", b"2", b"1\0"] {
            assert!(matches!(companion_marker(Ok(bytes.to_vec())), Err(StoreError::PairVersion)));
        }
        for code in [-25308, -25293] {
            assert!(matches!(companion_marker(Err(Error::from_code(code))), Err(StoreError::Keychain(error)) if error.code() == code));
        }
    }

    #[test]
    fn sealing_a_pairing_preserves_the_marker_and_propagates_storage_failure() {
        use security_framework::base::Error;

        let mut written = Vec::new();
        keep_companion_marker(Err(Error::from_code(-25300)), |marker| {
            written = marker.to_vec();
            Ok(())
        }).expect("kept");
        assert_eq!(written, b"1");
        keep_companion_marker(Ok(written), |_| panic!("already sealed")).expect("unchanged");
        assert!(matches!(keep_companion_marker(Ok(b"2".to_vec()), |_| panic!("invalid marker")), Err(StoreError::PairVersion)));
        assert!(matches!(keep_companion_marker(Err(Error::from_code(-25293)), |_| panic!("not missing")), Err(StoreError::Keychain(error)) if error.code() == -25293));
        assert!(matches!(keep_companion_marker(Err(Error::from_code(-25300)), |_| Err(Error::from_code(-25308))), Err(StoreError::Keychain(error)) if error.code() == -25308));
    }

    #[test]
    fn a_companion_marker_belongs_to_the_pairing_key() {
        let account = companion_account(&[7; 32]).expect("account");
        // A made-up key: changing this account would lose existing markers on an upgrade.
        assert_eq!(account, "PPrgbceZBHuQOrsnf4MzpW3iKutzhoCcCgnK_G5ZaW8");
        assert_eq!(account, companion_account(&[7; 32]).expect("same account"));
        assert_ne!(account, companion_account(&[8; 32]).expect("new account"));
        assert!(matches!(companion_account(&[7; 31]), Err(StoreError::PairKey)));
    }

    #[test]
    fn dropping_a_key_ignores_only_a_missing_one() {
        use security_framework::base::Error;

        assert!(drop_key(Ok(())).is_ok());
        assert!(drop_key(Err(Error::from_code(-25300))).is_ok(), "already gone");
        for code in [-25308, -25293] {
            assert!(matches!(drop_key(Err(Error::from_code(code))), Err(StoreError::Keychain(error)) if error.code() == code));
        }
    }

    #[test]
    fn a_keychain_that_refuses_is_not_an_empty_one() {
        let refused = |code| if_kept(Err(security_framework::base::Error::from_code(code)));
        assert!(matches!(refused(-25300), Ok(None)));
        assert!(matches!(refused(-25308), Err(StoreError::Keychain(error)) if error.code() == -25308), "locked");
        assert!(matches!(if_kept(Ok(vec![1])), Ok(Some(kept)) if kept == [1]));
    }

    /// A folder of its own for a test, gone afterwards.
    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn new() -> Self {
            let path = std::env::temp_dir().join(format!("freefall-test-{:016x}", rand::random::<u64>()));
            std::fs::create_dir_all(&path).expect("a folder");
            Self(path)
        }

        fn files(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(&self.0).expect("a folder").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
            names.sort_unstable();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn habits() -> Vec<Habit> {
        habit::learned(&[], "WhatsApp'tan anneme * yaz", vec!["find \"WhatsApp\" \"Fatma Hanım\"".into()], DateTime::default())
    }

    const PLAIN: [&str; 2] = ["habits.json", "plans.json"];
    const SEALED: [&str; 2] = ["habits.sealed", "plans.sealed"];

    fn seal() -> Seal {
        Seal::new(&[7; 32])
    }

    /// The folder as the version before left it.
    fn before() -> Folder {
        let folder = Folder::new();
        std::fs::write(folder.0.join("habits.json"), serde_json::to_vec_pretty(&habits()).expect("written")).expect("written");
        std::fs::write(folder.0.join("plans.json"), "[]").expect("written");
        folder
    }

    fn known(folder: &Folder) -> Vec<Habit> {
        Habits::load_from(&folder.0, &seal()).expect("opened").all().to_vec()
    }

    fn file(folder: &Folder, name: &str) -> Vec<u8> {
        std::fs::read(folder.0.join(name)).expect("there")
    }

    #[test]
    fn a_version_that_is_only_tried_leaves_the_files_to_the_one_before() {
        let folder = before();
        let mut tried = Habits::load_from(&folder.0, &seal()).expect("opened");
        assert_eq!(**tried.all(), habits());
        tried.learn("müzik aç", vec!["open \"Spotify\"".into()], DateTime::default()).expect("written");
        assert_eq!(folder.files(), PLAIN);
        assert_eq!(serde_json::from_slice::<Vec<Habit>>(&file(&folder, "habits.json")).expect("plain").len(), 2);
    }

    #[test]
    fn plans_and_habits_are_sealed_and_go_back_as_they_were() {
        let folder = before();
        let plain = file(&folder, "habits.json");
        // what a crash left behind while the plain file was written
        std::fs::write(folder.0.join("habits.new"), "[{\"pattern\": \"anneme").expect("written");
        seal_up(&folder.0, &seal()).expect("sealed");
        assert_eq!((known(&folder), folder.files()), (habits(), SEALED.map(str::to_owned).to_vec()));
        assert!(!String::from_utf8_lossy(&file(&folder, "habits.sealed")).contains("Fatma"));
        for _ in 0..2 {
            unseal(&folder.0, &seal()).expect("opened");
            assert_eq!((file(&folder, "habits.json"), folder.files()), (plain.clone(), PLAIN.map(str::to_owned).to_vec()));
        }
    }

    #[test]
    fn a_crash_while_sealing_loses_nothing() {
        let sealed = seal().close("habits", &serde_json::to_vec(&habits()).expect("written")).expect("sealed");
        for (name, left) in [("habits.new", &sealed[..40]), ("habits.new", &sealed[..]), ("habits.sealed", &sealed[..])] {
            let folder = before();
            std::fs::write(folder.0.join(name), left).expect("written");
            assert_eq!(known(&folder), habits(), "{name}");
            seal_up(&folder.0, &seal()).expect("sealed");
            assert_eq!((known(&folder), folder.files()), (habits(), SEALED.map(str::to_owned).to_vec()), "{name}");
        }
    }

    #[test]
    fn what_an_older_version_leaves_beside_a_sealed_file_does_not_count() {
        let folder = before();
        seal_up(&folder.0, &seal()).expect("sealed");
        std::fs::write(folder.0.join("habits.json"), "[]").expect("written");
        assert_eq!((known(&folder), folder.files()), (habits(), SEALED.map(str::to_owned).to_vec()));
    }

    #[test]
    fn what_is_replaced_is_gone_from_the_file() {
        let folder = Folder::new();
        let mut kept = Habits::load_from(&folder.0, &seal()).expect("empty");
        assert!(kept.all().is_empty() && folder.files().is_empty());
        kept.keep(habits()).expect("written");
        kept.keep(Vec::new()).expect("written");
        assert_eq!(folder.files(), ["habits.sealed"]);
        assert_eq!(seal().open("habits", &file(&folder, "habits.sealed")).as_deref(), Ok(&b"[]"[..]));
    }

    #[test]
    fn a_plan_of_a_place_stands_where_the_version_before_does_not_read() {
        let folder = Folder::new();
        let mut plans = Plans::load_from(&folder.0, &seal()).expect("empty");
        let add = |plans: &mut Plans, when: &str| plans.add(schedule::parse(when).expect("valid"), "kedi", "", DateTime::default()).expect("written");
        add(&mut plans, "daily 08:00");
        assert_eq!(folder.files(), ["plans.sealed"]);
        add(&mut plans, "every arrive home");
        assert_eq!(folder.files(), ["place_plans.sealed", "plans.sealed"]);
        // what the version before reads has only what it knows
        let old = seal().open("plans", &file(&folder, "plans.sealed")).expect("opened");
        assert!(!String::from_utf8_lossy(&old).contains("place"));
        assert!(!String::from_utf8_lossy(&file(&folder, "place_plans.sealed")).contains("kedi"));
        let mut plans = Plans::load_from(&folder.0, &seal()).expect("opened again");
        assert_eq!(plans.all().iter().map(|plan| plan.id).collect::<Vec<_>>(), [1, 1001]);
        let later = DateTime::default().saturating_add(jiff::Span::new().hours(1));
        plans.reach("home", Edge::Arrive, later).expect("written");
        assert_eq!(Plans::load_from(&folder.0, &seal()).expect("opened again").all()[1].reached, Some(later));
        assert!(plans.remove(1001).expect("written"));
        assert_eq!(Plans::load_from(&folder.0, &seal()).expect("opened again").all().len(), 1);
    }

    #[test]
    fn a_debt_is_there_after_a_restart_until_it_is_told() {
        let folder = Folder::new();
        let plan = Plan { id: 3, when: schedule::parse("daily 08:00").expect("valid"), task: "hava".into(), words: String::new(), since: DateTime::default(), reached: None };
        let mut debts = Debts::at(&folder.0, &seal()).expect("empty");
        debts.owe(&plan, DateTime::default()).expect("written");
        assert_eq!(folder.files(), ["owed.sealed"]);
        assert!(!String::from_utf8_lossy(&file(&folder, "owed.sealed")).contains("hava"));
        let mut debts = Debts::at(&folder.0, &seal()).expect("opened again");
        assert_eq!(debts.all().len(), 1);
        assert_eq!(debts.all()[0].result, None);
        debts.settle(plan.id, Said { text: "Güneşli.".into(), has_worked: true }).expect("written");
        let mut debts = Debts::at(&folder.0, &seal()).expect("opened again");
        assert_eq!(debts.all()[0].result.as_ref().map(|said| said.text.as_str()), Some("Güneşli."));
        debts.told_latest(plan.id).expect("written");
        assert!(Debts::at(&folder.0, &seal()).expect("opened again").all().is_empty());
    }

    #[test]
    fn a_file_that_cannot_be_opened_is_not_touched() {
        let (folder, other) = (before(), Seal::new(&[8; 32]));
        seal_up(&folder.0, &seal()).expect("sealed");
        let sealed = file(&folder, "habits.sealed");
        assert!(matches!(Habits::load_from(&folder.0, &other), Err(StoreError::Sealed { .. })));
        assert!(matches!(unseal(&folder.0, &other), Err(StoreError::Sealed { .. })));
        assert_eq!((file(&folder, "habits.sealed"), folder.files()), (sealed, SEALED.map(str::to_owned).to_vec()));
        // only when the key is lost for good they step aside
        set_aside(&folder.0).expect("moved");
        assert_eq!(folder.files(), ["habits.lost", "plans.lost"]);
        // a damaged plain file is no reason to begin anew either
        std::fs::write(folder.0.join("habits.json"), "[{").expect("written");
        assert!(matches!(Habits::load_from(&folder.0, &seal()), Err(StoreError::Damaged { .. })) && folder.files().contains(&"habits.json".to_owned()));
    }

    #[test]
    fn whatever_is_done_to_habits_is_known_with_the_next_word() {
        use rand::rngs::StdRng;
        use rand::seq::IndexedRandom;
        use rand::{Rng, SeedableRng};

        let folder = Folder::new();
        let mut random = StdRng::seed_from_u64(3);
        let mut kept = Habits::load_from(&folder.0, &seal()).expect("empty");
        let patterns = ["App Store'da * sayfasını aç", "Uygulama mağazasında * sayfasını aç", "WhatsApp'tan *'ye * yaz", "WhatsApp'tan anneme * yaz", "*'i aç", "Spotify'ı aç", "spotifyı aç", "müzik aç", "Iğdır'ı göster"];
        let said = ["app store'da Duolingo sayfasını aç", "uygulama mağazasında Duolingo sayfasını aç", "Whatsapptan Ali'ye geliyorum yaz", "WhatsApp'tan anneme geliyorum yaz", "YouTube'u aç", "Spotify'ı aç lütfen", "müzik açar mısın", "ığdırı göster", "bugün hava nasıl", "App Store'da", ""];
        let lines = [vec!["find \"App Store\" \"*1\"".to_owned(), "tap \"*1\"".to_owned()], vec!["open \"*1\"".to_owned()], vec!["open \"Spotify\"".to_owned()], vec!["find \"WhatsApp\" \"Fatma Hanım\"".to_owned(), "look".to_owned()]];
        let answers = |kept: &Habits| said.map(|said| kept.all().recall(said, &[]));
        let music = crate::core::fact::New { text: "Müzik için Deezer kullanıyorsun.".into(), slot: None, name: None, quote: String::new(), source: crate::core::fact::Source::Said, until: None, is_on_purpose: true };
        let music = crate::core::fact::learned(&Memory::default(), &music, jiff::civil::Date::default()).facts;
        let traces = crate::core::fact::Traces { names: vec!["Fatma Hanım".into()], things: vec!["Spotify".into()] };
        let (mut done, mut other) = ([0; 9], 0);
        for round in 0..270 {
            let before = answers(&kept);
            let (pattern, way) = (*patterns.choose(&mut random).expect("some"), lines.choose(&mut random).expect("some").clone());
            let now = jiff::civil::date(2026, 12, 1).at(0, 0, 0, 0).saturating_add(jiff::Span::new().minutes(round));
            let work = random.random_range(0..12).min(done.len() + 2);
            match work {
                0 => kept.learn_so_far(pattern, way, now),
                1 => kept.rephrase(pattern, &["Uygulama mağazasında * sayfasını aç".into(), "şarkı çal".into()]),
                2 => kept.use_one(pattern, true, now),
                3 => kept.use_one(pattern, false, now),
                4 => kept.forget(pattern),
                5 => kept.keep(habit::untouched(kept.all(), &traces)),
                6 => kept.keep(habit::up_to_date(kept.all(), &music[0])),
                7 => kept.take_over(kept.all().iter().rev().skip(1).cloned().collect()),
                8 => {
                    kept = Habits::load_from(&folder.0, &seal()).expect("opened again");
                    Ok(())
                }
                _ => kept.learn(pattern, way, now),
            }
            .expect("written");
            if let Some(done) = done.get_mut(work) {
                *done += 1;
            }
            let list = kept.all().to_vec();
            let after = answers(&kept);
            assert_eq!(after, said.map(|said| habit::recall(&list, said, &[])), "after {work} with {pattern}");
            assert_eq!(known(&folder), list);
            other += usize::from(after != before);
        }
        assert!(done.iter().all(|times| *times > 5) && other > 60, "{done:?}, {other} of them changed an answer");
        // what could not be written down is not known either
        kept.take_over(habits()).expect("written");
        let before = answers(&kept);
        std::fs::remove_dir_all(&folder.0).expect("gone");
        std::fs::write(&folder.0, "").expect("in the way");
        assert!(kept.learn("müzik aç", vec!["open \"Spotify\"".into()], DateTime::default()).is_err());
        assert_eq!((answers(&kept), kept.all().len()), (before, 1));
        std::fs::remove_file(&folder.0).expect("gone");
    }
}
