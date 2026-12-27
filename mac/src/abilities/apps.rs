//! Closing apps, as the owner would in the app switcher, and removing them.

use std::collections::HashSet;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use super::{Ability, Deed, Saying, Trouble, Work};
use crate::ax::{self, Act, AxError, ObjectRef};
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

/// The same by their ids, for whoever does not know what the owner calls them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chosen {
    Only(Vec<String>),
    AllBut(Vec<String>),
}

impl Chosen {
    fn has(&self, app: &str) -> bool {
        match self {
            Self::Only(apps) => apps.iter().any(|wanted| wanted == app),
            // whoever says "all of them" still wants to hear that it is done
            Self::AllBut(apps) => app != OWN && !apps.iter().any(|kept| kept == app),
        }
    }
}

/// So long the app switcher may take to appear.
const TIME_TO_APPEAR: Duration = Duration::from_millis(2500);
/// The same where something that lies over the app may be why it does not. On the phone all of closing one app took 2.5 s, 1.2 s of it for
/// opening the app and for the finger (2026-12-25), so the app switcher is hardly ever later than this. If it is, that costs a second try.
const TIME_TO_APPEAR_AT_FIRST: Duration = Duration::from_secs(1);
/// So long cards are pushed out while every step is answered by itself. Hardly anybody has so many apps open that this is not enough.
pub const LONGEST: Duration = Duration::from_secs(30);
/// The same where all of it is one question to the phone, to which nobody waits longer than `bridge::LONGEST_CALL` for the answer. Opening
/// the services counts, too, and the way home comes after it.
pub const LONGEST_IN_ONE: Duration = Duration::from_secs(14);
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

/// Has them closed, and returns what to tell the owner.
pub async fn close<D: Device>(which: &Which, phone: &mut D, catalog: &Catalog) -> Result<String, Trouble> {
    let (Which::Only(names) | Which::AllBut(names)) = which;
    let find = |name: &String| catalog.find(name).map(|app| app.bundle_id.clone()).ok_or_else(|| Trouble::Refused(format!("there is no app called {name}")));
    let apps = names.iter().map(find).collect::<Result<Vec<_>, _>>()?;
    let chosen = match which {
        Which::Only(_) => Chosen::Only(apps),
        Which::AllBut(_) => Chosen::AllBut(apps),
    };
    if chosen.has(OWN) {
        return Err(Trouble::Refused("Freefall does not close itself".into()));
    }
    let swept = phone.close_apps(&chosen).await?;
    tell(which, &swept)
}

/// What to tell the owner, or whoever thinks if nothing came of it.
fn tell(which: &Which, swept: &Swept) -> Result<String, Trouble> {
    let (Which::Only(names) | Which::AllBut(names)) = which;
    let all = names.join(", ");
    match (which, swept.closed, swept.left) {
        // cards that refuse to go take all the time there is, and somebody else has to find another way
        (_, 0, 1..) => Err(Trouble::Refused("the app switcher shows them, but they did not close; push their cards up on the screen".into())),
        (_, 0, 0) if swept.is_cut_short => Err(Trouble::Refused("there was no time to find them among so many cards, so nothing was closed".into())),
        (_, closed, 0) if swept.is_cut_short => Ok(format!("{closed} uygulamayı kapattım, hepsine bakmaya vaktim yetmedi.")),
        // iOS tells only of the cards that are in reach, so nobody knows how many lie behind them
        (Which::AllBut(_), closed, left) if swept.is_cut_short => Ok(format!("{closed} uygulamayı kapattım, vaktim yetmedi: en az {left} tanesi hâlâ açık.")),
        (_, closed, left @ 1..) => Ok(format!("{closed} uygulamayı kapattım, {left} tanesi açık kaldı.")),
        (Which::AllBut(_), 0, _) => Ok("Açık uygulama yoktu.".into()),
        (Which::AllBut(_), 1, _) => Ok("Açık olan tek uygulamayı kapattım.".into()),
        (Which::AllBut(_), closed, _) => Ok(format!("{closed} uygulamayı kapattım.")),
        (Which::Only(_), 0, _) => Err(Trouble::Refused(format!("no card of {all} was found, so it was not closed"))),
        (Which::Only(_), ..) => Ok(format!("{all} kapandı.")),
    }
}

