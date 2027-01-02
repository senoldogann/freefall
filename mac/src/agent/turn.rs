//! Having the screen for a line that needs it. Inside the app of the phone, and beside what the service of a Mac is at, another request may have it now (`here::turns`); everywhere else it is
//! always there.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::{Additions, Agent, Event, Outcome, Refusal, Stop, Trace, refuse};
use crate::core::action::Action;
use crate::core::atlas::Step;
use crate::core::narrate::{Doing, doing, narrate};
use crate::core::passed::Passed;
use crate::core::screen::Screen;
use crate::here::turns::{Front, Turn};
use crate::ports::{Device, Mind};

/// What was shown before is somebody else's page now, and a line that was written for it must not be carried out on that.
const LEFT: &str = "this was not done: another request of the owner's has used the screen since you saw that page, and what is in front now was left there by it. Open again what you need, for an app is as it was left, and go on from there";
const SPOKEN: &str = "the screen is still in use for another request, and the owner has just said something. This was not done";

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Waits for the screen if the line needs it. Nothing of the line is asked, written down or done before that, so whoever stops it meanwhile leaves nothing half done.
    pub(super) async fn have_screen(&mut self, action: &Action, seen: &Screen) -> Result<(), Stop> {
        let Some(turn) = self.turn_for(action) else { return Ok(()) };
        let front = self.take_screen(turn, Event::Starting { what: narrate(action, seen), doing: doing(action) }).await?;
        // these begin with a page of their own
        let begins_anew = matches!(action, Action::Open { .. } | Action::Find { .. } | Action::Home | Action::Deed(_));
        if front == Front::Left && !begins_anew { Err(Stop::Refused(Refusal { why: LEFT.into(), trace: Trace::Elsewhere })) } else { Ok(()) }
    }

    /// `None`: it needs no screen.
    fn turn_for(&self, action: &Action) -> Option<Turn> {
        match action {
            Action::Web(_) | Action::Help(..) | Action::Order(..) | Action::Schedule { .. } | Action::Unschedule(_) | Action::PausePlan { .. } | Action::Part(_) | Action::Keep(..) | Action::Answer(_) | Action::Done(_) | Action::Fail(_) => None,
            // as long as parts are written down nothing is done
            _ if !self.parts.is_empty() => None,
            Action::Deed(deed) => Some(if deed.work.takes_the_screen() { Turn::Now } else { Turn::Hands }),
            // Whoever only looks whether something was done stays at it: what another request leaves there in between might pass for the proof
            Action::Open { .. } | Action::Find { .. } | Action::Home if self.task.limits.may_change => Some(Turn::AfterOthers),
            Action::Open { .. } | Action::Find { .. } | Action::Home | Action::Tap(_) | Action::Hold(_) | Action::Type(..) | Action::Fill(..) | Action::Set(..) | Action::Enter | Action::Scroll(_) | Action::Top | Action::ReadOn(..)
            | Action::PictureOn(_) | Action::Back | Action::Wait | Action::Expect(_) | Action::Look | Action::Picture | Action::Touch(..) | Action::AnswerValue(_) | Action::KeepValue(..) | Action::Need(..) => Some(Turn::Now),
        }
    }

    /// `step`: what he is told of it, once more if he was told meanwhile that it waits.
    pub(super) async fn take_screen(&mut self, turn: Turn, step: Event) -> Result<Front, Stop> {
        let (notify, has_waited) = (self.notify, AtomicBool::new(false));
        let waits = || {
            has_waited.store(true, Ordering::SeqCst);
            notify(Event::Starting { what: say!("Telefonu bekliyorum", "Waiting for the phone"), doing: Doing::Waiting });
        };
        let front = tokio::select! {
            biased;
            _ = self.task.stopped.wait_for(|stopped| *stopped) => return Err(Stop::Ended(Box::new(Outcome::Stopped))),
            front = self.phone.have_screen(turn, &waits) => front?,
            // that may take minutes, and whoever thinks needs no screen to hear him
            () = spoken(self.additions) => return refuse(SPOKEN),
        };
        if has_waited.into_inner() {
            notify(step);
        }
        if front == Front::Left {
            self.lose_page();
        }
        Ok(front)
    }

    /// Nothing that was seen before says anything about what is in front now.
    fn lose_page(&mut self) {
        self.now = Screen { frame: self.now.frame, ..Screen::default() };
        (self.panel, self.moving, self.early, self.ticked, self.under_list, self.left_writing) = (None, None, None, None, None, None);
        (self.read_at, self.wrote_at, self.came_from, self.unmoved, self.agreed, self.end, self.did_last) = (None, None, None, None, None, None, None);
        (self.is_unseen, self.is_just_opened) = (true, false);
        // what an app says there that did not work is not about the last press of this request
        self.was_for_good = false;
        self.passed = Passed::default();
        self.out.clear();
        self.pressed.clear();
        self.searches.clear();
        self.steps.push(Step::Turned);
    }
}

/// Returns once he has said something that nobody has heard yet.
async fn spoken(additions: Option<&Additions>) {
    while !additions.is_some_and(Additions::pending) {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
