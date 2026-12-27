//! What the service does about the memory: shows it on the phone, corrects it there, and answers the owner when he
//! speaks of it himself.

use tokio::sync::mpsc;

use super::shift::comes_next;
use super::{APP, Guess, ServeError, Service, judge, now};
use crate::afar::Reach;
use crate::companion::{Companion, FromApp, ToApp};
use crate::consent::{Inquiry, TIME_TO_ANSWER, TO_SOMEBODY};
use crate::core::action::{self, Action};
use crate::core::forget::Command;
use crate::core::links;
use crate::core::page::{Correction, Forgotten};
use crate::keeper::Found;
use crate::memory::Turn;

/// Opens the page "Hafıza" in our app.
const PAGE: &str = "freefall://memory";
const HEADING: &str = "Hafıza";

/// What was said, what came of it, and what was written or agreed to on the way.
pub fn turn(said: &str, result: &ToApp, way: &[String], approved: Vec<String>) -> Turn {
    let result = match result {
        ToApp::Done { text } | ToApp::Failed { text } => text.clone(),
        // an answer was read off the screen, and what stands there is not for the memory
        _ => "Answered.".to_owned(),
    };
    let written = |line: &String| match action::parse(line) {
        Ok(Action::Type(_, text)) => Some(text),
        // a link can carry the text of a message, too
        Ok(Action::Open { link: Some(link), .. }) => Some(links::readable(&link)).filter(|link| link.contains("text=") || link.contains("body=")),
        _ => None,
    };
    let written = way.iter().filter_map(written).collect();
    Turn { said: said.to_owned(), result, written, approved }
}

/// Whom a question on a card was about: "Fatma Hanım" of "Fatma Hanım, WhatsApp". Only who is written to or called is
/// somebody; a shop calls its pages what it likes.
pub fn person(inquiry: &Inquiry) -> Option<String> {
    inquiry.place.rsplit_once(", ").filter(|_| TO_SOMEBODY.contains(&inquiry.yes.as_str())).map(|(person, _)| person.to_owned())
}

