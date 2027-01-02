//! The owner wants the phone to work without this Mac. Before it stays out it hands over what it has learned (`crate::along`). And whenever he forgets something here after
//! that, both are joined again beside the work, so that it goes from the phone as well.

use std::time::Duration;

use tokio::time::Instant;
use tracing::{info, warn};

use super::{ServeError, Service, now};
use crate::along::{Answer, Load, Reply, Took};
use crate::companion::{Companion, FromApp, ToApp};
use crate::language::{Both, both};
use crate::store::StoreError;

/// He waits for this Mac to be gone, and until then the phone does nothing by itself.
const TIME_TO_HAND_OVER: Duration = Duration::from_secs(20);
/// After so many lines that ended in the middle of it, it may be the taking that ends the app. Without a last word it would never be alone.
const MOST_BREAKS: u32 = 2;
/// Whoever forgets one thing often forgets another. They are joined together once he is done.
const QUIET: Duration = Duration::from_secs(4);
/// What the app is told of a request that this Mac had and never began.
const NOT_BEGUN: Both = both("Mac'in telefondan çıktı, bunu yapmadı. Yeniden söyle.", "Your Mac has left the phone and didn't do this. Tell me again.");

/// How it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Farewell {
    /// The last word was said, or nobody is there to hear one.
    Said,
    /// The line ended before it. The phone does not know yet that this Mac is out of it.
    Unheard,
    /// He wants this Mac again.
    Wanted,
}

/// How far the phone is with letting go of everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LettingGo {
    /// Nothing of the kind is owed.
    Done,
    Awaited,
    /// It could not.
    Failed,
}

/// What this Mac has to do itself while it takes its leave.
trait Leaving {
    fn letting_go(&self) -> LettingGo;
    /// All that is known now. `None` if it cannot be packed.
    fn pack(&mut self) -> Option<Load>;
    /// Does what the app says meanwhile. Returns whether he still wants no Mac.
    fn hear(&mut self, message: FromApp, app: &Companion) -> Result<bool, ServeError>;
    /// The phone has all of it.
    fn joined(&mut self) -> Result<(), StoreError>;
    /// Tells of the requests that will not be done here any more.
    fn turn_away(&mut self, app: &Companion);
}

