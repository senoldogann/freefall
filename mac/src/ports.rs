//! What the agent needs around it: a phone, and somebody who thinks. `Phone` and `Brain` are the real ones. A test brings a
//! simulated phone and a script, and everything between them is the same.

use std::future::Future;
use std::time::Duration;

use tokio::sync::watch;

use crate::ax::session::Session;
use crate::ax::{Act, AxError, Element, ObjectRef, Translator};
use crate::brain::{Brain, BrainError};
use crate::core::action::Direction;
use crate::core::catalog::App;
use crate::core::command::{Command, Place};
use crate::core::conceal::Concealed;
use crate::core::layout::Installed;
use crate::core::screen::{HOME_SCREEN, Screen};
use crate::phone::{Phone, PhoneError, Spot, Typing};
use crate::watch::{Looked, Pages, Wait};

/// Most of these do what the method of the same name does on `Phone`; `picture` takes the small JPEG, and `look`, `act`,
/// `read_on`, `read_front` and `read_panel` are the reading side that only the device and its far form have.
pub trait Device: Sized {
    type Eyes: Translator;
    /// A text on its way into a field. It has to end in `paste` or `take_back`.
    type Typing;

    /// Whether anything can be seen or pressed. If not, only our own app hears what is to be done (`crate::afar`).
    fn is_in_reach(&self) -> bool;
    fn eyes(&self) -> &Self::Eyes;
    fn reopen_eyes(&mut self) -> impl Future<Output = Result<(), PhoneError>>;
    fn conceal(&self, elements: Vec<Element>, may_show_codes: bool) -> Concealed;
    fn is_secret(&self, field: ObjectRef) -> bool;
    /// From now on nobody who reads the screen sees what stands in this field, nor this text wherever else a page shows it.
    fn hide(&self, field: ObjectRef, text: &str);
    /// Reads the screen in front without its secrets. Overridden by `BridgeDevice` so the whole AX tree walk and secret
    /// redaction happen locally on the phone in one round trip.
    fn read_front(&self, owner: &str, last: &Screen) -> impl Future<Output = Result<Screen, AxError>> {
        async move { Ok(crate::agent::shown(self, crate::ax::read_front(self.eyes(), &last.skeleton).await?, owner)) }
    }
    /// Looks once. Whoever waits for something looks again himself, unless the phone waits for him (`BridgeDevice`).
    fn look(&self, owner: &str, last: &Screen, _wait: Wait) -> impl Future<Output = Result<Looked, AxError>> {
        async move { Ok(Looked { screen: self.read_front(owner, last).await?, is_still: false }) }
    }
    /// The same for whoever needs a picture of the page as well, which is made between two looks that agree. With `ForRestSince` the first of them is `last`, and whoever asks has seen to it
    /// that a picture of that page may be made (`watch::may_be_pictured`). There is none if the page went on meanwhile, or if it could not be made.
    fn look_and_picture(&self, owner: &str, last: &Screen, wait: Wait) -> impl Future<Output = Result<(Looked, Option<Vec<u8>>), AxError>> {
        async move {
            if !matches!(wait, Wait::ForRestSince(_)) {
                return Ok((self.look(owner, last, wait).await?, None));
            }
            let (screen, picture) = crate::watch::pictured(self, self.read_front(owner, last), |screen| crate::watch::is_unmoved(last, screen)).await?;
            Ok((Looked { screen, is_still: false }, picture))
        }
    }
    /// Does something and returns whether it was done, and with a phone that waits by itself also the page as soon as it has changed.
    fn act(&self, object: ObjectRef, act: Act, _owner: &str, _last: &Screen, _quiet: Duration) -> impl Future<Output = Result<(bool, Option<Looked>), AxError>> {
        async move { Ok((crate::ax::act(self.eyes(), object, act).await?, None)) }
    }
    /// Turns a wheel, slider or stepper that shows `from` until it shows `wanted`, and returns what it shows in the end.
    fn turn(&self, object: ObjectRef, from: &str, wanted: &str) -> impl Future<Output = Result<String, AxError>> {
        crate::watch::turn(self.eyes(), object, from, wanted)
    }
    /// Reads on from the page `now`, page by page.
    fn read_on(&mut self, owner: &str, now: Screen, direction: Direction, pages: usize, most: usize, end: Option<ObjectRef>) -> impl Future<Output = Result<Pages, PhoneError>> {
        crate::watch::read_on(self, owner, now, direction, pages, most, end)
    }
    /// Opens an app and returns when it is in front, or with `NotInFront` after a while if something else is.
    fn go_to(&mut self, bundle_id: &str, link: Option<&str>) -> impl Future<Output = Result<(), PhoneError>> {
        async move {
            let process = self.open(bundle_id, link).await?;
            crate::watch::wait_for_front(self, process).await
        }
    }
    /// Reads what iOS has laid over an app (Control Center or Notifications). Overridden by `BridgeDevice` for one round trip.
    fn read_panel(&self, owner: &str, panel: Place) -> impl Future<Output = Result<Option<Screen>, AxError>> {
        async move { crate::agent::scan_panel(self, owner, panel).await }
    }
    /// What apps the phone has. Asked only when a name is not in the catalog: it takes a second.
    fn apps(&mut self) -> impl Future<Output = Result<Vec<App>, PhoneError>> {
        async { Err(PhoneError::OutOfReach) }
    }
    fn open(&mut self, bundle_id: &str, link: Option<&str>) -> impl Future<Output = Result<i64, PhoneError>>;
    fn touch(&mut self, spot: Spot, hold: Duration) -> impl Future<Output = Result<(), PhoneError>>;
    fn drag(&mut self, start: Spot, end: Spot, time: Duration) -> impl Future<Output = Result<(), PhoneError>>;
    /// A finger from here to there that slows down and rests before it lifts, so the page does not roll on.
    fn slide(&mut self, start: Spot, end: Spot) -> impl Future<Output = Result<(), PhoneError>>;
    fn prepare_typing(&mut self, text: &str) -> impl Future<Output = Result<Self::Typing, PhoneError>> + use<Self>;
    fn paste(&mut self, typing: Self::Typing, field: ObjectRef, text: &str) -> impl Future<Output = Result<(), PhoneError>>;
    /// Has our app fill a field from its vault, where it is that app that thinks. Everywhere else there is no vault.
    fn fill(&mut self, _field: ObjectRef, _entry: &str, _part: &str) -> impl Future<Output = Result<(), PhoneError>> {
        async { Err(PhoneError::OutOfReach) }
    }
    /// Writes `text` with the whole account number in the place of its mask, for each of these handles (`core::numbers`). Only whoever has read
    /// the number has it, and where nobody has, nothing is written.
    fn write_numbers(&mut self, _field: ObjectRef, _text: &str, _ids: &[u64]) -> impl Future<Output = Result<(), PhoneError>> {
        async { Err(PhoneError::NotTyped) }
    }
    fn take_back(&mut self, typing: Self::Typing) -> impl Future<Output = Result<(), PhoneError>>;
    fn let_go(&mut self);
    fn press_return(&mut self) -> impl Future<Output = Result<(), PhoneError>>;
    /// A small JPEG of the screen. The page may be read meanwhile.
    fn picture(&self) -> impl Future<Output = Result<Vec<u8>, PhoneError>>;
    fn perform(&mut self, command: &Command) -> impl Future<Output = Result<bool, PhoneError>>;
    fn home_screen(&mut self) -> impl Future<Output = Result<(plist::Value, Vec<Installed>), PhoneError>>;
    fn arrange(&mut self, layout: plist::Value) -> impl Future<Output = Result<(), PhoneError>>;
}