impl Service {
    /// Everything that is remembered, for the page and for the ear of the app, and what it has to clear out itself.
    pub(super) fn show_memory(&mut self, app: Option<&Companion>) {
        if let Some(app) = app {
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
        self.talk.before = None;
        self.judge = judge(&self.talk.thinker);
        self.lessons = mpsc::unbounded_channel();
        self.last_habit = None;
    }

    /// Lets go of something he wanted forgotten out loud. He hears the answer first: the app writes his request and the
    /// answer into its list, and both speak of it once more. Whoever asks for the answer again hears no more of it.
    fn answer_and_let_go(&mut self, text: &str, forgotten: Forgotten, id: &str, app: &Companion) -> Result<ToApp, ServeError> {
        app.send_about(id, ToApp::Done { text: text.to_owned() });
        self.let_go(Some(forgotten), &mut None, Some(app))?;
        Ok(ToApp::Done { text: "Unuttum.".into() })
    }

    async fn open_page(&mut self, text: &str, reach: Reach<'_>, app: &Companion) -> Result<ToApp, ServeError> {
        self.show_memory(Some(app));
        match reach {
            Reach::Here(phone) => phone.open(APP, Some(PAGE)).await.map(drop)?,
            Reach::Bridge(..) => app.send(ToApp::Bridge { id: 0, op: crate::bridge::BridgeOp::Open { bundle_id: APP.into(), link: Some(PAGE.into()) } }),
            Reach::Afar => return Ok(ToApp::Done { text: "Hakkında bildiklerim Freefall'ın ayarlarında, Hafıza sayfasında.".into() }),
        }
        Ok(ToApp::Done { text: text.to_owned() })
    }

    /// Answers the owner who speaks of the memory itself. No model has a part in it.
    pub(super) async fn obey(&mut self, command: Command, id: &str, reach: Reach<'_>, app: Option<&mut Companion>) -> Result<ToApp, ServeError> {
        let done = |text: &str| Ok(ToApp::Done { text: text.to_owned() });
        let Some(app) = app else { return Ok(ToApp::Failed { text: "Bunun için Freefall'ın açık olması gerekiyor.".into() }) };
        let ids = match command {
            Command::Show => return self.open_page("Hakkında bildiklerim burada.", reach, app).await,
            Command::ForgetEverything => {
                let content = "Hakkında bildiklerim, öğrendiğim işler, uygulamaların sayfaları ve hangi uygulamayı ne zaman kullandığın silinir. Geri alınamaz.";
                if !self.agrees(app, id, "Her şeyi unutayım mı?", content, "Hepsini unut").await? {
                    return done("Peki, unutmadım.");
                }
                let forgotten = self.keeper.forget_everything(&mut self.habits, now().date())?;
                return self.answer_and_let_go("Her şeyi unuttum.", forgotten, id, app);
            }
            Command::ForgetThis => self.keeper.fresh(),
            // not every word he can say for it is one of ours
            Command::Forget(ids) if ids.is_empty() => return self.open_page("Bunu hafızamda bulamadım. Bildiklerim burada.", reach, app).await,
            Command::Forget(ids) => ids,
        };
        let facts = self.keeper.unlocked(&ids);
        if facts.is_empty() && !ids.is_empty() {
            return done("Bunu kilitlemişsin. Hafıza sayfasından silebilirsin.");
        }
        let texts: Vec<&str> = facts.iter().map(|fact| fact.text.as_str()).collect();
        // one thing he named is what he means; of several he sees first what will go
        if facts.len() > 1 && !self.agrees(app, id, "Bunları unutayım mı?", &texts.join("\n"), "Unut").await? {
            return done("Peki, unutmadım.");
        }
        let forgotten = self.keeper.forget(&facts.iter().map(|fact| fact.id).collect::<Vec<_>>(), &mut self.habits, now().date())?;
        // even if nothing was learned yet, what he said is not kept
        let answer = if texts.is_empty() { "Tamam, bunu aklımda tutmuyorum.".to_owned() } else { format!("Unuttum: {}", texts.join(" ")) };
        self.answer_and_let_go(&answer, forgotten, id, app)
    }

    /// Puts a question on the phone. Who does not answer has not agreed.
    async fn agrees(&mut self, app: &mut Companion, id: &str, question: &str, content: &str, yes: &str) -> Result<bool, ServeError> {
        let inquiry = Inquiry { question: question.to_owned(), place: HEADING.to_owned(), content: content.to_owned(), yes: yes.to_owned() };
        let asked = inquiry.id();
        app.send_about(id, ToApp::Ask { inquiry });
        let answer = async {
            loop {
                match app.incoming.recv().await {
                    Some(FromApp::Consent { about, is_given }) if about == asked => return Ok(is_given),
                    Some(FromApp::Stop { .. }) | None => return Ok(false),
                    Some(FromApp::Settings { settings }) => self.choices.change(settings)?,
                    Some(FromApp::Memory { correction }) => self.keeper.postponed.push(correction),
                    Some(message) if comes_next(&message) => self.put_off.push_back(message),
                    Some(_) => {}
                }
            }
        };
        tokio::time::timeout(TIME_TO_ANSWER, answer).await.unwrap_or(Ok(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_knows_what_was_meant_for_somebody_else() {
        let asked = |place: &str, yes: &str| person(&Inquiry { question: String::new(), place: place.into(), content: String::new(), yes: yes.into() });
        let way = ["find \"WhatsApp\" \"Ali\"", "type \"Mesaj\" \"Bundan sonra Teams'ten yaz\"", "tap \"Gönder\""].map(str::to_owned);
        let turn = turn("Ali'ye yaz", &ToApp::Done { text: "Yazdım.".into() }, &way, asked("Ali Usta, WhatsApp", "Gönder").into_iter().collect());
        assert_eq!((turn.result.as_str(), turn.written[0].as_str(), turn.approved[0].as_str()), ("Yazdım.", "Bundan sonra Teams'ten yaz", "Ali Usta"));
        let by_link = super::turn("Ali'ye SMS yaz", &ToApp::Done { text: "Yazdım.".into() }, &["open \"Mesajlar\" at \"sms:0532&body=Bundan%20sonra%20Teams'ten%20yaz\"".into(), "open \"Harita\" at \"maps://?q=ev\"".into()], Vec::new());
        assert_eq!(by_link.written, ["sms:0532&body=Bundan sonra Teams'ten yaz"]);
        // a question about an app alone names nobody, and neither does a page of a shop
        assert_eq!((asked("WhatsApp", "Gönder"), asked("Fatma Hanım Çiçekçilik, Safari", "Öde")), (None, None));
        assert_eq!(super::turn("Son mesajı oku", &ToApp::Answer { text: "Bundan sonra bankan Örnek Banka.".into() }, &[], Vec::new()).result, "Answered.");
    }
}
