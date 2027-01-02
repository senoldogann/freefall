//! What the service does about the memory: shows it on the phone, corrects it there, and answers the owner when he
//! speaks of it himself.

use tokio::sync::mpsc;

use super::shift::{comes_next, put_aside};
use super::{Guess, ServeError, Service, judge, now};
use crate::afar::Reach;
use crate::companion::{Companion, FromApp, ToApp};
use crate::consent::{Inquiry, TIME_TO_ANSWER};
use crate::core::forget::Command;
use crate::core::guard::OWN;
use crate::core::page::{Correction, Forgotten};
use crate::keeper::Found;
use crate::language::{Both, both};
pub use crate::memory::{person, turn};

/// Opens the page "Hafıza" in our app.
const PAGE: &str = "freefall://memory";
const HEADING: Both = both("Hafıza", "Memory");
const NOT_FORGOTTEN: Both = both("Peki, unutmadım.", "OK, I didn't forget it.");

impl Service {
    /// Everything that is remembered, for the page and for the ear of the app, and what it has to clear out itself.
    pub(super) fn show_memory(&mut self, app: Option<&Companion>) {
        if let Some(app) = app {
            self.have_it_let_go(app);
            app.send(ToApp::Memory { page: self.keeper.page(&self.habits, now().date()), forgotten: self.keeper.owed.take() });
        }
    }

    /// Does what the owner wants on the page.
    pub(super) fn correct(&mut self, correction: &Correction, guess: &mut Option<Guess>, app: Option<&Companion>) -> Result<(), ServeError> {
        let forgotten = self.keeper.correct(correction, &mut self.habits, now().date())?;
        self.let_go(forgotten, guess, app)
    }

    /// Takes over what a conversation has to say.
    pub(super) fn learn(&mut self, found: &Found, guess: &mut Option<Guess>, app: Option<&Companion>) -> Result<(), ServeError> {
        let forgotten = self.keeper.learn(found, &mut self.habits, now().date())?;
        self.let_go(forgotten, guess, app)
    }

    fn let_go(&mut self, forgotten: Option<Forgotten>, guess: &mut Option<Guess>, app: Option<&Companion>) -> Result<(), ServeError> {
        if let Some(forgotten) = forgotten {
            self.start_anew(guess.take().is_some());
            self.keeper.owed = Some(self.keeper.owed.take().unwrap_or_default().and(forgotten));
        }
        self.show_memory(app);
        Ok(())
    }

    /// Whoever has heard of what is forgotten would still know it, so somebody else takes over: a fresh Claude that was
    /// told nothing yet, and a new judge. A habit that is still being made of it is not taken any more.
    fn start_anew(&mut self, is_thinking: bool) {
        if is_thinking || self.talk.last_used.is_some() {
            self.talk.start_over();
        }
        self.talk.lately.clear();
        self.judge = judge(&self.talk.thinker);
        self.lessons = mpsc::unbounded_channel();
        self.last_habit = None;
    }

    /// Lets go of something he wanted forgotten out loud. He hears the answer first: the app writes his request and the
    /// answer into its list, and both speak of it once more. Whoever asks for the answer again hears no more of it.
    fn answer_and_let_go(&mut self, text: &str, forgotten: Forgotten, id: &str, app: &Companion) -> Result<ToApp, ServeError> {
        app.send_about(id, ToApp::Done { text: text.to_owned() });
        self.let_go(Some(forgotten), &mut None, Some(app))?;
        Ok(ToApp::Done { text: say!("Unuttum.", "Forgotten.") })
    }

    async fn open_page(&mut self, text: Both, reach: Reach<'_>, app: &Companion) -> Result<ToApp, ServeError> {
        self.show_memory(Some(app));
        match reach {
            Reach::Here(phone) => phone.open(OWN, Some(PAGE)).await.map(drop)?,
            Reach::Bridge(..) => app.send(ToApp::Bridge { id: 0, op: crate::bridge::BridgeOp::Open { bundle_id: OWN.into(), link: Some(PAGE.into()) } }),
            Reach::Afar => return Ok(ToApp::Done { text: say!("Hakkında bildiklerim Freefall'ın ayarlarında, Hafıza sayfasında.", "What I know about you is in Freefall's settings, on the page Memory.") }),
        }
        Ok(ToApp::Done { text: text.into() })
    }

