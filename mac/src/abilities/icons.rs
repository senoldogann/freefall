//! Sorting the home screen: apps into folders, out of them, off the pages, and all of it back as it was.

use std::time::Duration;

use tokio::time::Instant;

use super::{Ability, Deed, Lines, Saying, Told, Tools, Trouble, Work, spoken};
use crate::core::action::{all_quoted, quoted};
use crate::core::layout::{Layout, Wanted};
use crate::core::screen::HOME_SCREEN;
use crate::language::{Both, both};
use crate::ports::Device;
use crate::store::Before;

pub const ICONS: Ability = Ability {
    verb: "icons",
    manual: &[
        ("icons", "tell you which apps lie where on the home screen, before you sort them; write nothing after it"),
        ("icons \"Name\" (\"App\" \"App\") \"Name\" (\"App\")", "put apps into folders with these names, all folders in one line. What you leave out stays where it is; if he wants all apps sorted, name every one that is on a page, in 6 to 12 folders with short names in his language. Leave the dock and the App Library alone"),
        ("icons out \"App\"", "take apps out of their folder; also: icons off \"App\" to leave an app only in the App Library, icons back to undo the last change of the home screen"),
    ],
    read: |rest| Wish::read(rest).map(|wish| Deed { doing: wish.doing(), work: Work::Icons(wish), done: String::new(), risk: None }),
    sayings: &[
        Saying {
            said: spoken(
                &[
                "Ana ekrandaki uygulamaları kategorilere ayır", "Ana ekrandaki uygulamaları kategorilere göre ayır", "Ana ekrandaki uygulamaları kategorilere göre ayır ve paketle", "Ana ekranımdaki uygulamaları kategorilere ayır",
                "Ana ekranımdaki uygulamaları kategorilere göre ayır", "Ana ekranımdaki uygulamaları kategorilere göre ayır ve paketle", "Ana ekranımdaki uygulamaları kategorilere göre grupla", "Ana ekranımdaki uygulamaları klasörlere ayır", "Ana ekranımdaki uygulamaları klasörle",
                "Uygulamaları kategorilere ayır", "Uygulamaları kategorilere göre ayır", "Uygulamaları kategorilere göre ayır ve paketle", "Uygulamaları kategorilere göre ayırıp paketle", "Uygulamaları kategorilere göre paketle",
                "Uygulamaları kategorilere göre grupla", "Uygulamaları kategorilere göre düzenle", "Uygulamaları kategorilere göre klasörle", "Uygulamaları kategorilere göre klasörlere ayır", "Uygulamaları klasörlere ayır", "Uygulamaları klasörle",
                "Uygulamalarımı kategorilere ayır", "Uygulamalarımı kategorilere göre ayır", "Uygulamalarımı klasörlere ayır", "Uygulamalarımı grupla", "Uygulamaları grupla", "Ana ekranı kategorilere göre düzenle", "Ana ekranımı kategorilere göre düzenle",
                "Ana ekranımı düzenle", "Ana ekranı düzenle", "Ana ekranımı topla"],
                &["sort home screen", "organize home screen", "sort apps into folders", "organize apps into folders", "group apps into folders", "sort apps by category", "organize apps by category", "tidy up home screen", "clean up home screen"],
            ),
            lines: Lines::Same(&["icons"]),
        },
        Saying { said: spoken(&["Ana ekranı geri al", "Ana ekranımı geri al", "Ana ekranı eski haline getir", "Ana ekranımı eski haline getir", "Ana ekranı eski haline döndür", "Klasörleri geri al", "Ana ekran eski haline dönsün"], &["put home screen back", "put home screen back how it was", "restore home screen", "undo home screen"]), lines: Lines::Same(&["icons back"]) },
    ],
    fillers: spoken(&["tum", "butun", "hepsini", "telefondaki", "telefonumdaki"], &["all", "my", "the"]),
};

/// What is to become of the home screen. Apps go by the names that stand below them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    Tell,
    Sort(Vec<Wanted>),
    TakeOut(Vec<String>),
    TakeOff(Vec<String>),
    Back,
}

