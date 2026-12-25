//! Closing apps, as the owner would in the app switcher, and removing them.

use std::collections::HashSet;
use std::time::Duration;

use tokio::time::Instant;

use super::{Ability, Deed, Saying, Trouble, Work};
use crate::ax::{self, Act, AxError, Element, ObjectRef};
use crate::core::action::all_quoted;
use crate::core::catalog::Catalog;
use crate::core::command::{Command, Place};
use crate::core::guard::{OWN, Risk};
use crate::core::screen::HOME_SCREEN;
use crate::ports::Device;

pub const CLOSE: Ability = Ability {
    verb: "close",
    manual: &[("close \"App\" \"App\"", "close apps; also: close all, or close all but \"App\"")],
    read: |rest| Which::read(rest).map(|which| Deed { doing: which.doing(), work: Work::Close(which), done: String::new(), risk: None }),
    sayings: &[
        Saying { said: &["Uygulamaları kapat", "Uygulamalarımı kapat", "Uygulamaların hepsini kapat", "Uygulamaların tümünü kapat", "Uygulamaları temizle", "Her şeyi kapat"], lines: &["close all"] },
        Saying { said: &["*'den başka uygulamaları kapat", "* dışındaki uygulamaları kapat", "* hariç uygulamaları kapat"], lines: &["close all but \"*1\""] },
        Saying { said: &["* uygulamasını kapat", "*'i kapat"], lines: &["close \"*1\""] },
    ],
    fillers: &["tum", "butun", "acik", "olan", "kalan", "arka", "planda", "plandaki", "arkaplandaki", "arkaplanda", "calisan", "telefondaki", "telefonumdaki", "telefonda", "telefonumda", "su", "an", "anda"],
};

pub const UNINSTALL: Ability = Ability {
    verb: "uninstall",
    manual: &[("uninstall \"App\"", "remove an app from the phone, with all it keeps")],
    read: |rest| match &all_quoted(rest)[..] {
        [name] => Some(Deed { work: Work::Uninstall(name.clone()), doing: format!("{name} kaldırılıyor"), done: format!("{name} telefondan kaldırıldı."), risk: Some((Risk::Delete, format!("{name} uygulamasını ve verilerini kaldır"))) }),
        _ => None,
    },
    sayings: &[Saying { said: &["* uygulamasını sil", "* uygulamasını kaldır", "* uygulamasını telefondan sil", "* uygulamasını telefondan kaldır"], lines: &["uninstall \"*1\""] }],
    fillers: &[],
};

/// Which apps are to be closed, by their names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Which {
    Only(Vec<String>),
    AllBut(Vec<String>),
}

impl Which {
    fn read(rest: &str) -> Option<Self> {
        let names = all_quoted(rest);
        match rest.strip_prefix("all").map(str::trim) {
            Some("") => Some(Self::AllBut(Vec::new())),
            Some(but) if but.starts_with("but") && !names.is_empty() => Some(Self::AllBut(names)),
            None if !names.is_empty() => Some(Self::Only(names)),
            _ => None,
        }
    }

    fn doing(&self) -> String {
        match self {
            Self::Only(names) => format!("{} kapatılıyor", names.join(", ")),
            Self::AllBut(_) => "Uygulamalar kapatılıyor".into(),
        }
    }
}

/// So long the app switcher may take to appear.
const TIME_TO_APPEAR: Duration = Duration::from_millis(2500);
/// Nobody has so many apps open that this is not enough.
const LONGEST: Duration = Duration::from_secs(20);
/// A card that was closed is still flying away for so long.
const FLIGHT: Duration = Duration::from_millis(120);
/// Between two looks at whether there is anything to see yet.
const BETWEEN_LOOKS: Duration = Duration::from_millis(60);

/// An app in the app switcher.
struct Card {
    app: String,
    object: ObjectRef,
    is_in_sight: bool,
}

/// iOS calls each of them "card:", its app and its window (iOS 27.2, SpringBoard).
fn cards(elements: &[Element]) -> Vec<Card> {
    let width = elements.first().map(|root| root.frame.width).unwrap_or_default();
    let card = |element: &Element| {
        let app = element.identifier.strip_prefix("card:")?.split(':').next()?.to_owned();
        let is_in_sight = element.frame.width > 0.0 && (0.0..=width).contains(&element.frame.center().0);
        Some(Card { app, object: element.object, is_in_sight })
    };
    elements.iter().filter_map(card).collect()
}

