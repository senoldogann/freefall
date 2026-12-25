//! What Freefall keeps on this Mac: the plans in a file only the owner can read, the passcode in the Keychain.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use jiff::civil::DateTime;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::core::habit::{self, Habit};
use crate::core::job::Job;
use crate::core::schedule::{self, Plan, When};
use crate::core::settings::Settings;
use crate::way::Anywhere;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("cannot use {path}: {source}")]
    File { path: PathBuf, source: std::io::Error },
    #[error("{path} is damaged: {source}")]
    Damaged { path: PathBuf, source: serde_json::Error },
    #[error("the Keychain refused: {0}")]
    Keychain(#[from] security_framework::base::Error),
}

fn folder() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/Freefall")
}

/// Something in a file only the owner can read. It is replaced as a whole, so that a crash leaves the old one or the new
/// one.
struct Shelf<T> {
    path: PathBuf,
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
        Ok(Self { path, content })
    }

    fn replace(&mut self, content: T) -> Result<(), StoreError> {
        let failed = |source| StoreError::File { path: self.path.clone(), source };
        std::fs::create_dir_all(self.path.parent().unwrap_or(&self.path)).map_err(failed)?;
        let fresh = self.path.with_extension("new");
        let bytes = serde_json::to_vec_pretty(&content).map_err(|source| StoreError::Damaged { path: self.path.clone(), source })?;
        let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&fresh).map_err(failed)?;
        file.write_all(&bytes).map_err(failed)?;
        // what counts as done must be on the disk before it is done
        file.sync_all().map_err(failed)?;
        std::fs::rename(&fresh, &self.path).map_err(failed)?;
        self.content = content;
        Ok(())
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

pub struct Plans(Shelf<Vec<Plan>>);

impl Plans {
    pub fn load() -> Result<Self, StoreError> {
        Self::load_from(&folder())
    }

    pub fn load_from(folder: &Path) -> Result<Self, StoreError> {
        Shelf::load_from(folder, "plans.json").map(Self)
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
    pub fn load() -> Result<Self, StoreError> {
        Self::load_from(&folder())
    }

    pub fn load_from(folder: &Path) -> Result<Self, StoreError> {
        Shelf::load_from(folder, "jobs.json").map(Self)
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
pub struct Memory(Vec<Job>);

impl Keep for Memory {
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
    pub fn load() -> Result<Self, StoreError> {
        Shelf::load("habits.json").map(Self)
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
