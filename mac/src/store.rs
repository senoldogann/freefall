//! What Freefall keeps on this Mac: the plans in a file only the owner can read, the passcode in the Keychain.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use jiff::civil::DateTime;

use crate::core::schedule::{self, Plan, When};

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

pub struct Plans {
    path: PathBuf,
    plans: Vec<Plan>,
}

impl Plans {
    pub fn load() -> Result<Self, StoreError> {
        let path = folder().join("plans.json");
        let plans = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|source| StoreError::Damaged { path: path.clone(), source })?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(source) => return Err(StoreError::File { path, source }),
        };
        Ok(Self { path, plans })
    }

    pub fn all(&self) -> &[Plan] {
        &self.plans
    }

    pub fn add(&mut self, when: When, task: &str, words: &str, now: DateTime) -> Result<(), StoreError> {
        self.replace(schedule::add(&self.plans, when, task, words, now))
    }

    /// Call before a plan is carried out: what is not on the disk would be done again after a crash.
    pub fn begin(&mut self, id: u32, now: DateTime) -> Result<(), StoreError> {
        self.replace(schedule::begun(&self.plans, id, now))
    }

    /// Returns whether there was such a plan.
    pub fn remove(&mut self, id: u32) -> Result<bool, StoreError> {
        let kept: Vec<Plan> = self.plans.iter().filter(|plan| plan.id != id).cloned().collect();
        let was_there = kept.len() < self.plans.len();
        self.replace(kept)?;
        Ok(was_there)
    }

    fn replace(&mut self, plans: Vec<Plan>) -> Result<(), StoreError> {
        let failed = |source| StoreError::File { path: self.path.clone(), source };
        std::fs::create_dir_all(folder()).map_err(failed)?;
        let fresh = self.path.with_extension("new");
        let bytes = serde_json::to_vec_pretty(&plans).map_err(|source| StoreError::Damaged { path: self.path.clone(), source })?;
        let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&fresh).map_err(failed)?;
        file.write_all(&bytes).map_err(failed)?;
        std::fs::rename(&fresh, &self.path).map_err(failed)?;
        self.plans = plans;
        Ok(())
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