impl Device for Phone {
    type Eyes = Session;
    type Typing = Typing;

    fn is_in_reach(&self) -> bool {
        true
    }

    fn eyes(&self) -> &Session {
        self.eyes()
    }

    async fn read_front(&self, owner: &str, last: &Screen) -> Result<Screen, AxError> {
        let page = crate::ax::read_under(self.eyes(), self.root().await?, &last.skeleton).await?;
        Ok(crate::agent::shown(self, page, owner))
    }

    async fn go_to(&mut self, bundle_id: &str, link: Option<&str>) -> Result<(), PhoneError> {
        // the home screen is always there to be read, and an app that is sent to a page still shows the one from before
        if bundle_id == HOME_SCREEN || link.is_some() {
            let process = self.open(bundle_id, link).await?;
            return crate::watch::wait_for_front(self, process).await;
        }
        self.go_to(bundle_id).await
    }

    async fn reopen_eyes(&mut self) -> Result<(), PhoneError> {
        self.reopen_eyes().await
    }

    fn conceal(&self, elements: Vec<Element>, may_show_codes: bool) -> Concealed {
        self.conceal(elements, may_show_codes)
    }

    fn is_secret(&self, field: ObjectRef) -> bool {
        self.is_secret(field)
    }

    fn hide(&self, field: ObjectRef, text: &str) {
        self.hide(field, text);
    }

