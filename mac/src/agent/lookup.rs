//! What needs no screen of ours: a question for the internet, and an app that only ours can open now.

use tokio::sync::{oneshot, watch};
use tokio::time::Instant;

use super::{Agent, Event, Lines, Next, Outcome, Stop, refuse};
use crate::core::catalog::App;
use crate::core::order::Order;
use crate::core::action::with_people;
use crate::core::{guard, links};
use crate::ports::{Device, Mind};
use crate::web::{Failure, Found, Purpose, Question};

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Has somebody look it up. What he says counts like something that was read. If it is all that the owner hears, with nothing in the `lines` after it, its
    /// opening is said while the rest is written: on the phone a long one came as a whole after 11 s, a short one after 4 (2026-12-31).
    pub(super) async fn look_up(&mut self, question: &str, lines: Option<&mut Lines<'_, M>>) -> Result<Next, Stop> {
        let Some(web) = &self.task.web else { return refuse("nobody can search the internet now") };
        let (reply, answer) = oneshot::channel();
        let (tell, opening) = oneshot::channel();
        let (writing, mut written) = watch::channel(String::new());
        let _ = web.send(Question { purpose: Purpose::Owner, text: question.to_owned(), opening: tell, writing, reply });
        let notify = self.notify;
        let early = async {
            let Some(lines) = lines else { return };
            if !lines.is_over().await { return }
            let mut last = None::<Instant>;
            let mut opening = opening;
            let mut waits = true;
            loop {
                tokio::select! {
                    first = &mut opening, if waits => {
                        waits = false;
                        if let Ok(text) = first && !self.additions.is_some_and(super::Additions::pending) {
                            notify(Event::Opening { text });
                        }
                    }
                    Ok(()) = written.changed() => {
                        if !self.additions.is_some_and(super::Additions::pending) && last.is_none_or(|at| at.elapsed() >= super::WRITING_INTERVAL) {
                            last = Some(Instant::now());
                            notify(Event::Writing { text: written.borrow().clone() });
                        }
                    }
                    else => return,
                }
            }
        };
        tokio::pin!(answer, early);
        let mut is_told = false;
        let answer = loop {
            tokio::select! {
                // nothing is said any more after his stop, and an answer that is whole is said as a whole
                biased;
                _ = self.task.stopped.wait_for(|stopped| *stopped) => return Err(Stop::Ended(Box::new(Outcome::Stopped))),
                answer = &mut answer => break answer,
                () = &mut early, if !is_told => is_told = true,
            }
        };
        match answer {
            Ok(Ok(Found { text, sources })) if !text.is_empty() => {
                self.told.push(text.clone());
                self.sources.extend(sources);
                Ok(Next::Said { text, is_question: true })
            }
            Ok(Err(Failure::Other(why) | Failure::Spent(why))) if self.task.book.is_here() => Ok(Next::End(Outcome::Failed(why))),
            Ok(Err(Failure::Other(why) | Failure::Spent(why))) => refuse(format!("nobody could look that up ({why})")),
            _ => refuse("nobody could look that up"),
        }
    }

    /// Has our app open another one while nobody can enter the phone, by whichever of the links works. The owner goes on there himself.
    pub(super) async fn visit(&mut self, name: &str, link: Option<&str>) -> Result<Next, Stop> {
        let Some(app) = self.catalog.find(name).cloned().or_else(|| links::app_called(name)) else { return refuse(format!("nobody knows how to open {name} without the screen")) };
        // some apps do not say themselves by which links they are opened
        let schemes = [app.schemes.as_slice(), &links::app_called(name).map(|known| known.schemes).unwrap_or_default()].concat();
        let links = match link {
            // iOS itself asks before it calls anybody, and whatever else such a link gets ready the owner sends himself
            Some(link) if guard::may_open(&with_people(link, |_| "0".into()), &app.bundle_id, &schemes, &self.his_words()) => vec![links::with_whole_text(link)],
            Some(_) => return refuse("the phone does not open such links"),
            None => links::homes(&app),
        };
        if links.is_empty() {
            return refuse(format!("nobody knows how to open {name} without the screen"));
        }
        match self.hand_over(Order::Visit { links, text: name.to_owned() }).await? {
            // it is open, and the owner sees that
            Next::Said { text, .. } if text.is_empty() => Ok(Next::Line),
            Next::Said { text, .. } => Ok(Next::End(Outcome::Done(text))),
            next => Ok(next),
        }
    }

    pub(super) async fn visit_results(&mut self, name: &str, words: &str) -> Result<Next, Stop> {
        let app = self.catalog.find(name).cloned().or_else(|| links::app_called(name));
        match app.and_then(|App { bundle_id, .. }| links::search(&bundle_id, words)) {
            Some(link) => self.visit(name, Some(&link)).await,
            None => refuse(format!("{name} takes no search from outside; it can only be opened")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_can_be_read_without_knowing_the_numbers() {
        assert_eq!(with_people("whatsapp://send?phone={Ayşe Yılmaz}&text=Geliyorum", |_| "0".into()), "whatsapp://send?phone=0&text=Geliyorum");
        assert_eq!(with_people("maps://?q=eczane", |_| "0".into()), "maps://?q=eczane");
        assert_eq!(with_people("sms:{Ayşe&body=x", |_| "0".into()), "sms:{Ayşe&body=x");
    }
}