impl Wish {
    fn read(rest: &str) -> Option<Self> {
        let names = |rest: &str| Some(all_quoted(rest)).filter(|names| !names.is_empty());
        match rest.split_once(char::is_whitespace).unwrap_or((rest, "")) {
            ("", _) => Some(Self::Tell),
            ("back", "") => Some(Self::Back),
            ("out", apps) => names(apps).map(Self::TakeOut),
            ("off", apps) => names(apps).map(Self::TakeOff),
            _ if rest.starts_with('"') => folders(rest).map(Self::Sort),
            _ => None,
        }
    }

    /// All apps that it names.
    fn apps(&self) -> impl Iterator<Item = &str> {
        let (folders, apps): (&[Wanted], &[String]) = match self {
            Self::Sort(folders) => (folders, &[]),
            Self::TakeOut(apps) | Self::TakeOff(apps) => (&[], apps),
            Self::Tell | Self::Back => (&[], &[]),
        };
        folders.iter().flat_map(|(_, apps)| apps).chain(apps).map(String::as_str)
    }

    fn doing(&self) -> String {
        match self {
            Self::Tell => say!("Ana ekrana bakılıyor", "Looking at your Home Screen"),
            Self::Back => say!("Ana ekran eski haline dönüyor", "Putting your Home Screen back"),
            _ => say!("Ana ekran düzenleniyor", "Arranging your Home Screen"),
        }
    }
}

/// `"Name" ("App" "App") "Name" ("App")`
fn folders(text: &str) -> Option<Vec<Wanted>> {
    let mut found = Vec::new();
    let mut left = text.trim();
    while !left.is_empty() {
        let (name, after) = quoted(left).filter(|_| left.starts_with('"'))?;
        let mut inside = after.trim_start().strip_prefix('(')?.trim_start();
        let mut apps = Vec::new();
        while let Some((app, after)) = quoted(inside).filter(|_| inside.starts_with('"')) {
            apps.push(app);
            inside = after.trim_start_matches([',', ' ']);
        }
        left = inside.strip_prefix(')')?.trim_start_matches([',', ' ']);
        if apps.is_empty() || name.trim().is_empty() {
            return None;
        }
        found.push((name, apps));
    }
    (!found.is_empty()).then_some(found)
}

/// So long iOS may take to lay everything anew.
const PATIENCE: Duration = Duration::from_secs(5);
const BETWEEN_LOOKS: Duration = Duration::from_millis(250);
const UNDO: Both = both("Beğenmezsen “ana ekranı geri al” de.", "If you don't like it, say “put my Home Screen back”.");

/// Does it, and looks whether iOS did as it was told, because it does not say so itself.
pub async fn arrange<D: Device>(wish: &Wish, phone: &mut D, tools: &mut Tools<'_>) -> Result<Told, Trouble> {
    let (told, installed) = phone.home_screen().await?;
    let now = read(&told)?;
    let ids = |names: &[String]| names.iter().filter_map(|name| now.find(name, &installed)).map(str::to_owned).collect::<Vec<_>>();
    // another request may have changed it while this one waited for the screen
    tools.layouts.look_again()?;
    let before = tools.layouts.last().cloned();
    let (wanted, text) = match wish {
        Wish::Tell => return Ok(Told::Model(now.described(&installed))),
        Wish::Sort(folders) => {
            let folders: Vec<Wanted> = folders.iter().map(|(name, apps)| (name.clone(), ids(apps))).collect();
            let text = if let [(only, _)] = &folders[..] { say!("{only} klasörü hazır.", "The folder {only} is ready.") } else { say!("Ana ekranını {} klasöre ayırdım.", "I sorted your Home Screen into {} folders.", folders.len()) };
            (now.sorted(&folders, &installed), format!("{text} {UNDO}"))
        }
        Wish::TakeOut(apps) => (now.taken_out(&ids(apps), &installed), say!("{} artık klasörde değil.", "Out of its folder: {}.", apps.join(", "))),
        Wish::TakeOff(apps) => (now.taken_off(&ids(apps)), say!("{} ana ekrandan kalktı, Uygulama Arşivi'nde duruyor.", "Off the Home Screen, but still in the App Library: {}.", apps.join(", "))),
        Wish::Back => {
            let Some(before) = &before else { return Err(Trouble::Refused("the home screen was not changed by you before; fail and say so".into())) };
            (read(&before.layout()?)?.restored(&now, &before.library, &installed), say!("Ana ekranın eski haline döndü.", "Your Home Screen is as it was."))
        }
    };
    let unknown: Vec<&str> = wish.apps().filter(|name| now.find(name, &installed).is_none()).collect();
    if wanted.holds_the_same(&now) && !unknown.is_empty() {
        return Err(Trouble::Refused(format!("there is no app called {} on the home screen", unknown.join(", "))));
    }
    if !wanted.holds_the_same(&now) {
        if *wish != Wish::Back {
            // on the disk before the phone hears of it, or a crash in between would leave him with what he may not want
            let library = now.library(&installed).iter().map(|app| app.id.clone()).collect();
            tools.layouts.keep(Before::new(&told, library)?)?;
        }
        let library: Vec<&str> = wanted.library(&installed).iter().map(|app| app.id.as_str()).collect();
        phone.arrange(wanted.written(&library)).await?;
        wait_for(&wanted, &now, phone).await?;
    }
    if let (Wish::Back, Some(before)) = (wish, &before) {
        tools.layouts.take_out(before)?;
    }
    // he wants to see it
    phone.open(HOME_SCREEN, None).await?;
    let unknown = if unknown.is_empty() { String::new() } else { say!(" Bulamadıklarım: {}.", " I couldn't find: {}.", unknown.join(", ")) };
    Ok(Told::Owner(format!("{text}{unknown}")))
}

