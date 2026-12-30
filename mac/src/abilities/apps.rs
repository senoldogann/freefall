//! Closing apps, as the owner would in the app switcher, and removing them.

use std::collections::HashSet;
use std::time::Duration;

use tokio::time::Instant;

use super::{Ability, Deed, Lines, Saying, Trouble, Work, spoken};
use crate::ax::{self, Act, AxError, ObjectRef};
use crate::core::action::all_quoted;
use crate::core::catalog::{App, Catalog};
use crate::core::command::{Command, Place};
use crate::core::guard::{OWN, Risk};
use crate::core::screen::HOME_SCREEN;
use crate::ports::Device;

pub const CLOSE: Ability = Ability {
    verb: "close",
    manual: &[("close \"App\" \"App\"", "close apps; also: close all, or close all but \"App\"")],
    read: |rest| Which::read(rest).map(|which| Deed { doing: which.doing(), work: Work::Close(which), done: String::new(), risk: None }),
    sayings: &[
        Saying { said: spoken(&["Uygulamaları kapat", "Uygulamalarımı kapat", "Uygulamaların hepsini kapat", "Uygulamaların tümünü kapat", "Uygulamaları temizle", "Her şeyi kapat"], &["close apps", "close everything", "quit apps", "quit everything", "kill apps", "kill everything", "shut apps", "shut everything", "close apps that are", "close apps that I have", "close apps I have", "quit apps that are", "quit apps that I have", "quit apps I have", "kill apps that are", "kill apps that I have", "kill apps I have", "shut apps that are", "shut apps that I have", "shut apps I have", "close everything that's", "close everything that is", "close everything that I have", "close everything I have", "quit everything that's", "quit everything that is", "quit everything that I have", "quit everything I have", "kill everything that's", "kill everything that is", "kill everything that I have", "kill everything I have", "shut everything that's", "shut everything that is", "shut everything that I have", "shut everything I have", "close apps on phone", "close apps on iphone", "close down apps", "shut down apps"]), lines: Lines::Same(&["close all"]) },
        Saying { said: spoken(&["*'den başka uygulamaları kapat", "* dışındaki uygulamaları kapat", "* hariç uygulamaları kapat"], &["close apps except *", "close everything except *", "close apps but *", "close everything but *", "close apps except for *", "close everything except for *", "close apps other than *", "close everything other than *", "kill apps except *", "kill apps but *", "kill everything except *", "kill everything but *", "shut apps except *", "shut apps but *", "shut everything except *", "shut everything but *", "quit apps except *", "quit apps but *", "quit everything except *", "quit everything but *"]), lines: Lines::Same(&["close all but \"*1\""]) },
        Saying { said: spoken(&["* uygulamasını kapat", "*'i kapat"], &["close *", "close * app", "quit *", "quit * app", "kill *", "kill * app", "shut *", "shut * app", "shut down *"]), lines: Lines::Same(&["close \"*1\""]) },
    ],
    fillers: spoken(
        &["tum", "butun", "acik", "olan", "kalan", "arka", "planda", "plandaki", "arkaplandaki", "arkaplanda", "calisan", "telefondaki", "telefonumdaki", "telefonda", "telefonumda", "su", "an", "anda"],
        &["the", "my", "all", "of", "open", "running", "background", "in", "currently"],
    ),
};

pub const UNINSTALL: Ability = Ability {
    verb: "uninstall",
    manual: &[("uninstall \"App\"", "remove an app from the phone, with all it keeps")],
    read: |rest| match &all_quoted(rest)[..] {
        [name] => Some(Deed { work: Work::Uninstall(name.clone()), doing: say!("{name} kaldırılıyor", "Removing {name}"), done: say!("{name} telefondan kaldırıldı.", "{name} is gone from the phone."), risk: Some((Risk::Delete, say!("{name} uygulamasını ve verilerini kaldır", "Remove {name} and its data"))) }),
        _ => None,
    },
    sayings: &[Saying { said: spoken(&["* uygulamasını sil", "* uygulamasını kaldır", "* uygulamasını telefondan sil", "* uygulamasını telefondan kaldır"], &["uninstall *", "uninstall * app", "delete * app", "remove * app", "delete * app from phone", "remove * app from phone"]), lines: Lines::Same(&["uninstall \"*1\""]) }],
    fillers: spoken(&[], &["the", "my"]),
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
            Self::Only(names) => say!("{} kapatılıyor", "Closing {}", names.join(", ")),
            Self::AllBut(_) => say!("Uygulamalar kapatılıyor", "Closing apps"),
        }
    }
}