/// Closes them one by one, no longer than this, and goes back to where the owner was.
pub async fn sweep<D: Device>(chosen: &Chosen, phone: &mut D, longest: Duration) -> Result<Swept, Trouble> {
    let start = Instant::now();
    let root = ax::front_app(phone.eyes()).await?;
    let before = ax::bundle_id(phone.eyes(), root).await?;
    // the card of the one app he looks at is the first one already
    let is_first = matches!(chosen, Chosen::Only(apps) if *apps == [before.as_str()]);
    if let Chosen::Only(apps) = chosen
        && !is_first
    {
        // then its card is the first one, however many are open. Of a long list only as many as fit into half of the time, for they are still
        // to be closed; the cards of the others lie further back and are looked for there
        for app in apps {
            if start.elapsed() > longest / 2 {
                break;
            }
            phone.open(app, None).await?;
        }
    }
    phone.perform(&Command::Show(Place::Apps)).await?;
    let until = start + longest;
    let mut swept = push_out(phone, chosen, if is_first { TIME_TO_APPEAR_AT_FIRST } else { TIME_TO_APPEAR }, until).await;
    // below Control Center and the notifications it is called the app in front, too. Opening it takes away what lies over it
    if is_first && matches!(swept, Err(Trouble::Refused(_)) | Ok(Swept { closed: 0, left: 0, is_cut_short: false })) {
        phone.open(&before, None).await?;
        phone.perform(&Command::Show(Place::Apps)).await?;
        swept = push_out(phone, chosen, TIME_TO_APPEAR, until).await;
    }
    // nobody wants to be left in the app switcher, whatever came of it
    let back = if matches!(chosen, Chosen::AllBut(_)) || chosen.has(&before) { HOME_SCREEN } else { &before };
    phone.open(back, None).await?;
    swept
}

/// What came of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Swept {
    /// How many apps were closed.
    pub closed: usize,
    /// How many of those that were to be closed are known to be there still.
    pub left: usize,
    /// The time was over before all cards were seen.
    pub is_cut_short: bool,
}

/// Closes the cards until none that is wanted is left, or until so many apps are closed: two at a time where two can be reached, and
/// then on to those further back.
async fn push_out<D: Device>(phone: &mut D, chosen: &Chosen, time_to_appear: Duration, until: Instant) -> Result<Swept, Trouble> {
    let enough = if let Chosen::Only(apps) = chosen { apps.len() } else { usize::MAX };
    let root = ax::front_app(phone.eyes()).await?;
    let frame = ax::look_at(phone.eyes(), root).await?.frame;
    let start = Instant::now();
    let mut closed: HashSet<String> = HashSet::new();
    let (mut passed, mut missed): (HashSet<String>, HashSet<String>) = (HashSet::new(), HashSet::new());
    let (mut has_opened, mut is_cut_short) = (false, false);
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
        let wanted: Vec<&Card> = cards.iter().filter(|card| chosen.has(&card.app)).collect();
        if Instant::now() > until {
            missed.extend(wanted.iter().map(|card| card.app.clone()));
            is_cut_short = true;
            break;
        }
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
    let left = match chosen {
        Chosen::Only(apps) if is_cut_short => apps.len().saturating_sub(closed.len()),
        _ => missed.difference(&closed).count(),
    };
    Ok(Swept { closed: closed.len(), left, is_cut_short })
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

    /// Whether the time ran out or not: if nothing was closed, whoever thinks has to hear of it.
    #[test]
    fn nothing_closed_is_never_told_as_done() {
        for which in [Which::AllBut(Vec::new()), Which::Only(vec!["WhatsApp".into()])] {
            for is_cut_short in [false, true] {
                let end = tell(&which, &Swept { closed: 0, left: 1, is_cut_short });
                assert!(matches!(&end, Err(Trouble::Refused(why)) if why.contains("did not close")), "{which:?}, {is_cut_short}: {end:?}");
            }
        }
        let end = tell(&Which::AllBut(Vec::new()), &Swept { closed: 4, left: 2, is_cut_short: true });
        assert_eq!(end.ok().as_deref(), Some("4 uygulamayı kapattım, vaktim yetmedi: en az 2 tanesi hâlâ açık."));
    }
}