/// The last word to the app before this Mac stays out, and before it what was learned. Only after that word the app is sure that nobody else presses. Whatever else goes wrong
/// with the handing over, this Mac leaves; the next time it leaves it tries again.
async fn farewell(mac: &mut impl Leaving, app: &mut Companion, breaks: &mut u32) -> Result<Farewell, ServeError> {
    let started = Instant::now();
    let mut load: Option<Load> = None;
    // an app from before does not know what could be missing
    let is_left_behind = app.takes_along && loop {
        if *breaks >= MOST_BREAKS {
            break true;
        }
        if load.is_none() {
            // what he wants forgotten altogether goes first, and with it what was handed over before
            match mac.letting_go() {
                LettingGo::Done => load = mac.pack(),
                LettingGo::Awaited => {}
                LettingGo::Failed => break true,
            }
            if load.is_none() && mac.letting_go() == LettingGo::Done {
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
                    return Ok(Farewell::Wanted);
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
    // a line that ended is no farewell
    if app.is_gone() {
        return Ok(Farewell::Unheard);
    }
    mac.turn_away(app);
    app.send(ToApp::Leaving { is_left_behind });
    Ok(Farewell::Said)
}

/// Of all that waits only a request has somebody who waits for it.
fn turn_away(waiting: &mut dyn Iterator<Item = FromApp>, app: &Companion) {
    for message in waiting {
        if let FromApp::Task { id, .. } = message {
            info!("a request is not done here any more");
            app.send_about(&id, ToApp::Failed { text: NOT_BEGUN.into() });
        }
    }
}

impl Leaving for Service {
    fn letting_go(&self) -> LettingGo {
        match self.keeper.copies.owes_everything() {
            false => LettingGo::Done,
            true if self.is_letting_go => LettingGo::Awaited,
            true => LettingGo::Failed,
        }
    }

    fn pack(&mut self) -> Option<Load> {
        self.keeper.pack(&self.habits, now().date()).inspect_err(|error| warn!(%error, "what was learned is not handed over")).ok()
    }

    fn hear(&mut self, message: FromApp, app: &Companion) -> Result<bool, ServeError> {
        if let Some(message) = self.heed(message, &mut None, Some(app))? {
            // about the screen or a request, for this Mac if he wants it again before it is gone
            self.put_off.push_back(message);
        }
        Ok(self.choices.now().works_alone)
    }

    fn joined(&mut self) -> Result<(), StoreError> {
        self.keeper.copies.joined()
    }

    fn turn_away(&mut self, app: &Companion) {
        turn_away(&mut self.put_off.drain(..), app);
    }
}

/// What is on its way to the phone beside the work, on this line.
#[derive(Default)]
pub(super) struct Joining {
    /// With how often something had been forgotten when it was packed.
    load: Option<(u64, Load)>,
    /// Since when nothing more was forgotten.
    quiet: Option<(u64, Instant)>,
    /// The phone did not take it. It is asked again on the next line.
    is_refused: bool,
}

/// What to do next for a joining beside the work.
#[derive(Debug, PartialEq)]
enum Step {
    Wait,
    Pack,
    /// What was packed still has what was forgotten since.
    Drop,
}

impl Joining {
    fn step(&mut self, forgotten: u64, now: Instant) -> Step {
        if self.load.as_ref().is_some_and(|(then, _)| *then != forgotten) {
            return Step::Drop;
        }
        let since = match self.quiet {
            Some((then, since)) if then == forgotten => since,
            _ => {
                self.is_refused = false;
                self.quiet.insert((forgotten, now)).1
            }
        };
        if self.load.is_none() && !self.is_refused && now - since >= QUIET { Step::Pack } else { Step::Wait }
    }
}

impl Service {
    /// `farewell`, after what is still to be done.
    pub(super) async fn take_leave(&mut self, app: Option<&mut Companion>) -> Result<Farewell, ServeError> {
        self.joining = Joining::default();
        self.put_off.extend(self.beside.empties_the_line().into_iter().map(FromApp::from));
        let Some(app) = app else { return Ok(Farewell::Said) };
        // what the phone answered or he wanted while something was being done, and only then what he has forgotten since: an old answer is none to that
        for message in std::mem::take(&mut self.put_off) {
            if let Some(message) = self.heed(message, &mut None, Some(app))? {
                self.put_off.push_back(message);
            }
        }
        for correction in std::mem::take(&mut self.keeper.postponed) {
            self.correct(&correction, &mut None, Some(app))?;
        }
        if !self.choices.now().works_alone {
            return Ok(Farewell::Wanted);
        }
        let mut breaks = self.breaks;
        let end = farewell(self, app, &mut breaks).await?;
        if end != Farewell::Wanted {
            self.breaks = breaks;
            // nothing of it is carried out days later
            self.put_off.clear();
        }
        if end == Farewell::Said {
            self.keeper.copies.said_farewell()?;
        }
        Ok(end)
    }

    /// Has the phone let go of everything if he wants that, once on each line.
    pub(super) fn have_it_let_go(&mut self, app: &Companion) {
        if app.takes_along && self.keeper.copies.owes_everything() && !std::mem::replace(&mut self.is_letting_go, true) {
            app.send(ToApp::LetGo);
        }
    }

    /// Until it has, it is owed: on the next line, and after this Mac was started anew.
    pub(super) fn has_let_go(&mut self, is_done: bool) -> Result<(), StoreError> {
        self.is_letting_go = false;
        info!(is_done, "the phone lets go of everything");
        if is_done { self.keeper.copies.let_go() } else { Ok(()) }
    }

    /// Call now and then while nobody wants anything. Something was forgotten here, so what is known now is joined once more with what the phone has. The first piece goes from
    /// here, and the others whenever the last one was answered.
    pub(super) fn join_beside(&mut self, app: Option<&Companion>) -> Result<(), ServeError> {
        let Some(app) = app.filter(|app| app.takes_along) else { return Ok(()) };
        if !self.keeper.copies.owes_joining() || self.keeper.copies.owes_everything() {
            return Ok(());
        }
        let forgotten = self.keeper.copies.forgotten();
        match self.joining.step(forgotten, Instant::now()) {
            Step::Wait => {}
            Step::Drop => self.joining.load = None,
            Step::Pack => {
                let Some(mut load) = self.pack() else {
                    self.joining.is_refused = true;
                    return Ok(());
                };
                if let Some(piece) = load.to_send() {
                    app.send(ToApp::Along(piece));
                }
                self.joining.load = Some((forgotten, load));
            }
        }
        Ok(())
    }

    pub(super) fn go_on_joining(&mut self, took: Took, app: Option<&Companion>) -> Result<(), StoreError> {
        let forgotten = self.keeper.copies.forgotten();
        let Some((_, load)) = self.joining.load.as_mut().filter(|(then, _)| *then == forgotten) else { return Ok(()) };
        match load.answered(took) {
            Answer::GoOn => {
                if let Some((app, piece)) = app.zip(load.to_send()) {
                    app.send(ToApp::Along(piece));
                }
            }
            Answer::Kept { left } => {
                info!(pieces = load.pieces().len(), bytes = load.bytes, ?left, "what was forgotten is gone from the phone");
                self.joining.load = None;
                if left.is_empty() {
                    self.keeper.copies.joined()?;
                } else {
                    self.joining.is_refused = true;
                }
            }
            Answer::Refused => {
                warn!("the phone did not take what is known now, and may still have what was forgotten");
                (self.joining.load, self.joining.is_refused) = (None, true);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};

    use super::*;
    use crate::along::{Package, Went, has_let_go};
    use crate::core::atlas::Atlas;
    use crate::core::fact::Memory;
    use crate::core::habit::Habit;
    use crate::core::page::Correction;

    /// A Mac that knows so many things.
    struct Mac {
        things: usize,
        letting_go: LettingGo,
        packed: Vec<usize>,
        is_joined: bool,
        /// Requests that wait for the end of another.
        waiting: Vec<FromApp>,
    }

    impl Leaving for Mac {
        fn letting_go(&self) -> LettingGo {
            self.letting_go
        }

        fn pack(&mut self) -> Option<Load> {
            self.packed.push(self.things);
            let habits: Vec<Habit> = (0..self.things).map(|number| Habit::new(&format!("{number}. listeyi göster"), vec!["look ".repeat(2000)], jiff::civil::DateTime::default())).collect();
            Load::new(&Package::new("a".into(), jiff::civil::Date::default(), &habits, &Memory::default(), &[], &Atlas::default()).ok()?).ok()
        }

        fn hear(&mut self, message: FromApp, app: &Companion) -> Result<bool, ServeError> {
            match message {
                FromApp::HasLetGo { is_done } => self.letting_go = if is_done { LettingGo::Done } else { LettingGo::Failed },
                FromApp::Memory { correction: Correction::ForgetEverything } => {
                    (self.things, self.letting_go) = (0, LettingGo::Awaited);
                    app.send(ToApp::LetGo);
                }
                FromApp::Memory { .. } => self.things -= 1,
                FromApp::Settings { settings } => return Ok(settings.works_alone),
                _ => {}
            }
            Ok(true)
        }

        fn joined(&mut self) -> Result<(), StoreError> {
            self.is_joined = true;
            Ok(())
        }

        fn turn_away(&mut self, app: &Companion) {
            turn_away(&mut self.waiting.drain(..), app);
        }
    }

    fn mac(letting_go: LettingGo) -> Mac {
        Mac { things: 5, letting_go, packed: Vec::new(), is_joined: false, waiting: Vec::new() }
    }

    const FORGET: &str = r#"{"type":"memory","correction":{"do":"forget","id":"habit:x"}}"#;

    fn settings(works_alone: bool) -> String {
        format!(r#"{{"type":"settings","settings":{{"mode":"smart","until":null,"works_alone":{works_alone}}}}}"#)
    }

    /// An app that takes every piece.
    fn takes(line: &Value) -> Option<String> {
        if line["type"] == "let_go" {
            return Some(has_let_go(true));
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

    /// How it ended, and what the app has heard.
    async fn leave(mac: &mut Mac, breaks: &mut u32, first: Vec<String>, answer: impl Fn(usize, &Value) -> Option<Vec<String>>) -> (Farewell, Vec<String>) {
        let (own, theirs) = tokio::io::duplex(1 << 20);
        let mut line = Companion::for_a_test(own);
        tokio::join!(async {
            let end = farewell(mac, &mut line, breaks).await.expect("no error");
            drop(line);
            end
        }, app(theirs, first, answer))
    }

    fn takes_all(_: usize, line: &Value) -> Option<Vec<String>> {
        Some(takes(line).into_iter().collect())
    }

    const BEHIND: &str = "leaving, behind: true";
    const WHOLE: &str = "leaving, behind: false";

    #[tokio::test(start_paused = true)]
    async fn nothing_is_handed_over_before_the_phone_has_let_go_of_everything() {
        let (mut mac, mut breaks) = (mac(LettingGo::Awaited), 1);
        let (end, heard) = leave(&mut mac, &mut breaks, vec![has_let_go(true)], takes_all).await;
        assert_eq!((end, mac.is_joined, breaks), (Farewell::Said, true, 0));
        assert_eq!((heard.first().map(String::as_str), heard.last().map(String::as_str)), (Some("piece 0"), Some(WHOLE)));
    }

    #[tokio::test(start_paused = true)]
    async fn a_phone_that_could_not_let_go_of_everything_gets_nothing_that_would_settle_it() {
        for (letting_go, first, waited) in [(LettingGo::Awaited, vec![has_let_go(false)], Duration::ZERO), (LettingGo::Failed, Vec::new(), Duration::ZERO), (LettingGo::Awaited, Vec::new(), TIME_TO_HAND_OVER)] {
            let mut mac = mac(letting_go);
            let started = Instant::now();
            assert_eq!(leave(&mut mac, &mut 0, first, |_, _| Some(Vec::new())).await, (Farewell::Said, vec![BEHIND.to_owned()]));
            assert_eq!((started.elapsed(), mac.packed.len(), mac.is_joined), (waited, 0, false));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn what_he_forgets_in_the_middle_does_not_go_along() {
        let mut one = mac(LettingGo::Done);
        // instead of an answer to the second piece
        let (end, heard) = leave(&mut one, &mut 0, Vec::new(), |count, line| if count == 2 { Some(vec![FORGET.to_owned()]) } else { takes_all(count, line) }).await;
        assert!(end == Farewell::Said && one.is_joined);
        assert_eq!(one.packed, [5, 4]);
        assert_eq!(heard[..3], ["piece 0", "piece 1", "piece 0"]);
        assert_eq!(heard.last().map(String::as_str), Some(WHOLE));
        // or everything
        let mut all = mac(LettingGo::Done);
        let (end, heard) = leave(&mut all, &mut 0, Vec::new(), |count, line| if count == 2 { Some(vec![r#"{"type":"memory","correction":{"do":"forget_everything"}}"#.to_owned()]) } else { takes_all(count, line) }).await;
        assert!(end == Farewell::Said && all.is_joined);
        assert_eq!((all.packed, heard), (vec![5, 0], ["piece 0", "piece 1", "let_go", "piece 0", WHOLE].map(str::to_owned).to_vec()));
    }

    #[tokio::test(start_paused = true)]
    async fn he_wants_the_mac_again_in_the_middle() {
        let mut mac = mac(LettingGo::Done);
        mac.waiting.push(FromApp::Listening);
        // another word about the settings does not keep it
        let (end, heard) = leave(&mut mac, &mut 0, vec![settings(true)], |count, line| if count == 2 { Some(vec![settings(false)]) } else { takes_all(count, line) }).await;
        assert_eq!((end, mac.is_joined, heard), (Farewell::Wanted, false, vec!["piece 0".to_owned(), "piece 1".into()]));
        assert_eq!(mac.waiting.len(), 1, "it is for this Mac again");
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_that_ends_is_no_farewell_and_after_two_of_them_the_last_word_comes_first() {
        let (mut mac, mut breaks) = (mac(LettingGo::Done), 0);
        for count in 1..=2 {
            assert_eq!(leave(&mut mac, &mut breaks, Vec::new(), |count, line| takes_all(count, line).filter(|_| count < 2)).await.0, Farewell::Unheard);
            assert_eq!(breaks, count);
        }
        assert_eq!(leave(&mut mac, &mut breaks, Vec::new(), takes_all).await, (Farewell::Said, vec![BEHIND.to_owned()]));
        assert!(!mac.is_joined);
    }

    #[tokio::test(start_paused = true)]
    async fn after_twenty_seconds_it_leaves_whatever_the_app_says() {
        let mut mac = mac(LettingGo::Done);
        let started = Instant::now();
        // it goes on talking, and never of the second piece
        let (end, heard) = leave(&mut mac, &mut 0, Vec::new(), |count, line| if count == 1 { takes_all(count, line) } else { Some(vec![settings(true)]) }).await;
        assert_eq!((end, mac.is_joined, started.elapsed()), (Farewell::Said, false, TIME_TO_HAND_OVER));
        assert_eq!(heard, ["piece 0", "piece 1", BEHIND]);
    }

    #[tokio::test(start_paused = true)]
    async fn he_is_told_if_a_part_did_not_come_along_or_nothing() {
        for (went, left) in [(Went::Kept, vec!["facts".to_owned()]), (Went::Refused, Vec::new())] {
            let mut mac = mac(LettingGo::Done);
            let (end, heard) = leave(&mut mac, &mut 0, Vec::new(), |_, line| {
                let id = line["id"].as_str().map(str::to_owned);
                Some(id.map(|id| Took { id, part: 0, went, left: left.clone() }.line()).into_iter().collect())
            }).await;
            assert_eq!((end, mac.is_joined, heard), (Farewell::Said, false, vec!["piece 0".to_owned(), BEHIND.into()]));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_that_still_waits_is_told_as_not_done_and_never_done_later() {
        let mut mac = mac(LettingGo::Done);
        mac.things = 1;
        mac.waiting = vec![FromApp::Listening, FromApp::Task { chat: None, before: Vec::new(), id: "b2".into(), text: "alarm kur".into(), is_called: true, by_phrase: false, waited_ms: 0, attachment: None }];
        assert_eq!(leave(&mut mac, &mut 0, Vec::new(), takes_all).await, (Farewell::Said, ["piece 0", "failed", WHOLE].map(str::to_owned).to_vec()));
        assert!(mac.waiting.is_empty());
    }

    #[test]
    fn what_he_forgets_one_after_the_other_is_joined_once() {
        let (mut joining, start) = (Joining::default(), Instant::now());
        let after = |seconds: u64| start + Duration::from_secs(seconds);
        // three things within six seconds
        let steps = [(1, 0), (2, 3), (3, 6), (3, 9), (3, 10)].map(|(forgotten, seconds)| joining.step(forgotten, after(seconds)));
        assert_eq!(steps, [Step::Wait, Step::Wait, Step::Wait, Step::Wait, Step::Pack]);
        let load = |joining: &mut Joining, forgotten: u64| joining.load = Some((forgotten, mac(LettingGo::Done).pack().expect("packed")));
        load(&mut joining, 3);
        assert_eq!(joining.step(3, after(60)), Step::Wait, "it is on its way");
        // and one more meanwhile
        assert_eq!(joining.step(4, after(61)), Step::Drop);
        joining.load = None;
        assert_eq!([joining.step(4, after(62)), joining.step(4, after(66))], [Step::Wait, Step::Pack]);
        // refused: not again before something else is forgotten
        joining.is_refused = true;
        assert_eq!([joining.step(4, after(90)), joining.step(5, after(91)), joining.step(5, after(95))], [Step::Wait, Step::Wait, Step::Pack]);
    }
}
