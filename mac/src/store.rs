//! What Freefall keeps on this Mac: plans, habits, what it remembers of the owner and how he uses the phone in sealed
//! files, and the keys and the passcode in the Keychain.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use jiff::civil::DateTime;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::brains::Kept;
use crate::core::fact::Memory;
use crate::core::habit::{self, Habit};
use crate::core::provider::{Provider, Secret};
use crate::core::job::Job;
use crate::core::schedule::{self, Plan, When};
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
    /// `None` for what is no secret.
    seal: Option<Seal>,
    content: T,
}

impl<T: Serialize + DeserializeOwned + Default> Shelf<T> {
    fn load(name: &str) -> Result<Self, StoreError> {
        Self::load_from(&folder(), name)
    }

    fn load_from(folder: &Path, name: &str) -> Result<Self, StoreError> {
        let path = folder.join(name);
        let content = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|source| StoreError::Damaged { path: path.clone(), source })?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => T::default(),
            Err(source) => return Err(StoreError::File { path, source }),
        };
        Ok(Self { path, seal: None, content })
    }

    /// The same in a sealed file. One from before there were any is taken over, once, and does not stay beside it.
    fn unseal(folder: &Path, name: &str, seal: &Seal) -> Result<Self, StoreError> {
        let (path, plain) = (folder.join(name).with_extension("sealed"), folder.join(name).with_extension("json"));
        let mut shelf = Self { path, seal: Some(seal.clone()), content: T::default() };
        match read(&shelf.path)? {
            Some(sealed) => shelf.content = shelf.opened(&sealed)?,
            None => {
                if let Some(bytes) = read(&plain)? {
                    shelf.replace(serde_json::from_slice(&bytes).map_err(|source| StoreError::Damaged { path: plain.clone(), source })?)?;
                    // the old one goes only when the new one can be read
                    shelf.content = shelf.opened(&read(&shelf.path)?.unwrap_or_default())?;
                }
            }
        }
        // a crash may have left the old one here, or one that was being written
        for left in [plain.with_extension("new"), plain] {
            remove(&left)?;
        }
        Ok(shelf)
    }

    /// The name a file is sealed under.
    fn name(&self) -> String {
        self.path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }

    fn opened(&self, sealed: &[u8]) -> Result<T, StoreError> {
        let Some(seal) = &self.seal else { return self.parsed(sealed) };
        let bytes = seal.open(&self.name(), sealed).map_err(|source| StoreError::Sealed { path: self.path.clone(), source })?;
        self.parsed(&bytes)
    }

    fn parsed(&self, bytes: &[u8]) -> Result<T, StoreError> {
        serde_json::from_slice(bytes).map_err(|source| StoreError::Damaged { path: self.path.clone(), source })
    }

    fn replace(&mut self, content: T) -> Result<(), StoreError> {
        let failed = |source| StoreError::File { path: self.path.clone(), source };
        std::fs::create_dir_all(self.path.parent().unwrap_or(Path::new("."))).map_err(failed)?;
        let fresh = self.path.with_extension("new");
        let bytes = serde_json::to_vec_pretty(&content).map_err(|source| StoreError::Damaged { path: self.path.clone(), source })?;
        let bytes = match &self.seal {
            Some(seal) => seal.close(&self.name(), &bytes).map_err(|source| StoreError::Sealed { path: self.path.clone(), source })?,
            None => bytes,
        };
        let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&fresh).map_err(failed)?;
        file.write_all(&bytes).map_err(failed)?;
        // what counts as done must be on the disk before it is done
        file.sync_all().map_err(failed)?;
        std::fs::rename(&fresh, &self.path).map_err(failed)?;
        self.content = content;
        Ok(())
    }
}

/// `None` if there is no such file.
fn read(path: &Path) -> Result<Option<Vec<u8>>, StoreError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(StoreError::File { path: path.to_owned(), source }),
    }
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
        Shelf::load("settings.json").map(Self)
    }

    pub fn now(&self) -> Settings {
        self.0.content
    }

    pub fn change(&mut self, settings: Settings) -> Result<(), StoreError> {
        if settings == self.0.content { Ok(()) } else { self.0.replace(settings) }
    }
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

pub struct Plans(Shelf<Vec<Plan>>);

