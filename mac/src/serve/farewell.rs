//! The owner wants the phone to work without this Mac. Before it stays out it hands over what it has learned (`crate::along`). And if he forgets something here after that,
//! the phone lets go of it as well.

use std::time::Duration;

use tokio::time::Instant;
use tracing::{info, warn};

use super::{ServeError, Service};
use crate::along::{Load, Reply};
use crate::companion::{Companion, FromApp, ToApp};
use crate::store::{LetGo, StoreError};

/// He waits for this Mac to be gone, and until then the phone does nothing by itself.
const TIME_TO_HAND_OVER: Duration = Duration::from_secs(20);
/// After so many lines that ended in the middle of it, it may be the taking that ends the app. Without a last word it would never be alone.
const MOST_BREAKS: u32 = 2;

/// What this Mac has to do itself while it takes its leave.
trait Leaving {
    /// Whether the phone has yet to answer that it has let go of something.
    fn is_owed_an_answer(&self) -> bool;
    /// All that is known now. `None` if it cannot be packed.
    fn pack(&mut self) -> Option<Load>;
    /// Does what the app says meanwhile. Returns whether he still wants no Mac.
    fn hear(&mut self, message: FromApp, app: &Companion) -> Result<bool, ServeError>;
    /// The phone has all of it.
    fn joined(&mut self) -> Result<(), StoreError>;
}

/// The last word to the app before this Mac stays out, and before it what was learned. Only after that word the app is sure that nobody else presses. Whatever goes wrong with
/// the handing over, this Mac leaves; the next time it leaves it tries again. Returns whether it stays out: he may want it back meanwhile.
async fn farewell(mac: &mut impl Leaving, app: &mut Companion, breaks: &mut u32) -> Result<bool, ServeError> {
    let started = Instant::now();
    let mut load: Option<Load> = None;
    // an app from before does not know what could be missing
    let is_left_behind = app.takes_along && loop {
        if *breaks >= MOST_BREAKS {
            break true;
        }
        // first the phone lets go of what was forgotten, or that would be taken for his wish on one of the sides
        if load.is_none() && !mac.is_owed_an_answer() {
            load = mac.pack();
            if load.is_none() {
                break true;
            }
        }
        let next = async {
            match &mut load {
                Some(load) => load.go_on(app).await,
                None => app.incoming.recv().await.map_or(Reply::Gone, Reply::Other),
            }
        };
        let reply = tokio::time::timeout_at(started + TIME_TO_HAND_OVER, next).await;
        let (pieces, bytes) = load.as_ref().map_or((0, 0), |load| (load.pieces().len(), load.bytes));
        let ms = started.elapsed().as_millis();
        match reply {
            Ok(Reply::Other(message)) => {
                // what he has just forgotten must not go along
                if matches!(message, FromApp::Memory { .. }) {
                    load = None;
                }
                if !mac.hear(message, app)? {
                    return Ok(false);
                }
            }
            Ok(Reply::Kept { left }) => {
                *breaks = 0;
                info!(pieces, bytes, ms, ?left, "the phone has what was learned");
                if left.is_empty() {
                    mac.joined()?;
                }
                break !left.is_empty();
            }
            Ok(Reply::Gone) => {
                *breaks += 1;
                warn!(pieces, bytes, ms, "the line ended before the phone had what was learned");
                break true;
            }
            Ok(Reply::Refused) => {
                warn!(pieces, bytes, ms, "the phone did not take what was learned");
                break true;
            }
            Err(_) => {
                warn!(pieces, bytes, ms, "the phone did not take what was learned in time");
                break true;
            }
        }
    };
    app.send(ToApp::Leaving { is_left_behind });
    Ok(true)
}

impl Leaving for Service {
    fn is_owed_an_answer(&self) -> bool {
        self.awaited != LetGo::Nothing
    }

    fn pack(&mut self) -> Option<Load> {
        self.keeper.pack(&self.habits).inspect_err(|error| warn!(%error, "what was learned is not handed over")).ok()
    }

    fn hear(&mut self, message: FromApp, app: &Companion) -> Result<bool, ServeError> {
        if let Some(message) = self.heed(message, &mut None, Some(app))? {
            // about the screen or a request, for whoever is there then
            self.put_off.push_back(message);
        }
        Ok(self.choices.now().works_alone)
    }

    fn joined(&mut self) -> Result<(), StoreError> {
        self.keeper.copies.joined()
    }
}