/// So long the app switcher may take to appear.
const TIME_TO_APPEAR: Duration = Duration::from_millis(2500);
/// The same where something that lies over the app may be why it does not. On the phone all of closing one app took 2.5 s, 1.2 s of it for
/// opening the app and for the finger (2026-12-25), so the app switcher is hardly ever later than this. If it is, that costs a second try.
const TIME_TO_APPEAR_AT_FIRST: Duration = Duration::from_secs(1);
/// Nobody has so many apps open that this is not enough.
const LONGEST: Duration = Duration::from_secs(30);
/// A card that was closed is still flying away for so long, and one that comes to the middle is still on its way.
const FLIGHT: Duration = Duration::from_millis(260);
/// Between two looks at whether there is anything to see yet.
const BETWEEN_LOOKS: Duration = Duration::from_millis(60);

/// Where the cards lie, in parts of the width of the screen: the one in the middle, the one behind it to the left, and to the right
/// the app that was in front last. iOS closes the first two; the last one has to come to the middle for that.
const PLACES: [f64; 3] = [0.5, 0.14, 0.91];
const RIGHT: usize = 2;
const HEIGHT: f64 = 0.47;

/// An app in the app switcher.
#[derive(Debug, Clone, PartialEq)]
struct Card {
    app: String,
    object: ObjectRef,
    /// Which of the `PLACES` it is at.
    place: usize,
}

/// The cards that can be reached now. iOS calls each of them "card:", its app and its window, and tells of none that is not asked for.
async fn cards<D: Device>(phone: &D, (width, height): (f64, f64)) -> Result<Vec<Card>, AxError> {
    let look = async |place: usize| {
        let Some(object) = ax::at(phone.eyes(), (PLACES[place] * width, HEIGHT * height)).await? else { return Ok(None) };
        match ax::look_at(phone.eyes(), object).await {
            Err(AxError::Refused { .. }) => Ok(None),
            element => Ok::<_, AxError>(element?.identifier.strip_prefix("card:").and_then(|rest| rest.split(':').next()).map(|app| Card { app: app.to_owned(), object, place })),
        }
    };
    let (middle, left, right) = tokio::join!(look(0), look(1), look(RIGHT));
    // one that is wide enough is at two of the places
    let mut known = HashSet::new();
    Ok([middle?, left?, right?].into_iter().flatten().filter(|card| known.insert(card.object)).collect())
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
    // the card of the one app he looks at is the first one already
    let is_first = matches!(which, Which::Only(_)) && apps == [before.as_str()];
    if matches!(which, Which::Only(_)) && !is_first {
        // then its card is the first one, however many are open
        for app in &apps {
            phone.open(app, None).await?;
        }
    }
    phone.perform(&Command::Show(Place::Apps)).await?;
    let enough = if matches!(which, Which::Only(_)) { apps.len() } else { usize::MAX };
    let mut swept = sweep(phone, &is_wanted, enough, if is_first { TIME_TO_APPEAR_AT_FIRST } else { TIME_TO_APPEAR }).await;
    // below Control Center and the notifications it is called the app in front, too. Opening it takes away what lies over it
    if is_first && matches!(swept, Err(Trouble::Refused(_)) | Ok(Swept { closed: 0, left: 0 })) {
        phone.open(&before, None).await?;
        phone.perform(&Command::Show(Place::Apps)).await?;
        swept = sweep(phone, &is_wanted, enough, TIME_TO_APPEAR).await;
    }
    // nobody wants to be left in the app switcher, whatever came of it
    let back = if matches!(which, Which::AllBut(_)) || is_wanted(&before) { HOME_SCREEN } else { &before };
    phone.open(back, None).await?;
    let Swept { closed, left } = swept?;
    let all = names.join(", ");
    match (which, closed, left) {
        (_, 0, 1..) => Err(Trouble::Refused("the app switcher shows them, but they did not close; push their cards up on the screen".into())),
        (_, closed, left @ 1..) => Ok(say!("{closed} uygulamayı kapattım, {left} tanesi açık kaldı.", "Apps closed: {closed}. Still open: {left}.")),
        (Which::AllBut(_), 0, _) => Ok(say!("Açık uygulama yoktu.", "No app was open.")),
        (Which::AllBut(_), 1, _) => Ok(say!("Açık olan tek uygulamayı kapattım.", "I closed the only open app.")),
        (Which::AllBut(_), closed, _) => Ok(say!("{closed} uygulamayı kapattım.", "I closed {closed} apps.")),
        (Which::Only(_), 0, _) => Err(Trouble::Refused(format!("no card of {all} was found, so it was not closed"))),
        (Which::Only(_), ..) => Ok(say!("{all} kapandı.", "Closed: {all}.")),
    }
}

/// How many apps were closed, and how many cards are there still.
struct Swept {
    closed: usize,
    left: usize,
}

