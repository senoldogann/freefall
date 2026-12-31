//! What the agent has done without looking for it on the screen.

use tokio::time::Instant;

use super::{Agent, Moving, Next, Stop, refuse};
use crate::abilities::{self, Deed, Told, Tools, Trouble, Work};
use crate::core::atlas::Step;
use crate::core::ledger::State;
use crate::core::prompt;
use crate::core::screen::Screen;
use crate::ports::{Device, Mind};

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Has it done, if the owner agrees where he has to.
    pub(super) async fn perform(&mut self, deed: Deed) -> Result<Next, Stop> {
        self.may_change()?;
        // before he is asked, or he would agree to something that is not done
        if let Work::Uninstall(name) = &deed.work {
            abilities::apps::removable(name, &self.catalog).map(drop).or_else(refuse)?;
        }
        let risk = deed.risk.as_ref().map(|(risk, _)| *risk);
        if let Some((risk, what)) = &deed.risk {
            // iOS does not ask "really?" after a deed, so the next one is a new one and no answer to that
            self.remember(None);
            self.consent(Some(*risk), what, None).await?;
        }
        self.remember(risk);
        let mut tools = Tools { catalog: &self.catalog, layouts: self.task.layouts };
        let told = abilities::carry_out(&deed.work, self.phone, &mut tools).await;
        if deed.work.moves_the_screen() {
            self.panel = deed.work.panel();
            self.steps.push(Step::Turned);
            self.turn_away();
        }
        let told = match told {
            Ok(told) => told,
            // it may have been done all the same, and is not done again before somebody has looked
            Err(Trouble::Phone(error)) => {
                self.settle(risk, State::Unknown)?;
                return Err(error.into());
            }
            Err(Trouble::Store(error)) => return Err(error.into()),
            Err(Trouble::Refused(why)) => {
                self.settle(risk, State::Absent)?;
                return refuse(why);
            }
        };
        self.settle(risk, State::Pressed)?;
        let text = match told {
            Told::AsWritten => deed.done,
            Told::Owner(text) => text,
            Told::Model(text) => return Ok(Next::Read(prompt::disarm(&text))),
        };
        if text.is_empty() {
            return Ok(Next::Line);
        }
        self.told.push(text.clone());
        Ok(Next::Said { text, is_question: false })
    }

    /// Something else is on the screen now, and nobody has seen it yet.
    fn turn_away(&mut self) {
        let blank = Screen { frame: self.now.frame, ..Screen::default() };
        self.moving = Some(Moving { from: std::mem::replace(&mut self.now, blank), since: Instant::now(), awaited: None, is_tick: false });
        self.is_unseen = true;
    }
}