impl Service {
    /// `farewell`, after what is still to be done. Returns whether this Mac stays out.
    pub(super) async fn take_leave(&mut self, app: Option<&mut Companion>) -> Result<bool, ServeError> {
        let Some(app) = app else { return Ok(true) };
        // what he has forgotten while something was being done must not go along, nor wait here until he wants this Mac again
        for correction in std::mem::take(&mut self.keeper.postponed) {
            self.correct(&correction, &mut None, Some(app))?;
        }
        // the phone may have answered while something was being done
        for message in std::mem::take(&mut self.put_off) {
            match message {
                FromApp::HasLetGo { what, is_done } => self.has_let_go(what, is_done)?,
                message => self.put_off.push_back(message),
            }
        }
        let (put_off, mut breaks) = (self.put_off.len(), self.breaks);
        let stays_out = farewell(self, app, &mut breaks).await?;
        if stays_out {
            self.breaks = breaks;
            // nobody is there for what he said while this Mac was leaving
            self.put_off.truncate(put_off);
        }
        Ok(stays_out)
    }

    /// Has the phone let go of what was forgotten here, once on each line.
    pub(super) fn have_it_let_go(&mut self, app: &Companion) {
        let owed = self.keeper.copies.owed();
        if app.takes_along && owed > self.awaited {
            app.send(ToApp::LetGo { what: owed });
            self.awaited = owed;
        }
    }