/// Closes them one by one and goes back to where the owner was. Returns what to tell him.
pub async fn close<D: Device>(which: &Which, phone: &mut D, catalog: &Catalog) -> Result<String, Trouble> {
    let (Which::Only(names) | Which::AllBut(names)) = which;
    let find = |name: &String| catalog.find(name).map(|app| app.bundle_id.clone()).ok_or_else(|| Trouble::Refused(format!("there is no app called {name}")));
    let apps = names.iter().map(find).collect::<Result<Vec<_>, _>>()?;
    let is_wanted = |app: &str| match which {
        Which::Only(_) => apps.iter().any(|wanted| wanted == app),
        // whoever says "all of them" still wants to hear that it is done
        Which::AllBut(_) => app != OWN && !apps.iter().any(|kept| kept == app),
    };
    if matches!(which, Which::Only(_)) && is_wanted(OWN) {
        return Err(Trouble::Refused("Freefall does not close itself".into()));
    }
    let root = ax::front_app(phone.eyes()).await?;
    let before = ax::bundle_id(phone.eyes(), root).await?;
    phone.perform(&Command::Show(Place::Apps)).await?;
    let swept = sweep(phone, &is_wanted).await;
    // nobody wants to be left in the app switcher, whatever came of it
    let back = if matches!(which, Which::AllBut(_)) || is_wanted(&before) { HOME_SCREEN } else { &before };
    phone.open(back, None).await?;
    let Swept { closed, left } = swept?;
    let all = names.join(", ");
    match (which, closed, left) {
        (_, 0, 1..) => Err(Trouble::Refused("the app switcher shows them, but they did not close; push their cards up on the screen".into())),
        (_, closed, left @ 1..) => Ok(format!("{closed} uygulamayı kapattım, {left} tanesi açık kaldı.")),
        (Which::AllBut(_), 0, _) => Ok("Açık uygulama yoktu.".into()),
        (Which::AllBut(_), 1, _) => Ok("Açık olan tek uygulamayı kapattım.".into()),
        (Which::AllBut(_), closed, _) => Ok(format!("{closed} uygulamayı kapattım.")),
        (Which::Only(_), 0, _) => Ok(format!("{all} zaten kapalıydı.")),
        (Which::Only(_), ..) => Ok(format!("{all} kapandı.")),
    }
}

/// How many apps were closed, and how many cards are there still.
struct Swept {
    closed: usize,
    left: usize,
}

/// Closes the cards until none that is wanted is left.
async fn sweep<D: Device>(phone: &mut D, is_wanted: &impl Fn(&str) -> bool) -> Result<Swept, Trouble> {
    let start = Instant::now();
    let mut closed: HashSet<String> = HashSet::new();
    let mut has_opened = false;
    loop {
        let root = ax::front_app(phone.eyes()).await?;
        let elements = match ax::walk(phone.eyes(), root).await {
            // what is just coming or going has nothing to show
            Err(AxError::Refused { .. }) => Vec::new(),
            elements => elements?,
        };
        let cards = cards(&elements);
        has_opened |= !cards.is_empty();
        if !has_opened && start.elapsed() < TIME_TO_APPEAR {
            tokio::time::sleep(BETWEEN_LOOKS).await;
            continue;
        }
        let left: Vec<&Card> = cards.iter().filter(|card| is_wanted(&card.app)).collect();
        let Some(next) = left.first().filter(|_| start.elapsed() < LONGEST) else { return Ok(Swept { closed: closed.len(), left: left.len() }) };
        if !left.iter().any(|card| card.is_in_sight) {
            // iOS makes a card when it comes into sight, and only then it can be closed
            act(phone, next.object, Act::ScrollToVisible).await?;
        }
        for card in left.iter().filter(|card| card.is_in_sight) {
            // to a card this is what a finger does that pushes it up
            if act(phone, card.object, Act::PageDown).await? {
                closed.insert(card.app.clone());
            }
        }
        tokio::time::sleep(FLIGHT).await;
    }
}

/// Whether it did that. A card that has gone meanwhile did not.
async fn act<D: Device>(phone: &D, object: ObjectRef, act: Act) -> Result<bool, AxError> {
    match ax::act(phone.eyes(), object, act).await {
        Err(AxError::Refused { .. }) => Ok(false),
        did => did,
    }
}

pub async fn uninstall<D: Device>(name: &str, phone: &mut D, catalog: &Catalog) -> Result<(), Trouble> {
    let Some(app) = catalog.find(name) else { return Err(Trouble::Refused(format!("there is no app called {name}"))) };
    if app.bundle_id == OWN {
        return Err(Trouble::Refused("Freefall does not remove itself".into()));
    }
    phone.perform(&Command::Uninstall(app.bundle_id.clone())).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_say_which_apps() {
        let list = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        for (line, expected) in [
            ("all", Some(Which::AllBut(Vec::new()))),
            ("all but \"WhatsApp\"", Some(Which::AllBut(list(&["WhatsApp"])))),
            ("\"WhatsApp\" \"Safari\"", Some(Which::Only(list(&["WhatsApp", "Safari"])))),
            ("all but", None),
            ("all of them", None),
            ("WhatsApp", None),
            ("", None),
        ] {
            assert_eq!(Which::read(line), expected, "{line}");
        }
    }
}
