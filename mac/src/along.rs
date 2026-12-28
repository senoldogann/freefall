//! What this Mac has learned goes along when its owner wants the phone to work without it: habits, what is remembered about him and the maps of his apps.
//!
//! It goes in pieces over the line to the app (`Load`), the next one only when the last has arrived, so that a slow line has room for other things. The app
//! passes them unread to the engine, which puts them together (`Gathering`) and joins them with what the phone has learned itself (`take_in`), in files of the
//! same names and the same form as on the Mac. Until all of it is there nothing is written. What is planned does not go along: the app keeps that list to be
//! looked at, and what lies in the file of the plans is carried out.
//!
//! Nothing of it may stand in a log, not even in an error of the reader, which quotes what it could not read.

use std::collections::BTreeMap;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::civil::Date;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::companion::{Companion, FromApp, ToApp};
use crate::core::along::{self, Before, Prints};
use crate::core::atlas::Atlas;
use crate::core::fact::{self, Fact, Memory, Traces};
use crate::core::habit::{self, Habit};
use crate::keeper;
use crate::seal::Seal;
use crate::store::{Facts, Habits, Maps, StoreError, Taken};

/// Half a second at 1 Mbit/s.
const PIECE: usize = 48 << 10;
/// Several times all that is ever kept (`MOST_HABITS`, `MOST_FACTS`, `MOST_MAPS`).
const MOST_PIECES: u32 = 256;

pub const HABITS: &str = "habits";
pub const FACTS: &str = "facts";
pub const MAPS: &str = "maps";

/// Each kind stands for itself, so that one from a newer Mac that nobody understands here does not cost the others.
#[derive(Serialize, Deserialize)]
pub struct Package {
    /// Which memory it is of (`store::origin`). Another Mac has forgotten nothing of what this one had.
    origin: String,
    #[serde(default)]
    habits: Value,
    #[serde(default)]
    facts: Value,
    #[serde(default)]
    maps: Value,
}

impl Package {
    pub fn new(origin: String, habits: &[Habit], facts: &Memory, maps: &Atlas) -> serde_json::Result<Self> {
        Ok(Self { origin, habits: serde_json::to_value(habits)?, facts: serde_json::to_value(facts)?, maps: serde_json::to_value(maps)? })
    }
}

// On the way

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    /// Of the whole. What was put together wrongly has another one.
    id: String,
    part: u32,
    of: u32,
    text: String,
}

impl Piece {
    pub fn answer(&self, went: Went) -> Took {
        Took { id: self.id.clone(), part: self.part, went, left: Vec::new() }
    }
}

// what is in it is nobody's business
impl std::fmt::Debug for Piece {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "piece {} of {}", self.part + 1, self.of)
    }
}

/// What became of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Went {
    /// It is there, and the next one may come.
    Next,
    /// It was the last one, and all of them are written down.
    Kept,
    /// Nothing is taken, now at least.
    Refused,
}

/// The answer to a piece. `left` are the kinds that were not taken although the others were.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Took {
    pub id: String,
    pub part: u32,
    pub went: Went,
    #[serde(default)]
    pub left: Vec<String>,
}

impl Took {
    /// As the Mac hears it (`FromApp::Took`).
    pub fn line(&self) -> String {
        serde_json::json!({ "type": "took", "id": self.id, "part": self.part, "went": self.went, "left": self.left }).to_string()
    }
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A package on its way to the app.
pub struct Load {
    pieces: Vec<Piece>,
    pub bytes: usize,
    /// The one the app has to answer next, and whether it was sent.
    at: usize,
    is_sent: bool,
}

/// What comes back.
#[derive(Debug, PartialEq)]
pub enum Reply {
    Kept { left: Vec<String> },
    Refused,
    /// The line has ended.
    Gone,
    /// The app says something else meanwhile.
    Other(FromApp),
}

impl Load {
    pub fn new(package: &Package) -> serde_json::Result<Self> {
        let bytes = serde_json::to_vec(package)?;
        let (id, of) = (digest(&bytes), bytes.len().div_ceil(PIECE));
        let pieces = bytes.chunks(PIECE).zip(0..).map(|(chunk, part)| Piece { id: id.clone(), part, of: u32::try_from(of).unwrap_or(u32::MAX), text: STANDARD.encode(chunk) }).collect();
        Ok(Self { pieces, bytes: bytes.len(), at: 0, is_sent: false })
    }

    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// Sends piece after piece until the last was answered or the app says something else. Whoever calls it again goes on where it was, also if he had stopped waiting.
    pub async fn go_on(&mut self, app: &mut Companion) -> Reply {
        while let Some(piece) = self.pieces.get(self.at) {
            if !std::mem::replace(&mut self.is_sent, true) {
                app.send(ToApp::Along(piece.clone()));
            }
            match app.incoming.recv().await {
                None => return Reply::Gone,
                Some(FromApp::Took(took)) if took.id == piece.id && took.part == piece.part => match took.went {
                    Went::Next => (self.at, self.is_sent) = (self.at + 1, false),
                    Went::Kept => return Reply::Kept { left: took.left },
                    Went::Refused => return Reply::Refused,
                },
                // of a load that was given up
                Some(FromApp::Took(_)) => {}
                Some(message) => return Reply::Other(message),
            }
        }
        // it had all of them and did not say that it kept them
        Reply::Refused
    }
}

/// The pieces that have arrived. They are nowhere but in memory until all are there.
#[derive(Default)]
pub struct Gathering {
    coming: Option<(Piece, Vec<u8>)>,
}

pub enum Gathered {
    NotYet,
    Whole(Box<Package>),
    Broken,
}

impl Gathering {
    pub const fn new() -> Self {
        Self { coming: None }
    }

