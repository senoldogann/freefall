//! What the agent needs around it: a phone, and somebody who thinks. `Phone` and `Brain` are the real ones. A test brings a
//! simulated phone and a script, and everything between them is the same.

use std::future::Future;
use std::time::Duration;

use crate::abilities::{self, Chosen, Swept, SwitchPlace, Trouble};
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

/// Each of these does what the method of the same name does on `Phone`.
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
    /// Reads the screen in front without its secrets. Overridden by `BridgeDevice` so the whole AX tree walk and secret
    /// redaction happen locally on the phone in one round trip.
    fn read_front(&self, owner: &str, last: &Screen) -> impl Future<Output = Result<Screen, AxError>> {
        async move { Ok(crate::agent::shown(self, crate::ax::read_front(self.eyes(), &last.skeleton).await?, owner)) }
    }
    /// Looks once. Whoever waits for something looks again himself, unless the phone waits for him (`BridgeDevice`).
    fn look(&self, owner: &str, last: &Screen, _wait: Wait) -> impl Future<Output = Result<Looked, AxError>> {
        async move { Ok(Looked { screen: self.read_front(owner, last).await?, is_still: false }) }
    }
    /// Does something and returns whether it was done, and with a phone that waits by itself also the page as soon as it has changed.
    fn act(&self, object: ObjectRef, act: Act, _owner: &str, _last: &Screen, _quiet: Duration) -> impl Future<Output = Result<(bool, Option<Looked>), AxError>> {
        async move { Ok((crate::ax::act(self.eyes(), object, act).await?, None)) }
    }
    /// Reads on from the page `now`, page by page.
    fn read_on(&mut self, owner: &str, now: Screen, direction: Direction, pages: usize, most: usize) -> impl Future<Output = Result<Pages, PhoneError>> {
        crate::watch::read_on(self, owner, now, direction, pages, most)
    }
    /// Opens an app and returns when it is in front.
    fn go_to(&mut self, bundle_id: &str, link: Option<&str>) -> impl Future<Output = Result<(), PhoneError>> {
        async move {
            let process = self.open(bundle_id, link).await?;
            crate::watch::arrive(self, process).await;
            Ok(())
        }
    }
    /// Reads what iOS has laid over an app (Control Center or Notifications). Overridden by `BridgeDevice` for one round trip.
    fn read_panel(&self, owner: &str, panel: Place) -> impl Future<Output = Result<Option<Screen>, AxError>> {
        async move { crate::agent::scan_panel(self, owner, panel).await }
    }
    /// Closes apps in the app switcher. Overridden by `BridgeDevice` for one round trip, as is the next one.
    fn close_apps(&mut self, chosen: &Chosen) -> impl Future<Output = Result<Swept, Trouble>> {
        abilities::sweep(chosen, self, abilities::LONGEST)
    }
    /// Turns a switch and goes back to where the owner was.
    fn turn(&mut self, place: &SwitchPlace, is_on: bool) -> impl Future<Output = Result<(), Trouble>> {
        abilities::turn_at(place, is_on, self)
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
    fn take_back(&mut self, typing: Self::Typing) -> impl Future<Output = Result<(), PhoneError>>;
    fn let_go(&mut self);
    fn press_return(&mut self) -> impl Future<Output = Result<(), PhoneError>>;
    /// A small JPEG of the screen.
    fn picture(&mut self) -> impl Future<Output = Result<Vec<u8>, PhoneError>>;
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
        let root = self.root().await?;
        let page = crate::ax::read_under(self.eyes(), root, &last.skeleton).await?;
        self.know(&page.bundle_id, root.pid);
        Ok(crate::agent::shown(self, page, owner))
    }

    async fn go_to(&mut self, bundle_id: &str, link: Option<&str>) -> Result<(), PhoneError> {
        // the home screen is always there to be read, and an app that is sent to a page still shows the one from before
        if bundle_id == HOME_SCREEN || link.is_some() {
            let process = self.open(bundle_id, link).await?;
            crate::watch::arrive(self, process).await;
            return Ok(());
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

    async fn apps(&mut self) -> Result<Vec<App>, PhoneError> {
        self.apps().await
    }

    async fn open(&mut self, bundle_id: &str, link: Option<&str>) -> Result<i64, PhoneError> {
        self.open(bundle_id, link).await
    }

    async fn touch(&mut self, spot: Spot, hold: Duration) -> Result<(), PhoneError> {
        self.is_reached().await?;
        self.touch(spot, hold).await
    }

    async fn drag(&mut self, start: Spot, end: Spot, time: Duration) -> Result<(), PhoneError> {
        self.is_reached().await?;
        self.drag(start, end, time).await
    }

    async fn slide(&mut self, start: Spot, end: Spot) -> Result<(), PhoneError> {
        self.is_reached().await?;
        self.slide(start, end).await
    }

    fn prepare_typing(&mut self, text: &str) -> impl Future<Output = Result<Typing, PhoneError>> + use<> {
        self.prepare_typing(text)
    }

    async fn paste(&mut self, typing: Typing, field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        if let Err(error) = self.is_reached().await {
            typing.take_back().await?;
            return Err(error);
        }
        self.paste(typing, field, text).await
    }

    async fn take_back(&mut self, typing: Typing) -> Result<(), PhoneError> {
        typing.take_back().await.map(drop)
    }

    fn let_go(&mut self) {
        self.let_go();
    }

    async fn press_return(&mut self) -> Result<(), PhoneError> {
        self.is_reached().await?;
        self.press_return().await
    }

    async fn picture(&mut self) -> Result<Vec<u8>, PhoneError> {
        self.arrives().await?;
        self.small_picture().await
    }

    async fn perform(&mut self, command: &Command) -> Result<bool, PhoneError> {
        // what iOS itself does, it does whichever app is in front
        self.arrives().await.ok();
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
pub trait Mind {
    fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> impl Future<Output = Result<(), BrainError>>;
    /// `None` when the answer is over.
    fn next_line(&mut self) -> impl Future<Output = Result<Option<String>, BrainError>>;
}

impl Mind for Brain {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.ask(message, picture).await
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        self.next_line().await
    }
}
