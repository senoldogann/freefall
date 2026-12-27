//! What needs no screen of ours: a question for the internet, and an app that only ours can open now.

use tokio::sync::oneshot;

use super::{Agent, Lines, Next, Outcome, Stop, refuse};
use crate::core::catalog::App;
use crate::core::order::Order;
use crate::core::{guard, links};
use crate::ports::{Device, Mind};
use crate::web::{Question, Web};

/// Everybody who searches is a program of his own, of some 45 MB.
const MOST_AT_ONCE: usize = 3;

/// What was found, or why nothing was.
pub(super) type Answer = oneshot::Receiver<Result<String, String>>;

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Has somebody look it up, and together with it whatever the lines right after this one ask. Nothing but such lines lies between them,
    /// so what allowed this one allows them, too. What was found counts like something that was read.
    pub(super) async fn look_up(&mut self, question: String, lines: &mut Lines<'_, M>) -> Result<Next, Stop> {
        let Some(web) = self.task.web.clone() else { return refuse("nobody can search the internet now") };
        let mut answer = self.lookups.pop_front().unwrap_or_else(|| ask(&web, question));
        let mut may_follow = true;
        let answer = loop {
            let has_room = 1 + self.lookups.len() < MOST_AT_ONCE;
            tokio::select! {
                answer = &mut answer => break answer,
                _ = self.task.stopped.wait_for(|stopped| *stopped) => return Err(Stop::Ended(Box::new(Outcome::Stopped))),
                next = lines.question_after(self.lookups.len()), if may_follow && has_room => match next {
                    Some(question) => self.lookups.push_back(ask(&web, question)),
                    None => may_follow = false,
                },
            }
        };
        match answer {
            Ok(Ok(text)) if !text.is_empty() => {
                self.told.push(text.clone());
                Ok(Next::Said { text, is_question: true })
            }
            Ok(Err(why)) => refuse(format!("nobody could look that up ({why})")),
            _ => refuse("nobody could look that up"),
        }
    }

    /// After a line that failed: which of the next ones are answered already, so that the model does not ask them again. Nobody waits for the others.
    pub(super) fn found_meanwhile(&mut self, lines: &mut Lines<'_, M>) -> Vec<(String, String)> {
        let answers = std::mem::take(&mut self.lookups).into_iter().map(|mut answer| answer.try_recv());
        let found: Vec<_> = lines.coming().iter().cloned().zip(answers).filter_map(|(line, answer)| Some((line, answer.ok()?.ok().filter(|text| !text.is_empty())?))).collect();
        self.told.extend(found.iter().map(|(_, text)| text.clone()));
        found
    }

    /// Has our app open another one while nobody can enter the phone, by whichever of the links works. The owner goes on there himself.
    pub(super) async fn visit(&mut self, name: &str, link: Option<&str>) -> Result<Next, Stop> {
        let Some(app) = self.catalog.find(name).cloned().or_else(|| links::app_called(name)) else { return refuse(format!("nobody knows how to open {name} without the screen")) };
        // some apps do not say themselves by which links they are opened
        let schemes = [app.schemes.as_slice(), &links::app_called(name).map(|known| known.schemes).unwrap_or_default()].concat();
        let links = match link {
            // iOS itself asks before it calls anybody, and whatever else such a link gets ready the owner sends himself
            Some(link) if guard::may_open(&without_people(link), &app.bundle_id, &schemes, self.task.words) => vec![links::with_whole_text(link)],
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

fn ask(web: &Web, text: String) -> Answer {
    let (reply, answer) = oneshot::channel();
    // whoever is not there any more does not answer
    let _ = web.send(Question { text, reply });
    answer
}

/// A link with a number in the place of every name in braces, so that it can be read like any other.
fn without_people(link: &str) -> String {
    let mut plain = String::new();
    let mut rest = link;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((_, end)) = after.split_once('}') else { break };
        plain.push_str(before);
        plain.push('0');
        rest = end;
    }
    plain + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_can_be_read_without_knowing_the_numbers() {
        assert_eq!(without_people("whatsapp://send?phone={Ayşe Yılmaz}&text=Geliyorum"), "whatsapp://send?phone=0&text=Geliyorum");
        assert_eq!(without_people("maps://?q=eczane"), "maps://?q=eczane");
        assert_eq!(without_people("sms:{Ayşe&body=x"), "sms:{Ayşe&body=x");
    }
}
