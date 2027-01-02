//! The question that he has before him while something is being done.

use tokio::sync::oneshot;
use crate::agent::Additions;

use super::remember;
use crate::core::inquiry::Inquiry;

/// Whoever asked waits at the other end of `reply`, and only for `consent::TIME_TO_ANSWER`.
pub(crate) struct OpenQuestion {
    pub(crate) inquiry: Inquiry,
    pub(crate) reply: oneshot::Sender<bool>,
}

impl OpenQuestion {
    /// Both ends run this and the agent in the same select loop. Only a live question can add words.
    pub(crate) fn respond(self, is_given: bool, words: Option<String>, added: &Additions) -> Result<Option<String>, String> {
        let Some(words) = words else { return self.answer(is_given) };
        self.answer(false)?;
        added.answer(words);
        Ok(None)
    }

    /// Hands over what he said, and tells whom he has agreed to write to or call. If nobody waits for it any more it counts for nothing: then the
    /// id of the question, because he has to hear that. His app has just said "Tamam".
    pub(crate) fn answer(self, is_given: bool) -> Result<Option<String>, String> {
        self.reply.send(is_given).map(|()| remember::person(&self.inquiry).filter(|_| is_given)).map_err(|_| self.inquiry.id())
    }
}

/// Resolves with the id of the question once nobody waits for the answer any more. It is closed then.
pub(crate) async fn expired(open: &mut Option<OpenQuestion>) -> String {
    let about = match open {
        Some(question) => {
            question.reply.closed().await;
            question.inquiry.id()
        }
        None => std::future::pending().await,
    };
    *open = None;
    about
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::sync::mpsc;

    use super::*;
    use crate::brain::Brain;
    use crate::consent::{Consent, Question, Step, TIME_TO_ANSWER};
    use crate::core::guard::{Mode, Risk};

    const SENDING: Question<'_> = Question { risk: Risk::Send, times: 0, owner: "Ali'ye geliyorum yaz", people: &[], part: "", app: "WhatsApp", page: "Ali", control: "Gönder", written: &[], trail: &[], page_says: None, is_his: false, failed: None };

    /// Asks as the agent does. He says this after so long.
    async fn ask(is_given: bool, after: Duration) -> (Step, Result<Option<String>, String>) {
        let (owner, mut questions) = mpsc::unbounded_channel();
        let consent = Consent::<Brain> { mode: Mode::Smart, judge: None, owner: Some(owner) };
        tokio::join!(consent.ask(&SENDING, None), async {
            let (inquiry, reply) = questions.recv().await.expect("a question");
            tokio::time::sleep(after).await;
            OpenQuestion { inquiry, reply }.answer(is_given)
        })
    }

    /// After 45 s the step was given up, but a yes that came later was remembered as an agreement and answered with "Tamam, yapıyorum" (seen in the
    /// code 2026-12-28).
    #[tokio::test(start_paused = true)]
    async fn an_answer_counts_only_as_long_as_somebody_waits_for_it() {
        let (soon, late) = (Duration::from_secs(16), TIME_TO_ANSWER + Duration::from_secs(1));
        let about = "Göndereyim mi?\nAli, WhatsApp\nGönder".to_owned();
        assert_eq!(ask(true, soon).await, (Step::Go, Ok(Some("Ali".into()))));
        assert_eq!(ask(false, soon).await, (Step::Declined, Ok(None)));
        assert_eq!(ask(true, late).await, (Step::AskOwner, Err(about.clone())));
        assert_eq!(ask(false, late).await, (Step::AskOwner, Err(about)));
    }

    #[tokio::test(start_paused = true)]
    async fn a_question_is_closed_when_nobody_waits_any_more() {
        let (reply, answer) = oneshot::channel();
        let inquiry = Inquiry { question: "Göndereyim mi?".into(), place: "Ali, WhatsApp".into(), content: "Geliyorum".into(), yes: "Gönder".into(), vault: None };
        let about = inquiry.id();
        let mut open = Some(OpenQuestion { inquiry, reply });
        assert!(tokio::time::timeout(TIME_TO_ANSWER, expired(&mut open)).await.is_err(), "somebody waits");
        assert!(open.is_some());
        drop(answer);
        assert_eq!(expired(&mut open).await, about);
        assert!(open.is_none());
        assert!(tokio::time::timeout(TIME_TO_ANSWER, expired(&mut open)).await.is_err(), "there is none any more");
    }
}