impl Plans {
    pub fn load(seal: &Seal) -> Result<Self, StoreError> {
        Self::load_from(&folder(), seal)
    }

    pub fn load_from(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::unseal(folder, "plans", seal).map(Self)
    }

    pub fn all(&self) -> &[Plan] {
        &self.0.content
    }

    pub fn add(&mut self, when: When, task: &str, words: &str, now: DateTime) -> Result<(), StoreError> {
        self.0.replace(schedule::add(self.all(), when, task, words, now))
    }

    /// Call before a plan is carried out: what is not on the disk would be done again after a crash.
    pub fn begin(&mut self, id: u32, now: DateTime) -> Result<(), StoreError> {
        self.0.replace(schedule::begun(self.all(), id, now))
    }

    /// Returns whether there was such a plan.
    pub fn remove(&mut self, id: u32) -> Result<bool, StoreError> {
        let kept: Vec<Plan> = self.all().iter().filter(|plan| plan.id != id).cloned().collect();
        let was_there = kept.len() < self.all().len();
        self.0.replace(kept)?;
        Ok(was_there)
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

pub struct Habits(Shelf<Vec<Habit>>);

impl Habits {
    pub fn load(seal: &Seal) -> Result<Self, StoreError> {
        Self::at(&folder(), seal)
    }

    pub(crate) fn at(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::unseal(folder, "habits", seal).map(Self)
    }

    pub fn all(&self) -> &[Habit] {
        &self.0.content
    }

    pub fn learn(&mut self, pattern: &str, lines: Vec<String>, now: DateTime) -> Result<(), StoreError> {
        self.0.replace(habit::learned(self.all(), pattern, lines, now))
    }

    pub fn use_one(&mut self, pattern: &str, has_worked: bool, now: DateTime) -> Result<(), StoreError> {
        self.0.replace(habit::used(self.all(), pattern, has_worked, now))
    }

    pub fn forget(&mut self, pattern: &str) -> Result<(), StoreError> {
        self.0.replace(habit::forgotten(self.all(), pattern))
    }

    /// Leaves only these.
    pub fn keep(&mut self, habits: Vec<Habit>) -> Result<(), StoreError> {
        if habits.len() == self.all().len() { Ok(()) } else { self.0.replace(habits) }
    }
}

/// What is remembered about the owner.
pub struct Facts(Shelf<Memory>);

impl Facts {
    pub(crate) fn at(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::unseal(folder, "facts", seal).map(Self)
    }

    pub fn now(&self) -> &Memory {
        &self.0.content
    }

    pub fn change(&mut self, memory: Memory) -> Result<(), StoreError> {
        if memory == self.0.content { Ok(()) } else { self.0.replace(memory) }
    }
}

/// Which app he used when.
pub struct Usage(Shelf<Diary>);

impl Usage {
    pub(crate) fn at(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Shelf::unseal(folder, "usage", seal).map(Self)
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
    if let Ok(key) = security_framework::passwords::get_generic_password(SERVICE, "app") {
        return Ok(key);
    }
    let key: [u8; 32] = rand::random();
    security_framework::passwords::set_generic_password(SERVICE, "app", &key)?;
    Ok(key.to_vec())
}

/// What our files are sealed with. It is made up only if there has never been one: a Keychain that only refuses has it
/// still, and a new one in its place would cost the owner everything that is remembered.
pub fn seal() -> Result<Seal, StoreError> {
    const SERVICE: &str = "dev.freefall.files";
    const NOT_FOUND: i32 = -25300;
    let key = match security_framework::passwords::get_generic_password(SERVICE, "mac") {
        Ok(key) => <[u8; 32]>::try_from(key.as_slice()).map_err(|_| StoreError::Key(key.len()))?,
        Err(error) if error.code() == NOT_FOUND => {
            // before there is a new key, or a crash in between would leave files that nothing opens
            set_aside(&folder())?;
            let key: [u8; 32] = rand::random();
            security_framework::passwords::set_generic_password(SERVICE, "mac", &key)?;
            key
        }
        Err(error) => return Err(error.into()),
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
pub fn introduction(udid: &str) -> Option<Vec<u8>> {
    security_framework::passwords::get_generic_password(INTRODUCTION, udid).ok()
}

pub fn keep_introduction(udid: &str, record: &[u8]) -> Result<(), StoreError> {
    Ok(security_framework::passwords::set_generic_password(INTRODUCTION, udid, record)?)
}

/// Where the phone was in a private network when its app last told.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Place {
    address: Option<Ipv4Addr>,
}

/// Nothing until the Mac was introduced and the app has told the address.
pub fn anywhere(udid: &str) -> Result<Option<Anywhere>, StoreError> {
    let place = Shelf::<Place>::load("place.json")?.content;
    Ok(place.address.and_then(|address| Some(Anywhere { address, record: introduction(udid)? })))
}

pub fn keep_place(address: Ipv4Addr) -> Result<(), StoreError> {
    Shelf::<Place>::load("place.json")?.replace(Place { address: Some(address) })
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
    if brain_key(provider).is_none() {
        return Ok(());
    }
    Ok(security_framework::passwords::delete_generic_password(BRAIN, &account(provider))?)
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

    #[test]
    fn a_plain_file_is_taken_over_once_and_does_not_stay() {
        let folder = Folder::new();
        let seal = Seal::new(&[7; 32]);
        std::fs::write(folder.0.join("habits.json"), serde_json::to_vec_pretty(&habits()).expect("written")).expect("written");
        // what a crash left behind while the plain file was written
        std::fs::write(folder.0.join("habits.new"), "[{\"pattern\": \"anneme").expect("written");
        let taken: Shelf<Vec<Habit>> = Shelf::unseal(&folder.0, "habits", &seal).expect("taken over");
        assert_eq!(taken.content, habits());
        assert_eq!(folder.files(), ["habits.sealed"]);
        let file = std::fs::read(folder.0.join("habits.sealed")).expect("there");
        assert!(!String::from_utf8_lossy(&file).contains("Fatma"));
        // from then on the sealed one counts, also next to one that a crash left there
        std::fs::write(folder.0.join("habits.json"), "[]").expect("written");
        let again: Shelf<Vec<Habit>> = Shelf::unseal(&folder.0, "habits", &seal).expect("opened");
        assert_eq!((again.content, folder.files()), (habits(), vec!["habits.sealed".to_owned()]));
    }

    #[test]
    fn what_is_replaced_is_gone_from_the_file() {
        let folder = Folder::new();
        let seal = Seal::new(&[7; 32]);
        let mut shelf: Shelf<Vec<Habit>> = Shelf::unseal(&folder.0, "habits", &seal).expect("empty");
        assert!(shelf.content.is_empty() && folder.files().is_empty());
        shelf.replace(habits()).expect("written");
        shelf.replace(Vec::new()).expect("written");
        assert_eq!(folder.files(), ["habits.sealed"]);
        let file = std::fs::read(folder.0.join("habits.sealed")).expect("there");
        assert_eq!(seal.open("habits", &file).as_deref(), Ok(&b"[]"[..]));
    }

    #[test]
    fn a_file_that_cannot_be_opened_is_not_touched() {
        let folder = Folder::new();
        let mut shelf: Shelf<Vec<Habit>> = Shelf::unseal(&folder.0, "habits", &Seal::new(&[7; 32])).expect("empty");
        shelf.replace(habits()).expect("written");
        let before = std::fs::read(folder.0.join("habits.sealed")).expect("there");
        let other: Result<Shelf<Vec<Habit>>, StoreError> = Shelf::unseal(&folder.0, "habits", &Seal::new(&[8; 32]));
        assert!(matches!(other, Err(StoreError::Sealed { .. })));
        assert_eq!(std::fs::read(folder.0.join("habits.sealed")).expect("there"), before);
        // a damaged plain file is no reason to begin anew either
        std::fs::write(folder.0.join("plans.json"), "[{").expect("written");
        let damaged: Result<Shelf<Vec<Plan>>, StoreError> = Shelf::unseal(&folder.0, "plans", &Seal::new(&[7; 32]));
        assert!(matches!(damaged, Err(StoreError::Damaged { .. })) && folder.files().contains(&"plans.json".to_owned()));
        // only when the key is lost for good they step aside
        set_aside(&folder.0).expect("moved");
        assert_eq!(folder.files(), ["habits.lost", "plans.json"]);
    }
}
