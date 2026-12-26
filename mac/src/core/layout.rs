//! What lies where on the home screen, and how it looks after it was sorted.
//!
//! iOS tells a list: the dock and then the pages. It takes something else back: apps by their names only, and with them those
//! that shall stay in the App Library, or it would throw all of them onto the pages (github.com/Justin1491/homescreen-mcp,
//! iOS 27.0.1 and 27.2). Gaps between icons and hidden pages are not told, so nobody can bring them back.

use std::collections::{HashMap, HashSet};

use plist::{Dictionary, Value};

use super::words::fold;

/// Icons on a page of an iPhone, and on one of a folder.
const PAGE: usize = 24;
const FOLDER_PAGE: usize = 9;

#[derive(Debug, Clone, PartialEq)]
pub enum Thing {
    /// Also a site that was put there.
    App { id: String, name: String },
    Folder { name: String, apps: Vec<Thing>, told: Dictionary },
    /// Whatever else there is, mostly widgets, and for how many icons it takes the room.
    Other { told: Value, room: usize },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    pub dock: Vec<Thing>,
    pub pages: Vec<Vec<Thing>>,
}

/// An app that is installed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Installed {
    pub id: String,
    pub name: String,
    /// iOS shows it nowhere.
    pub is_hidden: bool,
}

/// A folder as it is wanted: its name and the ids of its apps.
pub type Wanted = (String, Vec<String>);

impl Thing {
    fn read(value: &Value) -> Self {
        let fields = value.as_dictionary();
        let text = |name: &str| fields.and_then(|fields| fields.get(name)).and_then(Value::as_string);
        let has = |name: &str| fields.is_some_and(|fields| fields.contains_key(name));
        let is_widget = has("gridSize") || has("elements") || text("iconType") == Some("custom") || text("elementType") == Some("widget");
        if is_widget {
            let room = match text("gridSize").unwrap_or("small").to_lowercase().as_str() {
                "small" => 4,
                "medium" => 8,
                "large" => 16,
                _ => PAGE,
            };
            return Self::Other { told: value.clone(), room };
        }
        if text("listType") == Some("folder")
            && let Some(fields) = fields
        {
            let pages = fields.get("iconLists").and_then(Value::as_array);
            let apps = pages.into_iter().flatten().filter_map(Value::as_array).flatten().map(Self::read).collect();
            let name = text("displayName").or(text("defaultDisplayName")).unwrap_or_default().to_owned();
            return Self::Folder { name, apps, told: fields.clone() };
        }
        match value.as_string().or(text("displayIdentifier")).or(text("bundleIdentifier")) {
            Some(id) => Self::App { id: id.to_owned(), name: text("displayName").unwrap_or(id).to_owned() },
            None => Self::Other { told: value.clone(), room: 1 },
        }
    }

    /// In the form in which iOS takes it.
    fn written(&self) -> Value {
        match self {
            Self::App { id, .. } => id.as_str().into(),
            Self::Folder { name, apps, told } => {
                let pages = apps.chunks(FOLDER_PAGE).map(|page| Value::Array(page.iter().map(Self::written).collect())).collect();
                let mut fields = told.clone();
                fields.insert("displayName".into(), name.as_str().into());
                fields.insert("listType".into(), "folder".into());
                fields.insert("iconLists".into(), Value::Array(pages));
                // it has one name for each of its pages, and there may be more or fewer of them now
                fields.remove("listUniqueIdentifiers");
                Value::Dictionary(fields)
            }
            Self::Other { told: Value::Dictionary(told), .. } => {
                let mut fields = told.clone();
                fields.remove("iconLists");
                // what a widget shows hangs on this name, which is told under another one
                if !fields.contains_key("uniqueIdentifier")
                    && !fields.contains_key("elements")
                    && let Some(id) = fields.get("userSelectedElementIdentifier").cloned()
                {
                    fields.insert("uniqueIdentifier".into(), id);
                }
                Value::Dictionary(fields)
            }
            Self::Other { told, .. } => told.clone(),
        }
    }

    fn room(&self) -> usize {
        if let Self::Other { room, .. } = self { *room } else { 1 }
    }

    /// The ids of the app or of all that are in the folder.
    fn ids(&self) -> Vec<&str> {
        match self {
            Self::App { id, .. } => vec![id],
            Self::Folder { apps, .. } => apps.iter().flat_map(Self::ids).collect(),
            Self::Other { .. } => Vec::new(),
        }
    }

