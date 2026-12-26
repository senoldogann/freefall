//! What our app does on the phone without the screen.

use std::time::Duration;

use tokio::sync::oneshot;

use super::{Agent, Errand, Next, Stop, doubt, now, refuse};
use crate::core::ledger::State;
use crate::core::order::{self, Order};
use crate::ports::{Device, Mind};

/// Taking longer than this, an order counts as failed. The weather comes from the internet.
const HANDS_PATIENCE: Duration = Duration::from_secs(5);

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Has our app do something without the screen.
    pub(super) async fn hand_over(&mut self, order: Order) -> Result<Next, Stop> {
        let is_question = order.is_question();
        let leaves_nothing = order.leaves_nothing();
        if !leaves_nothing {
            self.may_change()?;
        }
        if matches!(order, Order::Silence { .. }) && !order::speaks_of_alarms(self.task.words) {
            return refuse("only the owner himself has an alarm taken away, and he did not speak of one");
        }
        let Some(hands) = self.task.hands.clone() else { return self.otherwise(&order, "the phone cannot do this by itself now") };
        let (id, order) = if leaves_nothing { (format!("{:016x}", rand::random::<u64>()), order) } else { self.task.book.intend_order(&order, now())?.or_else(refuse)? };
        for _ in 0..2 {
            let (reply, answer) = oneshot::channel();
            // an app that has gone does not answer
            let _ = hands.send(Errand { id: id.clone(), order: order.clone(), reply });
            match tokio::time::timeout(HANDS_PATIENCE, answer).await {
                Ok(Ok(Ok(text))) => {
                    self.task.book.settle(State::Confirmed)?;
                    self.told.push(text.clone());
                    return Ok(Next::Said { text, is_question });
                }
                Ok(Ok(Err(why))) => {
                    self.task.book.settle(State::Absent)?;
                    return self.otherwise(&order, &format!("the phone cannot do this by itself ({why})"));
                }
                _ => {}
            }
        }
        if leaves_nothing {
            return self.otherwise(&order, "the phone did not answer");
        }
        self.task.book.settle(State::Unknown)?;
        doubt("the phone did not say whether it did this. Do not do it another way, or it may be there twice; end with fail and say that it is not certain")
    }

    /// Where the screen always leads to the same, nobody has to think about the way there.
    fn otherwise(&self, order: &Order, why: &str) -> Result<Next, Stop> {
        if !self.phone.is_in_reach() {
            return refuse(format!("{why}; end with fail"));
        }
        match order.on_screen() {
            Some(lines) => Ok(Next::Instead { why: format!("{why}, so it was looked up on the screen"), lines }),
            None => refuse(format!("{why}; do it on the screen")),
        }
    }
}
