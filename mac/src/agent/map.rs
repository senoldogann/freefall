//! What the way tells about the apps, for their maps, and what the model hears of these.

use super::{Agent, QUIET, maps};
use crate::core::atlas::{self, Pressed, Sketch, Step};
use crate::core::screen::{Item, Role};
use crate::ports::{Device, Mind};

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Whether the page before may still be read, too.
    fn is_arriving(&self) -> bool {
        self.moving.as_ref().is_some_and(|moving| moving.since.elapsed() < QUIET && moving.from.bundle_id == self.now.bundle_id)
    }

    fn sketch(&self) -> Option<Sketch> {
        match &self.moving {
            _ if self.panel.is_some() => None,
            Some(moving) if self.is_arriving() => atlas::sketch_arriving(&self.now, &moving.from, &self.said),
            _ => atlas::sketch(&self.now, &self.said),
        }
    }

    /// Takes down what the page has of the app's own. An app that shows nothing yet has not said anything.
    pub(super) fn survey(&mut self) {
        if !self.now.items.is_empty() {
            self.steps.push(self.sketch().map_or(Step::Turned, Step::Saw));
        }
    }

    /// The same at the end of the way, when nobody waits for the page to come to rest.
    pub(super) fn glimpse_end(&mut self) {
        if !self.now.items.is_empty() {
            let is_arriving = self.moving.is_some();
            self.steps.push(self.sketch().map_or(Step::Turned, |sketch| Step::Saw(if is_arriving { sketch.in_part() } else { sketch })));
        }
    }

    /// What an item is on the map, as long as its page is there.
    pub(super) fn on_map(&self, item: &Item) -> Pressed {
        atlas::pressed(item, &self.now, &self.said)
    }

    /// The same of something that is pressed. What stands on a row, or on whatever has a name of its own, is the name of the page that
    /// opens, and that is his.
    pub(super) fn touched_on_map(&mut self, item: &Item) -> Pressed {
        let on_map = self.on_map(item);
        if item.role != Role::Tab && matches!(on_map, Pressed::Row | Pressed::Unknown) {
            self.said = std::mem::take(&mut self.said).and_row(item.full_label());
        }
        on_map
    }

    /// The maps the model needs now and has not heard yet.
    pub(super) fn new_maps(&mut self, request: &str) -> String {
        if !self.phone.is_in_reach() {
            return String::new();
        }
        let (maps, told) = maps(request, &self.catalog, self.task.atlas, self.task.told, &self.now);
        *self.task.told = told;
        maps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::atlas::{Atlas, Told, ToldPart};
    use crate::core::catalog::{App, Catalog};
    use crate::core::screen::Screen;

    #[test]
    fn one_map_is_told_and_only_where_it_helps() {
        const APPS: [(&str, &str); 3] = [("com.apple.AppStore", "App Store"), ("com.burbn.instagram", "Instagram"), ("net.whatsapp.WhatsApp", "WhatsApp")];
        let catalog = Catalog::new(APPS.map(|(bundle_id, name)| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() }).to_vec());
        let atlas = APPS.iter().fold(Atlas::default(), |atlas, (app, _)| atlas::learned(&atlas, &atlas::tests::a_way_through(app), jiff::civil::date(2026, 12, 26)));
        let instagram = Screen { app: "Instagram".into(), bundle_id: "com.burbn.instagram".into(), ..Screen::default() };
        let told = |request: &str| maps(request, &catalog, &atlas, &Told::new(), &instagram).1.into_iter().collect::<Vec<_>>();
        assert_eq!(told("WhatsApp'tan Ali'ye geç kalacağım yaz"), [ToldPart::Learned("net.whatsapp.WhatsApp".into())]);
        assert_eq!(told("Kar yağdı diye bir gönderi hazırla"), [ToldPart::Learned("com.burbn.instagram".into())]);
        // a link leads there at once
        assert!(told("App Store'da Duolingo sayfasını aç").is_empty());
        assert_eq!(told("App Store'da hesabımı aç"), [ToldPart::Learned("com.apple.AppStore".into())]);
    }

    const NOTES: &str = "com.apple.mobilenotes";
    const REMINDERS: &str = "com.apple.reminders";
    const SAFARI: &str = "com.apple.mobilesafari";
    const OTHER: &str = "fi.other";
    const NOTE_REQUEST: &str = "Notlar'da yeni bir not oluştur";
    const UNNAMED_REQUEST: &str = "Yeni bir not oluştur";
    const REFERENCE: &str = "What others know about it";

    fn reference_catalog() -> Catalog {
        Catalog::new([(NOTES, "Notlar"), (REMINDERS, "Reminders"), (SAFARI, "Safari"), (OTHER, "Other")].map(|(bundle_id, name)| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() }).to_vec())
    }

    fn foreground(app: &str) -> Screen {
        Screen { bundle_id: app.into(), ..Screen::default() }
    }

    fn known_notes() -> Atlas {
        atlas::learned(&Atlas::default(), &atlas::tests::a_way_through(NOTES), jiff::civil::date(2026, 12, 26))
    }

    #[test]
    fn public_reference_is_only_for_the_named_app_and_only_once() {
        let catalog = reference_catalog();
        let atlas = Atlas::default();
        let screen = foreground(SAFARI);
        let empty = Told::new();
        let (notes, heard) = maps(NOTE_REQUEST, &catalog, &atlas, &empty, &screen);
        assert!(notes.contains(REFERENCE) && notes.contains("Include Attachments"), "{notes}");
        assert!(!notes.contains("Show Reader") && !notes.contains("subtasks"));
        assert_eq!((notes.matches("<map>").count(), notes.matches("</map>").count()), (1, 1));
        assert_eq!(maps(NOTE_REQUEST, &catalog, &atlas, &heard, &screen), (String::new(), heard.clone()));
        let (reminders, _) = maps("Reminders'da yeni liste oluştur", &catalog, &atlas, &heard, &screen);
        assert!(reminders.contains(REFERENCE) && reminders.contains("subtasks") && !reminders.contains("Include Attachments"), "{reminders}");
        assert_eq!(maps("Other ile devam et", &catalog, &atlas, &empty, &screen), (String::new(), empty.clone()));
        assert_eq!(maps("Safari'de Ayasofya'yı ara", &catalog, &atlas, &empty, &screen), (String::new(), empty));
    }

    #[test]
    fn unnamed_request_keeps_the_learned_map_but_no_reference() {
        let catalog = reference_catalog();
        let atlas = known_notes();
        let screen = foreground(NOTES);
        let empty = Told::new();
        let baseline = atlas::tell(&atlas, &[(NOTES, catalog.name(NOTES).expect("installed"))], &empty);
        let (map, heard) = maps(UNNAMED_REQUEST, &catalog, &atlas, &empty, &screen);
        assert!(!map.is_empty());
        assert_eq!((map, heard.clone()), baseline);
        let (reference, _) = maps(NOTE_REQUEST, &catalog, &atlas, &heard, &screen);
        assert!(reference.contains(REFERENCE) && !reference.contains(atlas::NOT_ALL), "{reference}");
    }

    #[test]
    fn learned_map_and_reference_share_one_frame() {
        let catalog = reference_catalog();
        let atlas = known_notes();
        let screen = foreground(SAFARI);
        let (map, heard) = maps(NOTE_REQUEST, &catalog, &atlas, &Told::new(), &screen);
        assert!(map.contains(atlas::NOT_ALL) && map.contains(REFERENCE), "{map}");
        assert_eq!((map.matches("<map>").count(), map.matches("</map>").count()), (1, 1));
        assert_eq!(map.split_once("</map>").expect("closed").1, "\n");
        assert_eq!(maps(NOTE_REQUEST, &catalog, &atlas, &heard, &screen), (String::new(), heard));
    }

    #[test]
    fn newly_learned_map_is_not_suppressed_by_an_earlier_reference() {
        let catalog = reference_catalog();
        let screen = foreground(NOTES);
        let (reference, heard) = maps(NOTE_REQUEST, &catalog, &Atlas::default(), &Told::new(), &screen);
        assert!(reference.contains(REFERENCE));
        let atlas = known_notes();
        let expected = atlas::describe(&atlas, NOTES, catalog.name(NOTES).expect("installed")).expect("learned") + "\n";
        let (map, _) = maps(NOTE_REQUEST, &catalog, &atlas, &heard, &screen);
        assert_eq!(map, expected);
    }
}