    /// Until it has, it is owed: on the next line, and after this Mac was started anew.
    pub(super) fn has_let_go(&mut self, what: LetGo, is_done: bool) -> Result<(), StoreError> {
        if what == self.awaited {
            self.awaited = LetGo::Nothing;
        }
        info!(?what, is_done, "the phone lets go of what was forgotten here");
        if is_done { self.keeper.copies.let_go(what) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};

    use super::*;
    use crate::along::{Package, Took, Went, has_let_go};
    use crate::core::atlas::Atlas;
    use crate::core::fact::Memory;
    use crate::core::habit::Habit;

    /// A Mac that knows so many things.
    struct Mac {
        things: usize,
        is_owed: bool,
        packed: Vec<usize>,
        is_joined: bool,
    }

    impl Leaving for Mac {
        fn is_owed_an_answer(&self) -> bool {
            self.is_owed
        }

        fn pack(&mut self) -> Option<Load> {
            self.packed.push(self.things);
            let habits: Vec<Habit> = (0..self.things).map(|number| Habit::new(&format!("{number}. listeyi göster"), vec!["look ".repeat(2000)], jiff::civil::DateTime::default())).collect();
            Load::new(&Package::new("a".into(), &habits, &Memory::default(), &[], &Atlas::default()).ok()?).ok()
        }

        fn hear(&mut self, message: FromApp, app: &Companion) -> Result<bool, ServeError> {
            match message {
                FromApp::HasLetGo { .. } => self.is_owed = false,
                FromApp::Memory { .. } => {
                    (self.things, self.is_owed) = (self.things - 1, true);
                    app.send(ToApp::LetGo { what: LetGo::WhatCameAlong });
                }
                FromApp::Settings { settings } => return Ok(settings.works_alone),
                _ => {}
            }
            Ok(true)
        }

        fn joined(&mut self) -> Result<(), StoreError> {
            self.is_joined = true;
            Ok(())
        }
    }

    fn mac(is_owed: bool) -> Mac {
        Mac { things: 5, is_owed, packed: Vec::new(), is_joined: false }
    }

    const FORGET: &str = r#"{"type":"memory","correction":{"do":"forget","id":"habit:x"}}"#;

    fn settings(works_alone: bool) -> String {
        format!(r#"{{"type":"settings","settings":{{"mode":"smart","until":null,"works_alone":{works_alone}}}}}"#)
    }

    /// An app that takes every piece.
    fn takes(line: &Value) -> Option<String> {
        if line["type"] == "let_go" {
            return Some(has_let_go(LetGo::WhatCameAlong, true));
        }
        let (part, of) = (line["part"].as_u64()?, line["of"].as_u64()?);
        Some(Took { id: line["id"].as_str()?.into(), part: u32::try_from(part).ok()?, went: if part + 1 == of { Went::Kept } else { Went::Next }, left: Vec::new() }.line())
    }

    /// The app at the other end: what it says at first, and to each line, until it hangs up. All that it heard, in one word each.
    async fn app(stream: DuplexStream, first: Vec<String>, answer: impl Fn(usize, &Value) -> Option<Vec<String>>) -> Vec<String> {
        let (reader, mut writer) = tokio::io::split(stream);
        let (mut lines, mut heard) = (BufReader::new(reader).lines(), Vec::new());
        for line in first {
            writer.write_all(format!("{line}\n").as_bytes()).await.expect("said");
        }
        while let Ok(Some(line)) = lines.next_line().await {
            let line: Value = serde_json::from_str(&line).expect("json");
            heard.push(match line["type"].as_str() {
                Some("along") => format!("piece {}", line["part"]),
                Some("leaving") => format!("leaving, behind: {}", line["is_left_behind"] == true),
                other => other.unwrap_or_default().to_owned(),
            });
            let Some(answers) = answer(heard.len(), &line).filter(|_| line["type"] != "leaving") else { break };
            for line in answers {
                writer.write_all(format!("{line}\n").as_bytes()).await.expect("said");
            }
        }
        heard
    }

    /// Whether the Mac stays out, and what the app has heard.
    async fn leave(mac: &mut Mac, breaks: &mut u32, first: Vec<String>, answer: impl Fn(usize, &Value) -> Option<Vec<String>>) -> (bool, Vec<String>) {
        let (own, theirs) = tokio::io::duplex(1 << 20);
        let mut line = Companion::for_a_test(own);
        tokio::join!(async {
            let stays_out = farewell(mac, &mut line, breaks).await.expect("no error");
            drop(line);
            stays_out
        }, app(theirs, first, answer))
    }

    #[tokio::test(start_paused = true)]
    async fn the_pieces_wait_until_the_phone_has_let_go() {
        for is_done in [true, false] {
            let (mut mac, mut breaks) = (mac(true), 1);
            // whether it could or not, there is an answer. If not the joining takes away what was forgotten
            let (stays_out, heard) = leave(&mut mac, &mut breaks, vec![has_let_go(LetGo::WhatCameAlong, is_done)], |_, line| Some(takes(line).into_iter().collect())).await;
            assert_eq!((stays_out, mac.is_joined, breaks), (true, true, 0));
            assert_eq!((heard.first().map(String::as_str), heard.last().map(String::as_str)), (Some("piece 0"), Some("leaving, behind: false")));
        }
        // nobody answers: nothing is sent that could be joined with what has to go
        let mut mac = mac(true);
        let started = Instant::now();
        assert_eq!(leave(&mut mac, &mut 0, Vec::new(), |_, _| Some(Vec::new())).await, (true, vec!["leaving, behind: true".to_owned()]));
        assert_eq!((started.elapsed(), mac.packed.len()), (TIME_TO_HAND_OVER, 0));
    }

    #[tokio::test(start_paused = true)]
    async fn what_he_forgets_in_the_middle_does_not_go_along() {
        let mut mac = mac(false);
        // instead of an answer to the second piece
        let (stays_out, heard) = leave(&mut mac, &mut 0, Vec::new(), |count, line| Some(if count == 2 { vec![FORGET.to_owned()] } else { takes(line).into_iter().collect() })).await;
        assert!(stays_out && mac.is_joined);
        assert_eq!(mac.packed, [5, 4]);
        assert_eq!(heard[..4], ["piece 0", "piece 1", "let_go", "piece 0"]);
        assert_eq!(heard.last().map(String::as_str), Some("leaving, behind: false"));
    }

    #[tokio::test(start_paused = true)]
    async fn he_wants_the_mac_again_in_the_middle() {
        let mut mac = mac(false);
        // another word about the settings does not keep it
        let (stays_out, heard) = leave(&mut mac, &mut 0, vec![settings(true)], |count, line| Some(if count == 2 { vec![settings(false)] } else { takes(line).into_iter().collect() })).await;
        assert_eq!((stays_out, mac.is_joined, heard), (false, false, vec!["piece 0".to_owned(), "piece 1".into()]));
    }

    #[tokio::test(start_paused = true)]
    async fn after_two_lines_that_ended_it_leaves_without() {
        let (mut mac, mut breaks) = (mac(false), 0);
        for count in 1..=2 {
            assert!(leave(&mut mac, &mut breaks, Vec::new(), |count, line| (count < 2).then(|| takes(line).into_iter().collect())).await.0);
            assert_eq!(breaks, count);
        }
        assert_eq!(leave(&mut mac, &mut breaks, Vec::new(), |_, line| Some(takes(line).into_iter().collect())).await, (true, vec!["leaving, behind: true".to_owned()]));
        assert!(!mac.is_joined);
    }

    #[tokio::test(start_paused = true)]
    async fn after_twenty_seconds_it_leaves_whatever_the_app_says() {
        let mut mac = mac(false);
        let started = Instant::now();
        // it goes on talking, and never of the second piece
        let (stays_out, heard) = leave(&mut mac, &mut 0, Vec::new(), |count, line| Some(if count == 1 { takes(line).into_iter().collect() } else { vec![settings(true)] })).await;
        assert_eq!((stays_out, mac.is_joined, started.elapsed()), (true, false, TIME_TO_HAND_OVER));
        assert_eq!(heard, ["piece 0", "piece 1", "leaving, behind: true"]);
    }

    #[tokio::test(start_paused = true)]
    async fn he_is_told_if_a_part_did_not_come_along_or_nothing() {
        for (went, left) in [(Went::Kept, vec!["facts".to_owned()]), (Went::Refused, Vec::new())] {
            let mut mac = mac(false);
            let (stays_out, heard) = leave(&mut mac, &mut 0, Vec::new(), |_, line| {
                let id = line["id"].as_str().map(str::to_owned);
                Some(id.map(|id| Took { id, part: 0, went, left: left.clone() }.line()).into_iter().collect())
            }).await;
            assert_eq!((stays_out, mac.is_joined, heard), (true, false, vec!["piece 0".to_owned(), "leaving, behind: true".into()]));
        }
    }
}