/// Closes the cards until none that is wanted is left, or until so many apps are closed: two at a time where two can be reached, and
/// then on to those further back.
async fn sweep<D: Device>(phone: &mut D, is_wanted: &impl Fn(&str) -> bool, enough: usize, time_to_appear: Duration) -> Result<Swept, Trouble> {
    let root = ax::front_app(phone.eyes()).await?;
    let frame = ax::look_at(phone.eyes(), root).await?.frame;
    let start = Instant::now();
    let mut closed: HashSet<String> = HashSet::new();
    let (mut passed, mut missed): (HashSet<String>, HashSet<String>) = (HashSet::new(), HashSet::new());
    let mut has_opened = false;
    loop {
        let cards = cards(phone, (frame.width, frame.height)).await?;
        if cards.is_empty() && !has_opened && start.elapsed() < time_to_appear {
            tokio::time::sleep(BETWEEN_LOOKS).await;
            continue;
        }
        if cards.is_empty() && !has_opened {
            return Err(Trouble::Refused("the app switcher did not open, so nothing was closed; try it once more".into()));
        }
        has_opened = true;
        if start.elapsed() > LONGEST {
            break;
        }
        let wanted: Vec<&Card> = cards.iter().filter(|card| is_wanted(&card.app)).collect();
        let near: Vec<&Card> = wanted.iter().copied().filter(|card| card.place != RIGHT).collect();
        if !near.is_empty() {
            for (card, did) in near.iter().zip(futures_util::future::join_all(near.iter().map(|card| act(phone, card.object, Act::PageDown))).await) {
                if did? { closed.insert(card.app.clone()) } else { missed.insert(card.app.clone()) };
            }
            if closed.len() >= enough {
                break;
            }
        } else if let Some(front) = wanted.first() {
            act(phone, front.object, Act::ScrollToVisible).await?;
        } else {
            // what lies further back comes to the middle, until nothing new does
            let next = cards.iter().find(|card| card.place == 1).or_else(|| cards.iter().find(|card| card.place == RIGHT));
            let Some(next) = next.filter(|card| passed.insert(card.app.clone())) else { break };
            act(phone, next.object, Act::ScrollToVisible).await?;
        }
        tokio::time::sleep(FLIGHT).await;
    }
    Ok(Swept { closed: closed.len(), left: missed.difference(&closed).count() })
}

/// Whether it did that. A card that has gone meanwhile did not.
async fn act<D: Device>(phone: &D, object: ObjectRef, act: Act) -> Result<bool, AxError> {
    match ax::act(phone.eyes(), object, act).await {
        Err(AxError::Refused { .. }) => Ok(false),
        did => did,
    }
}

/// The app that goes, or why none does. The whole name in the question must identify just one app.
pub fn removable<'a>(name: &str, catalog: &'a Catalog) -> Result<&'a App, String> {
    let mut matches = catalog.exactly_called(name);
    let app = matches.next().ok_or_else(|| match catalog.find(name) {
        Some(near) => {
            let own = catalog.name(&near.bundle_id).unwrap_or(&near.name);
            format!("there is no app called {name}, only {own}; if the owner means that one, write uninstall \"{own}\"")
        }
        None => format!("there is no app called {name}"),
    })?;
    if matches.any(|other| other.bundle_id != app.bundle_id) {
        return Err(format!("there are several apps called {name}; the owner has to remove it by hand"));
    }
    if app.bundle_id == OWN {
        return Err("Freefall does not remove itself".into());
    }
    Ok(app)
}

pub async fn uninstall<D: Device>(name: &str, phone: &mut D, catalog: &Catalog) -> Result<(), Trouble> {
    let app = removable(name, catalog).map_err(Trouble::Refused)?;
    phone.perform(&Command::Uninstall(app.bundle_id.clone())).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(bundle_id: &str, name: &str) -> App {
        App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() }
    }

    #[test]
    fn removal_name_requires_a_unique_full_identity() {
        let catalog = Catalog::new(vec![app("org.example.one", "Example Notebook")]);
        assert_eq!(removable("example notebook", &catalog).map(|app| app.bundle_id.as_str()), Ok("org.example.one"));
        assert!(removable("Example", &catalog).is_err_and(|why| why.contains("only Example Notebook")));
        assert!(removable("Missing", &catalog).is_err());
    }

    #[test]
    fn removal_name_refuses_equal_labels_in_either_order() {
        let first = app("org.example.one", "Example Notebook");
        let second = app("org.example.two", "Example Notebook");
        for entries in [vec![first.clone(), second.clone()], vec![second, first]] {
            let catalog = Catalog::new(entries);
            assert!(removable("Example Notebook", &catalog).is_err());
        }
    }

    #[test]
    fn removal_name_refuses_overlapping_catalog_and_display_labels() {
        let first = app("com.apple.Preferences", "Example Settings");
        let second = app("org.example.one", "Ayarlar");
        for entries in [vec![first.clone(), second.clone()], vec![second, first]] {
            let catalog = Catalog::new(entries);
            assert!(removable("Ayarlar", &catalog).is_err());
        }
    }

    #[test]
    fn own_identity_stays_protected_under_a_different_display_name() {
        let catalog = Catalog::new(vec![App { bundle_id: OWN.into(), name: "Example Assistant".into(), schemes: Vec::new() }]);
        assert_eq!(removable("example assistant", &catalog), Err("Freefall does not remove itself".into()));
    }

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