    /// Without these apps. Nothing is left of a folder that has become empty.
    fn without(&self, gone: &HashSet<&str>) -> Option<Self> {
        match self {
            Self::App { id, .. } => (!gone.contains(id.as_str())).then(|| self.clone()),
            Self::Folder { name, apps, told } => {
                let apps: Vec<Self> = apps.iter().filter_map(|app| app.without(gone)).collect();
                (!apps.is_empty()).then(|| Self::Folder { name: name.clone(), apps, told: told.clone() })
            }
            Self::Other { .. } => Some(self.clone()),
        }
    }
}

impl Layout {
    /// From what the phone tells. `None` if that is no home screen.
    pub fn read(told: &Value) -> Option<Self> {
        let lists = told.as_array()?;
        let things = |list: &Value| list.as_array().map(|list| list.iter().map(Thing::read).collect::<Vec<_>>());
        let (dock, pages) = lists.split_first()?;
        Some(Self { dock: things(dock)?, pages: pages.iter().map(things).collect::<Option<_>>()? })
    }

    /// In the form in which the phone takes it. `library` are the apps that are on no page.
    pub fn written(&self, library: &[&str]) -> Value {
        let list = |things: &Vec<Thing>| Value::Array(things.iter().map(Thing::written).collect());
        let fields = [
            ("buttonBar", list(&self.dock)),
            ("iconLists", Value::Array(self.pages.iter().map(list).collect())),
            ("ignored", Value::Array(library.iter().map(|id| Value::from(*id)).collect())),
        ];
        Value::Dictionary(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
    }

    fn things(&self) -> impl Iterator<Item = &Thing> {
        self.dock.iter().chain(self.pages.iter().flatten())
    }

    pub fn ids(&self) -> HashSet<&str> {
        self.things().flat_map(Thing::ids).collect()
    }

    /// The installed apps that are only in the App Library.
    pub fn library<'a>(&self, installed: &'a [Installed]) -> Vec<&'a Installed> {
        let placed = self.ids();
        installed.iter().filter(|app| !app.is_hidden && !NOWHERE.contains(&app.id.as_str()) && !placed.contains(app.id.as_str())).collect()
    }

    /// The app that is called so, as iOS writes its name below the icon.
    pub fn find<'a>(&'a self, name: &str, installed: &'a [Installed]) -> Option<&'a str> {
        let apps = self.things().flat_map(|thing| if let Thing::Folder { apps, .. } = thing { apps.iter().collect() } else { vec![thing] });
        let named = apps.filter_map(|thing| if let Thing::App { id, name } = thing { Some((id.as_str(), name.as_str())) } else { None });
        let mut all = named.chain(installed.iter().filter(|app| !app.is_hidden).map(|app| (app.id.as_str(), app.name.as_str())));
        let wanted = fold(&name.to_lowercase());
        all.find(|(_, name)| fold(&name.to_lowercase()) == wanted).map(|(id, _)| id)
    }

    /// The names of an app, as far as somebody knows them.
    fn app(&self, id: &str, installed: &[Installed]) -> Thing {
        let there = self.things().flat_map(|thing| if let Thing::Folder { apps, .. } = thing { apps.iter().collect() } else { vec![thing] });
        let known = there.into_iter().find(|thing| matches!(thing, Thing::App { id: other, .. } if other == id)).cloned();
        let name = || installed.iter().find(|app| app.id == id).map_or(id, |app| &app.name).to_owned();
        known.unwrap_or_else(|| Thing::App { id: id.to_owned(), name: name() })
    }

    fn without(&self, gone: &HashSet<&str>) -> Self {
        let pages = self.pages.iter().map(|page| page.iter().filter_map(|thing| thing.without(gone)).collect::<Vec<_>>()).filter(|page| !page.is_empty()).collect();
        Self { dock: self.dock.clone(), pages }
    }

    /// Puts something on the first page that has room for it, or on a new one.
    fn with(mut self, thing: Thing) -> Self {
        let has_room = |page: &&mut Vec<Thing>| page.iter().map(Thing::room).sum::<usize>() + thing.room() <= PAGE;
        match self.pages.iter_mut().find(has_room) {
            Some(page) => page.push(thing),
            None => self.pages.push(vec![thing]),
        }
        self
    }

    /// With these apps in folders of these names. A folder that is there already gets them in addition, the dock stays as it
    /// is, and so does whatever nobody named.
    pub fn sorted(&self, folders: &[Wanted], installed: &[Installed]) -> Self {
        let dock: HashSet<&str> = self.dock.iter().flat_map(Thing::ids).collect();
        let mut taken: HashSet<&str> = dock;
        let mut sorted = self.without(&folders.iter().flat_map(|(_, ids)| ids).map(String::as_str).collect());
        for (name, ids) in folders {
            // whoever names an app twice means the first folder
            let apps: Vec<Thing> = ids.iter().filter(|id| taken.insert(id)).map(|id| self.app(id, installed)).collect();
            if apps.is_empty() {
                continue;
            }
            let is_it = |thing: &&mut Thing| matches!(thing, Thing::Folder { name: other, .. } if fold(other) == fold(name));
            if let Some(Thing::Folder { apps: there, .. }) = sorted.pages.iter_mut().flatten().find(is_it) {
                there.extend(apps);
            } else {
                sorted = sorted.with(Thing::Folder { name: name.clone(), apps, told: Dictionary::new() });
            }
        }
        sorted
    }

    /// With these apps next to the folders and not in them.
    pub fn taken_out(&self, ids: &[String], installed: &[Installed]) -> Self {
        let dock: HashSet<&str> = self.dock.iter().flat_map(Thing::ids).collect();
        let ids: Vec<&String> = ids.iter().filter(|id| !dock.contains(id.as_str())).collect();
        let without = self.without(&ids.iter().map(|id| id.as_str()).collect());
        ids.iter().fold(without, |layout, id| layout.with(self.app(id, installed)))
    }

    /// Without these apps, which are then only in the App Library.
    pub fn taken_off(&self, ids: &[String]) -> Self {
        let gone = ids.iter().map(String::as_str).collect();
        Self { dock: self.dock.iter().filter_map(|thing| thing.without(&gone)).collect(), ..self.without(&gone) }
    }

    /// Goes back to `self` from how it is `now`. What was installed since then stays on a page, and what was removed is not
    /// asked for. `library` are the apps that were only in the App Library then.
    pub fn restored(&self, now: &Self, library: &[String], installed: &[Installed]) -> Self {
        let (then, there) = (self.ids(), now.ids());
        let is_gone = |id: &&str| !there.contains(id) && !installed.iter().any(|app| app.id == *id);
        let gone: HashSet<&str> = then.iter().copied().filter(is_gone).collect();
        let back = Self { dock: self.dock.iter().filter_map(|thing| thing.without(&gone)).collect(), ..self.without(&gone) };
        let mut new: Vec<&str> = there.iter().copied().filter(|id| !then.contains(id) && !library.iter().any(|known| known == id)).collect();
        new.sort_unstable();
        new.into_iter().fold(back, |layout, id| layout.with(now.app(id, installed)))
    }

    /// Whether the same apps are in the same folders and on the same pages, in whatever order.
    pub fn holds_the_same(&self, other: &Self) -> bool {
        let kept = |things: &Vec<Thing>| {
            let mut kept: Vec<String> = things.iter().map(|thing| match thing {
                Thing::App { id, .. } => id.clone(),
                Thing::Folder { name, .. } => {
                    let mut ids = thing.ids();
                    ids.sort_unstable();
                    format!("{name}: {}", ids.join(" "))
                }
                Thing::Other { room, .. } => format!("{room}"),
            }).collect();
            kept.sort_unstable();
            kept
        };
        kept(&self.dock) == kept(&other.dock) && self.pages.iter().map(kept).eq(other.pages.iter().map(kept))
    }

    /// How it differs from what was wanted, in numbers and without a name, for the log.
    pub fn differs(&self, wanted: &Self) -> String {
        let folders = |layout: &Self| layout.things().filter(|thing| matches!(thing, Thing::Folder { .. })).count();
        let place = |layout: &Self| -> HashMap<String, String> {
            let of = |thing: &Thing| if let Thing::Folder { name, .. } = thing { name.clone() } else { String::new() };
            layout.things().flat_map(|thing| thing.ids().into_iter().map(|id| (id.to_owned(), of(thing))).collect::<Vec<_>>()).collect()
        };
        let (here, there) = (place(self), place(wanted));
        let missing = there.keys().filter(|id| !here.contains_key(*id)).count();
        let extra = here.keys().filter(|id| !there.contains_key(*id)).count();
        let elsewhere = there.iter().filter(|(id, folder)| here.get(*id).is_some_and(|other| other != *folder)).count();
        format!("{} of {} pages, {} of {} folders, {missing} apps missing, {extra} more, {elsewhere} in another folder", self.pages.len(), wanted.pages.len(), folders(self), folders(wanted))
    }

    /// For the model: which apps are where, by the names that stand below them.
    pub fn described(&self, installed: &[Installed]) -> String {
        let names = |things: &[Thing]| {
            let name = |thing: &Thing| match thing {
                Thing::App { name, .. } => name.clone(),
                Thing::Folder { name, apps, .. } => format!("folder \"{name}\" ({})", apps.iter().filter_map(|app| if let Thing::App { name, .. } = app { Some(name.as_str()) } else { None }).collect::<Vec<_>>().join(", ")),
                Thing::Other { .. } => "a widget".into(),
            };
            things.iter().map(name).collect::<Vec<_>>().join(", ")
        };
        let pages = self.pages.iter().enumerate().map(|(index, page)| format!("page {}: {}", index + 1, names(page)));
        let library: Vec<&str> = self.library(installed).iter().map(|app| app.name.as_str()).collect();
        let library = (!library.is_empty()).then(|| format!("only in the App Library: {}", library.join(", ")));
        std::iter::once(format!("dock: {}", names(&self.dock))).chain(pages).chain(library).collect::<Vec<_>>().join("\n")
    }
}

