//! What our app does on the phone without the screen.

use std::time::Duration;

use tokio::sync::oneshot;

use super::{Agent, Errand, Next, Stop, doubt, now, refuse};
use crate::core::ledger::State;
use crate::core::order::{self, Order};
use crate::ports::{Device, Mind};

/// Taking longer than this, an order counts as failed. The weather comes from the internet.
const HANDS_PATIENCE: Duration = Duration::from_secs(5);

const WEATHER: &str = "com.apple.weather";

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// The weather from our app, or from Apple's own where Apple does not give it to ours. Whoever asked reads it there right away.
    pub(super) async fn tell_weather(&mut self, order: Order, place: Option<&str>) -> Result<Next, Stop> {
        let why = match self.hand_over(order).await {
            Err(Stop::Refused(why)) => why,
            told => return told,
        };
        let Some(app) = self.catalog.name(WEATHER).filter(|_| self.phone.is_in_reach()) else { return Err(Stop::Refused(why)) };
        let line = match place {
            Some(place) => {
                self.find(app, place).await?;
                format!("find \"{app}\" \"{place}\"")
            }
            None => {
                self.open(app, None).await?;
                format!("open \"{app}\"")
            }
        };
        Ok(Next::Instead { line, text: format!("the phone cannot tell it by itself, so {app} is open; go on there") })
    }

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
        let other_way = if self.phone.is_in_reach() { "do it on the screen" } else { "end with fail" };
        let Some(hands) = self.task.hands.clone() else { return refuse(format!("the phone cannot do this by itself now; {other_way}")) };
        let (id, order) = if leaves_nothing { (format!("{:016x}", rand::random::<u64>()), order) } else { self.task.book.intend_order(&order, now())?.or_else(refuse)? };
        for _ in 0..2 {
            let (reply, answer) = oneshot::channel();
            // an app that has gone does not answer
            let _ = hands.send(Errand { id: id.clone(), order: order.clone(), reply });
            match tokio::time::timeout(HANDS_PATIENCE, answer).await {
                Ok(Ok(Ok(text))) => {
                    // a question says nothing about the step before it, which may be a message whose proof nobody has seen yet
                    if !leaves_nothing {
                        self.task.book.settle(State::Confirmed)?;
                    }
                    self.told.push(text.clone());
                    return Ok(Next::Said { text, is_question });
                }
                Ok(Ok(Err(why))) => {
                    if !leaves_nothing {
                        self.task.book.settle(State::Absent)?;
                    }
                    return refuse(format!("the phone cannot do this by itself ({why}); {other_way}"));
                }
                _ => {}
            }
        }
        if leaves_nothing {
            return refuse(format!("the phone did not answer; {other_way}"));
        }
        self.task.book.settle(State::Unknown)?;
        doubt("the phone did not say whether it did this. Do not do it another way, or it may be there twice; end with fail and say that it is not certain")
    }
}