fn read(told: &plist::Value) -> Result<Layout, Trouble> {
    Layout::read(told).ok_or_else(|| Trouble::Refused("the phone does not tell what lies on its home screen".into()))
}

/// Until it is as it was wanted. iOS may put something elsewhere, which is no reason to begin anew; only if nothing at all
/// has changed it did not take it.
async fn wait_for<D: Device>(wanted: &Layout, before: &Layout, phone: &mut D) -> Result<(), Trouble> {
    let start = Instant::now();
    let mut last: Option<Layout> = None;
    loop {
        let now = read(&phone.home_screen().await?.0)?;
        // iOS puts some things where it likes: it is done when it has changed and holds still
        let is_still = last.as_ref().is_some_and(|last| last.holds_the_same(&now));
        if now.holds_the_same(wanted) {
            return Ok(());
        }
        if is_still && !now.holds_the_same(before) {
            tracing::info!(as_it_is = now.differs(wanted), "iOS laid the home screen a little differently");
            return Ok(());
        }
        last = Some(now.clone());
        if start.elapsed() > PATIENCE {
            let is_changed = !now.holds_the_same(before);
            tracing::warn!(is_changed, "the home screen is not as it was wanted");
            return if is_changed { Ok(()) } else { Err(Trouble::Refused("iOS did not take the new home screen; fail and say so".into())) };
        }
        tokio::time::sleep(BETWEEN_LOOKS).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_say_what_goes_where() {
        let list = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        for (line, expected) in [
            ("", Some(Wish::Tell)),
            ("back", Some(Wish::Back)),
            ("out \"Netflix\" \"YouTube\"", Some(Wish::TakeOut(list(&["Netflix", "YouTube"])))),
            ("off \"Bank\"", Some(Wish::TakeOff(list(&["Bank"])))),
            ("\"İş\" (\"Mail\" \"Takvim\") \"Eğlence\" (\"YouTube\")", Some(Wish::Sort(vec![("İş".into(), list(&["Mail", "Takvim"])), ("Eğlence".into(), list(&["YouTube"]))]))),
            ("\"İş\" (\"Mail\", \"Takvim\"), \"Eğlence\"(\"YouTube\")", Some(Wish::Sort(vec![("İş".into(), list(&["Mail", "Takvim"])), ("Eğlence".into(), list(&["YouTube"]))]))),
            ("\"İş\" \"Mail\"", None),
            ("\"İş\" (\"Mail\"", None),
            ("\"İş\" ()", None),
            ("out", None),
            ("everything", None),
        ] {
            assert_eq!(Wish::read(line), expected, "{line}");
        }
    }
}