/// Installed, but iOS puts them on no page, and nothing it tells about them says so.
const NOWHERE: [&str; 7] = [
    "com.apple.FTMInternal", "com.apple.Posters.ImagePlaygroundPosterApp", "com.apple.PreviewShell", "com.apple.TVRemoteApp", "com.apple.sidecar", "com.apple.webapp", "com.apple.appleseed.FeedbackAssistant",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(entries: &[(&str, Value)]) -> Value {
        Value::Dictionary(entries.iter().map(|(name, value)| ((*name).to_owned(), value.clone())).collect())
    }

    fn app(name: &str) -> Value {
        fields(&[("bundleIdentifier", id(name).into()), ("displayIdentifier", id(name).into()), ("displayName", name.into()), ("iconModDate", "x".into())])
    }

    fn id(name: &str) -> String {
        format!("com.{}", name.to_lowercase())
    }

    fn list(values: Vec<Value>) -> Value {
        Value::Array(values)
    }

    fn installed() -> Vec<Installed> {
        ["WhatsApp", "Spotify", "YouTube", "Netflix", "Notlar", "Bank", "Safari", "Telefon", "Kitap"].map(|name| Installed { id: id(name), name: name.into(), is_hidden: false }).into_iter().chain([
            Installed { id: "com.apple.webapp".into(), name: "Web".into(), is_hidden: false }, Installed { id: "com.secret".into(), name: "Gizli".into(), is_hidden: true },
        ]).collect()
    }

    /// The dock, a page with a widget and a folder, and one with a single app. "Kitap" is only in the App Library.
    fn told() -> Value {
        let widget = fields(&[("gridSize", "medium".into()), ("iconLists", list(Vec::new())), ("userSelectedElementIdentifier", "W1".into()), ("containerBundleIdentifier", "com.apple.weather".into())]);
        let folder = fields(&[("listType", "folder".into()), ("displayName", "Eğlence".into()), ("iconLists", list(vec![list(vec![app("Netflix")]), list(vec![app("YouTube")])])), ("listUniqueIdentifiers", list(vec!["A".into(), "B".into()]))]);
        list(vec![list(vec![app("Telefon"), app("Safari")]), list(vec![widget, app("WhatsApp"), folder, app("Notlar"), app("Bank")]), list(vec![app("Spotify")])])
    }

    fn layout() -> Layout {
        Layout::read(&told()).expect("a home screen")
    }

    fn folder(name: &str, apps: &[&str]) -> Wanted {
        (name.into(), apps.iter().map(|name| id(name)).collect())
    }

    #[test]
    fn it_goes_back_in_the_form_that_ios_takes() {
        let library = layout().library(&installed()).iter().map(|app| app.id.clone()).collect::<Vec<_>>();
        assert_eq!(library, ["com.kitap"]);
        let written = layout().written(&["com.kitap"]);
        let field = |name: &str| written.as_dictionary().and_then(|fields| fields.get(name)).cloned().expect("there");
        assert_eq!(field("buttonBar"), list(vec!["com.telefon".into(), "com.safari".into()]));
        assert_eq!(field("ignored"), list(vec!["com.kitap".into()]));
        let pages = field("iconLists").into_array().expect("pages");
        let first = pages[0].as_array().expect("a page");
        // the widget has its own name back and no list that would make a folder of it
        assert_eq!(first[0], fields(&[("gridSize", "medium".into()), ("userSelectedElementIdentifier", "W1".into()), ("containerBundleIdentifier", "com.apple.weather".into()), ("uniqueIdentifier", "W1".into())]));
        assert_eq!(first[2], fields(&[("listType", "folder".into()), ("displayName", "Eğlence".into()), ("iconLists", list(vec![list(vec!["com.netflix".into(), "com.youtube".into()])]))]));
        assert_eq!(pages[1], list(vec!["com.spotify".into()]));
    }

    #[test]
    fn apps_go_into_folders_and_everything_else_stays() {
        let wanted = [folder("Eğlence", &["Spotify"]), folder("İletişim", &["WhatsApp", "Telefon"]), folder("Okuma", &["Kitap", "Notlar", "WhatsApp"])];
        let sorted = layout().sorted(&wanted, &installed());
        assert_eq!(
            sorted.described(&installed()),
            "dock: Telefon, Safari\npage 1: a widget, folder \"Eğlence\" (Netflix, YouTube, Spotify), Bank, folder \"İletişim\" (WhatsApp), folder \"Okuma\" (Kitap, Notlar)"
        );
        assert!(sorted.library(&installed()).is_empty() && !sorted.holds_the_same(&layout()));
    }

    #[test]
    fn a_page_takes_no_more_than_it_has_room_for() {
        let names: Vec<String> = (0..60).map(|number| format!("App{number}")).collect();
        let page = |names: &[String]| list(names.iter().map(|name| app(name)).collect());
        let told = list(vec![list(Vec::new()), page(&names[..24]), page(&names[24..48]), page(&names[48..])]);
        let layout = Layout::read(&told).expect("a home screen");
        // one of the first page makes room for the folder it is in
        let sorted = layout.sorted(&[("Bir".into(), vec![id("App3"), id("App50")]), ("İki".into(), vec![id("App51")])], &[]);
        assert_eq!(sorted.pages.iter().map(Vec::len).collect::<Vec<_>>(), [24, 24, 11]);
        assert!(matches!(&sorted.pages[0][23], Thing::Folder { name, .. } if name == "Bir") && matches!(&sorted.pages[2][10], Thing::Folder { name, .. } if name == "İki"));
        assert_eq!(sorted.ids().len(), 60);
    }

    #[test]
    fn apps_leave_folders_and_the_home_screen() {
        let out = layout().taken_out(&[id("Netflix"), id("YouTube")], &installed());
        assert_eq!(out.described(&[]), "dock: Telefon, Safari\npage 1: a widget, WhatsApp, Notlar, Bank, Netflix, YouTube\npage 2: Spotify");
        let off = layout().taken_off(&[id("Spotify"), id("Safari")]);
        assert_eq!(off.described(&[]), "dock: Telefon\npage 1: a widget, WhatsApp, folder \"Eğlence\" (Netflix, YouTube), Notlar, Bank");
    }

    #[test]
    fn it_can_be_as_it_was() {
        let sorted = layout().sorted(&[folder("Hepsi", &["WhatsApp", "Spotify", "Notlar", "Bank", "Kitap"])], &installed());
        let library = [id("Kitap")];
        assert!(layout().restored(&sorted, &library, &installed()).holds_the_same(&layout()));
        // something new came in the meantime, and the bank was removed
        let now = sorted.taken_off(&[id("Bank")]).with(Thing::App { id: "com.new".into(), name: "Yeni".into() });
        let left: Vec<Installed> = installed().into_iter().filter(|app| app.id != id("Bank")).chain([Installed { id: "com.new".into(), name: "Yeni".into(), is_hidden: false }]).collect();
        assert_eq!(
            layout().restored(&now, &library, &left).described(&left),
            "dock: Telefon, Safari\npage 1: a widget, WhatsApp, folder \"Eğlence\" (Netflix, YouTube), Notlar, Yeni\npage 2: Spotify\nonly in the App Library: Kitap"
        );
    }

    #[test]
    fn apps_are_found_by_the_names_below_them() {
        let (layout, installed) = (layout(), installed());
        for (name, expected) in [("whatsapp", Some("com.whatsapp")), ("Netflix", Some("com.netflix")), ("Kitap", Some("com.kitap")), ("Gizli", None), ("What", None)] {
            assert_eq!(layout.find(name, &installed), expected, "{name}");
        }
        assert_eq!(Layout::read(&"nothing".into()), None);
    }
}