    /// The first piece begins anew, whatever was there. Any other has to be the next one of the same whole.
    pub fn add(&mut self, piece: Piece) -> Gathered {
        let bytes = match self.coming.take() {
            _ if piece.part == 0 => Vec::new(),
            Some((last, bytes)) if last.id == piece.id && last.of == piece.of && last.part + 1 == piece.part => bytes,
            _ => return Gathered::Broken,
        };
        let Some(chunk) = STANDARD.decode(&piece.text).ok().filter(|chunk| chunk.len() <= PIECE && piece.part < piece.of && piece.of <= MOST_PIECES) else { return Gathered::Broken };
        let bytes = [bytes, chunk].concat();
        if piece.part + 1 < piece.of {
            self.coming = Some((Piece { text: String::new(), ..piece }, bytes));
            return Gathered::NotYet;
        }
        if digest(&bytes) != piece.id {
            return Gathered::Broken;
        }
        serde_json::from_slice(&bytes).map_or(Gathered::Broken, |package| Gathered::Whole(Box::new(package)))
    }
}

// On the phone

/// What is new to one side once its facts are those of both. What it had made of a fact that is not believed any more goes, and so does what a new one has
/// overtaken, as `Keeper` does it with every lesson.
#[derive(Default)]
struct Change {
    lost: Traces,
    /// All that was said in what is lost. A page may be called like it.
    texts: Vec<String>,
    news: Vec<Fact>,
}

impl Change {
    fn new(own: &Memory, joined: &Memory, today: Date) -> Self {
        let missing = |of: &Memory, from: &Memory| -> Vec<Fact> {
            let is_there = |fact: &Fact| from.facts.iter().any(|other| fact::is_live(other, today) && other.text == fact.text);
            of.facts.iter().filter(|fact| fact::is_live(fact, today) && !is_there(fact)).cloned().collect()
        };
        Self { lost: fact::lost(own, joined, today), texts: missing(own, joined).into_iter().flat_map(|fact| [fact.text, fact.quote]).collect(), news: missing(joined, own) }
    }

    fn habits(&self, habits: &[Habit]) -> Vec<Habit> {
        self.news.iter().fold(habit::untouched(habits, &self.lost), |habits, new| habit::up_to_date(&habits, new))
    }

    fn maps(&self, maps: &Atlas) -> Atlas {
        keeper::unmarked(maps, &self.lost, &self.texts.iter().map(String::as_str).collect::<Vec<_>>())
    }
}

/// What the phone has of one kind and what was sent. `None` if one of them cannot be read: then the phone keeps what it has.
fn both<S, T: DeserializeOwned>(shelf: Result<S, StoreError>, sent: &Value) -> Option<(S, T)> {
    // the reason is not told, because it quotes what stood there
    shelf.ok().zip(T::deserialize(sent).ok())
}

/// Joins what a Mac has sent with what lies in this folder now, and tells which kinds were left out because they cannot be read. After an error, or if the app
/// ends in the middle, the same once more leads to the same end: what depends on the facts is written before them, and that it was taken at the very last.
pub fn take_in(folder: &Path, seal: &Seal, package: &Package, today: Date) -> Result<Vec<String>, StoreError> {
    let (mut taken, ink) = (Taken::at(folder, seal)?, seal.ink());
    let last = |kind: &str| taken.of(&package.origin, kind);
    let (had_habits, had_facts, had_maps) = (last(HABITS), last(FACTS), last(MAPS));
    let mut kept: BTreeMap<String, Prints> = BTreeMap::new();

    let facts = both::<_, Memory>(Facts::load_from(folder, seal), &package.facts);
    let joined = facts.as_ref().map(|(own, sent)| along::facts(own.now(), sent, &Before { ink, prints: &had_facts }, today));
    let (here, there) = match facts.as_ref().zip(joined.as_ref()) {
        Some(((own, sent), joined)) => (Change::new(own.now(), joined, today), Change::new(sent, joined, today)),
        None => Default::default(),
    };
    if let Some((mut own, sent)) = both::<_, Vec<Habit>>(Habits::load_from(folder, seal), &package.habits) {
        own.take_over(along::habits(&here.habits(own.all()), &there.habits(&sent), &Before { ink, prints: &had_habits }))?;
        kept.insert(HABITS.into(), ink.of_habits(&sent));
    }
    if let Some((mut own, sent)) = both::<_, Atlas>(Maps::load_from(folder, seal), &package.maps) {
        own.forget_if_changed(along::maps(&here.maps(own.now()), &there.maps(&sent), &Before { ink, prints: &had_maps }))?;
        kept.insert(MAPS.into(), ink.of_maps(&sent));
    }
    if let Some(((mut own, sent), joined)) = facts.zip(joined) {
        own.change(joined)?;
        kept.insert(FACTS.into(), ink.of_facts(&sent, today));
    }
    let left = [HABITS, FACTS, MAPS].into_iter().filter(|kind| !kept.contains_key(*kind)).map(str::to_owned).collect();
    taken.keep(&package.origin, kept)?;
    Ok(left)
}

#[cfg(test)]
mod tests;
