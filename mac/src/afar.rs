//! A phone that nobody can enter now, because it is on mobile data and iOS opens its door on a Wi-Fi only. Its owner still speaks to
//! the app, which calls this Mac by itself (`crate::bell`), so everything that needs no screen goes on: questions, alarms,
//! reminders, the calendar, the weather and what is planned.

use std::time::Duration;

use futures_util::future::BoxFuture;

use crate::abilities::{Deed, Work};
use crate::ax::{AxError, Element, ObjectRef, Request, Response, Translator};
use crate::bridge::{BridgeDevice, Pump};
use crate::core::action::{self, Action};
use crate::core::command::Command;
use crate::core::conceal::Concealed;
use crate::core::layout::Installed;
use crate::language::{Both, both};
use crate::phone::{self, Phone, PhoneError, Spot};
use crate::ports::Device;

/// What the owner is told about anything that needs the screen.
pub const FOR_OWNER: Both = both(
    "Bunun için ekrana dokunmam gerekiyor. iOS beni içeri ancak telefon bir Wi-Fi'a bağlıyken alıyor; bağlanınca yeniden söyle.",
    "I have to touch the screen for that. iOS only lets me in while the phone is on some Wi-Fi. Tell me again once it is.",
);

/// The same about a job that was begun while the phone was in reach. The app says it in these words, too.
pub const GOES_ON_LATER: Both = both("Ekrana şu an ulaşamıyorum. Ulaşınca kaldığım yerden devam ederim.", "I can't reach the screen right now. I'll go on where I left off once I can.");

/// The phone, a phone reached via its own local loopback tunnel (`Bridge`), or nobody in its place.
pub enum Reach<'a> {
    Here(&'a mut Phone),
    Bridge(&'a mut BridgeDevice, &'a mut Pump),
    Afar,
}

impl Reach<'_> {
    /// The same for whoever needs it only for a while.
    pub fn again(&mut self) -> Reach<'_> {
        match self {
            Self::Here(phone) => Reach::Here(phone),
            Self::Bridge(device, pump) => Reach::Bridge(device, pump),
            Self::Afar => Reach::Afar,
        }
    }
    /// From afar only the app can tell, and it passes nothing on that is said to a locked phone unless the owner allows that.
    pub async fn is_locked(&mut self) -> Result<bool, PhoneError> {
        match self {
            Self::Here(phone) => phone.is_locked().await,
            Self::Bridge(..) | Self::Afar => Ok(false),
        }
    }

    /// The same for whoever has to know it while the phone is at something.
    pub fn asks_lock(&self) -> AsksLock {
        match self {
            Self::Here(phone) => {
                let route = phone.way().clone();
                Box::new(move || Box::pin(phone::is_locked(route.clone())))
            }
            Self::Bridge(..) | Self::Afar => Box::new(|| Box::pin(std::future::ready(Ok(false)))),
        }
    }
}

/// Finds out whether the phone is locked, each time anew. It holds the way to the phone open, so nobody keeps it.
pub type AsksLock = Box<dyn Fn() -> BoxFuture<'static, Result<bool, PhoneError>> + Send + Sync>;

/// Whether this line needs nothing but the app and this Mac. Another app is opened by ours, and to look is to read what the lines before
/// came to.
pub fn works_without_screen(action: &Action) -> bool {
    copied(action).is_some() || matches!(action, Action::Open { .. } | Action::Find { .. } | Action::Order(..) | Action::Web(_) | Action::Help(..) | Action::Schedule { .. } | Action::Unschedule(_) | Action::PausePlan { .. } | Action::Look | Action::Answer(_) | Action::Done(_) | Action::Fail(_))
}

/// The same of all lines of a known way. One that nobody understands may need anything.
pub fn work_without_screen(lines: &[String]) -> bool {
    lines.iter().all(|line| action::parse(line).is_ok_and(|action| works_without_screen(&action)))
}

/// The text that is to go on the clipboard, which our app can do as well.
pub fn copied(action: &Action) -> Option<&str> {
    match action {
        Action::Deed(Deed { work: Work::Tell(Command::Copy(text)), .. }) => Some(text),
        _ => None,
    }
}

/// Stands in for a phone that is out of reach.
pub struct Afar;

/// Eyes that see nothing.
pub struct Shut;

impl Translator for Shut {
    async fn ask(&self, _request: Request) -> Result<Response, AxError> {
        Err(AxError::Closed)
    }
}

/// The agent asks for none of these as long as nothing is in reach, so whoever gets this answer asked without looking.
impl Device for Afar {
    type Eyes = Shut;
    type Typing = ();

    fn is_in_reach(&self) -> bool {
        false
    }

    fn eyes(&self) -> &Shut {
        &Shut
    }

    async fn reopen_eyes(&mut self) -> Result<(), PhoneError> {
        Err(PhoneError::OutOfReach)
    }

    fn conceal(&self, elements: Vec<Element>, _may_show_codes: bool) -> Concealed {
        Concealed { elements, has_secret: false, has_masked_number: false, accounts: Vec::new() }
    }

    fn is_secret(&self, _field: ObjectRef) -> bool {
        true
    }

    fn hide(&self, _field: ObjectRef, _text: &str) {}

    async fn open(&mut self, _bundle_id: &str, _link: Option<&str>) -> Result<i64, PhoneError> {
        Err(PhoneError::OutOfReach)
    }

    async fn touch(&mut self, _spot: Spot, _hold: Duration) -> Result<(), PhoneError> {
        Err(PhoneError::OutOfReach)
    }

    async fn drag(&mut self, _start: Spot, _end: Spot, _time: Duration) -> Result<(), PhoneError> {
        Err(PhoneError::OutOfReach)
    }

    async fn slide(&mut self, _start: Spot, _end: Spot) -> Result<(), PhoneError> {
        Err(PhoneError::OutOfReach)
    }

    fn prepare_typing(&mut self, _text: &str) -> impl Future<Output = Result<(), PhoneError>> + use<> {
        std::future::ready(Err(PhoneError::OutOfReach))
    }

    async fn paste(&mut self, _typing: (), _field: ObjectRef, _text: &str) -> Result<(), PhoneError> {
        Err(PhoneError::OutOfReach)
    }

    async fn take_back(&mut self, _typing: ()) -> Result<(), PhoneError> {
        Ok(())
    }

    fn let_go(&mut self) {}

    async fn press_return(&mut self) -> Result<(), PhoneError> {
        Err(PhoneError::OutOfReach)
    }

    async fn picture(&mut self) -> Result<Vec<u8>, PhoneError> {
        Err(PhoneError::OutOfReach)
    }

    async fn perform(&mut self, _command: &Command) -> Result<bool, PhoneError> {
        Err(PhoneError::OutOfReach)
    }

    async fn home_screen(&mut self) -> Result<(plist::Value, Vec<Installed>), PhoneError> {
        Err(PhoneError::OutOfReach)
    }

    async fn arrange(&mut self, _layout: plist::Value) -> Result<(), PhoneError> {
        Err(PhoneError::OutOfReach)
    }
}