    async fn write_numbers(&mut self, field: ObjectRef, text: &str, ids: &[u64]) -> Result<(), PhoneError> {
        let whole = self.whole(text, ids).ok_or(PhoneError::NotTyped)?;
        let typing = self.prepare_typing(&whole).await?;
        self.paste(typing, field, &whole).await
    }

    async fn apps(&mut self) -> Result<Vec<App>, PhoneError> {
        self.apps().await
    }

    async fn open(&mut self, bundle_id: &str, link: Option<&str>) -> Result<i64, PhoneError> {
        self.open(bundle_id, link).await
    }

    async fn touch(&mut self, spot: Spot, hold: Duration) -> Result<(), PhoneError> {
        self.be_there().await;
        self.touch(spot, hold).await
    }

    async fn drag(&mut self, start: Spot, end: Spot, time: Duration) -> Result<(), PhoneError> {
        self.be_there().await;
        self.drag(start, end, time).await
    }

    async fn slide(&mut self, start: Spot, end: Spot) -> Result<(), PhoneError> {
        self.be_there().await;
        self.slide(start, end).await
    }

    fn prepare_typing(&mut self, text: &str) -> impl Future<Output = Result<Typing, PhoneError>> + use<> {
        self.prepare_typing(text)
    }

    async fn paste(&mut self, typing: Typing, field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        self.be_there().await;
        self.paste(typing, field, text).await
    }

    async fn take_back(&mut self, typing: Typing) -> Result<(), PhoneError> {
        typing.take_back().await.map(drop)
    }

    fn let_go(&mut self) {
        self.let_go();
    }

    async fn press_return(&mut self) -> Result<(), PhoneError> {
        self.be_there().await;
        self.press_return().await
    }

    async fn picture(&self) -> Result<Vec<u8>, PhoneError> {
        self.be_there().await;
        let (picture, development) = self.small_picture().await?;
        tracing::info!(%development, "picture");
        Ok(picture)
    }

    async fn perform(&mut self, command: &Command) -> Result<bool, PhoneError> {
        self.be_there().await;
        self.perform(command).await
    }

    async fn home_screen(&mut self) -> Result<(plist::Value, Vec<Installed>), PhoneError> {
        self.home_screen().await
    }

    async fn arrange(&mut self, layout: plist::Value) -> Result<(), PhoneError> {
        self.arrange(layout).await
    }
}

/// Answers a message line by line.
impl<M: Mind + ?Sized> Mind for &mut M {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        (**self).ask(message, picture).await
    }

    async fn ask_with_pictures(&mut self, message: &str, pictures: &[&[u8]]) -> Result<(), BrainError> {
        (**self).ask_with_pictures(message, pictures).await
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        (**self).next_line().await
    }

    fn written(&self) -> Option<watch::Receiver<String>> {
        (**self).written()
    }
}

pub trait Mind {
    fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> impl Future<Output = Result<(), BrainError>>;
    /// The same with several pictures. Whoever takes only one says so, so that none is left out without a word.
    fn ask_with_pictures(&mut self, _message: &str, _pictures: &[&[u8]]) -> impl Future<Output = Result<(), BrainError>> {
        async { Err(BrainError::Refused("only one picture can be sent at a time".into())) }
    }
    /// `None` when the answer is over. Whoever stops waiting for it loses nothing: what has come of it is there for the next who asks.
    fn next_line(&mut self) -> impl Future<Output = Result<Option<String>, BrainError>>;
    /// What it has written of the lines nobody has taken yet, while it writes, for whoever says the opening of a long answer before its end.
    fn written(&self) -> Option<watch::Receiver<String>> {
        None
    }
}

impl Mind for Brain {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.ask(message, picture).await
    }

    async fn ask_with_pictures(&mut self, message: &str, pictures: &[&[u8]]) -> Result<(), BrainError> {
        self.ask_with_pictures(message, pictures).await
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        self.next_line().await
    }

    fn written(&self) -> Option<watch::Receiver<String>> {
        self.written()
    }
}