    /// Answers the owner who speaks of the memory itself. No model has a part in it.
    pub(super) async fn obey(&mut self, command: Command, id: &str, reach: Reach<'_>, app: Option<&mut Companion>) -> Result<ToApp, ServeError> {
        let done = |text: Both| Ok(ToApp::Done { text: text.into() });
        let Some(app) = app else { return Ok(ToApp::Failed { text: say!("Bunun için Freefall'ın açık olması gerekiyor.", "Freefall has to be open for that.") }) };
        let ids = match command {
            Command::Show => return self.open_page(both("Hakkında bildiklerim burada.", "This is what I know about you."), reach, app).await,
            Command::ForgetEverything => {
                let content = both(
                    "Hakkında bildiklerim, öğrendiğim işler, uygulamaların sayfaları ve hangi uygulamayı ne zaman kullandığın silinir. Geri alınamaz.",
                    "This deletes what I know about you, what I have learned to do, the pages of your apps and when you used which app. It can't be undone.",
                );
                if !self.agrees(app, id, both("Her şeyi unutayım mı?", "Should I forget everything?"), content.now(), both("Hepsini unut", "Forget all")).await? {
                    return done(NOT_FORGOTTEN);
                }
                let forgotten = self.keeper.forget_everything(&mut self.habits, now().date())?;
                return self.answer_and_let_go(both("Her şeyi unuttum.", "I forgot everything.").now(), forgotten, id, app);
            }
            Command::ForgetThis => self.keeper.fresh(),
            // not every word he can say for it is one of ours
            Command::Forget(ids) if ids.is_empty() => return self.open_page(both("Bunu hafızamda bulamadım. Bildiklerim burada.", "I couldn't find that in my memory. This is what I know."), reach, app).await,
            Command::Forget(ids) => ids,
        };
        let facts = self.keeper.unlocked(&ids);
        if facts.is_empty() && !ids.is_empty() {
            return done(both("Bunu kilitlemişsin. Hafıza sayfasından silebilirsin.", "You locked that. You can delete it on the page Memory."));
        }
        let texts: Vec<&str> = facts.iter().map(|fact| fact.text.as_str()).collect();
        // one thing he named is what he means; of several he sees first what will go
        if facts.len() > 1 && !self.agrees(app, id, both("Bunları unutayım mı?", "Should I forget these?"), &texts.join("\n"), both("Unut", "Forget")).await? {
            return done(NOT_FORGOTTEN);
        }
        let forgotten = self.keeper.forget(&facts.iter().map(|fact| fact.id).collect::<Vec<_>>(), &mut self.habits, now().date())?;
        // even if nothing was learned yet, what he said is not kept
        let answer = if texts.is_empty() { say!("Tamam, bunu aklımda tutmuyorum.", "OK, I won't keep that in mind.") } else { say!("Unuttum: {}", "Forgotten: {}", texts.join(" ")) };
        self.answer_and_let_go(&answer, forgotten, id, app)
    }

    /// Puts a question on the phone. Who does not answer has not agreed.
    async fn agrees(&mut self, app: &mut Companion, id: &str, question: Both, content: &str, yes: Both) -> Result<bool, ServeError> {
        let inquiry = Inquiry { question: question.into(), place: HEADING.into(), content: content.to_owned(), yes: yes.into(), vault: None };
        let asked = inquiry.id();
        app.send_about(id, ToApp::Ask { inquiry });
        let answer = async {
            loop {
                match app.incoming.recv().await {
                    Some(FromApp::Consent { about, is_given, words, id: other }) if about == asked && other.as_deref().is_none_or(|other| other == id) => return Ok(is_given && words.is_none()),
                    None => return Ok(false),
                    Some(FromApp::Stop { id: other }) if other == id => return Ok(false),
                    Some(FromApp::Settings { settings }) => self.change(settings)?,
                    Some(message) => put_aside(message, &mut self.put_off, &mut self.keeper.postponed, &mut self.brains.postponed, comes_next),
                }
            }
        };
        tokio::time::timeout(TIME_TO_ANSWER, answer).await.unwrap_or(Ok(false))
    }
}
