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
    use crate::core::atlas::{Atlas, Told};
    use crate::core::catalog::{App, Catalog};
    use crate::core::screen::Screen;

    #[test]
    fn one_map_is_told_and_only_where_it_helps() {
        const APPS: [(&str, &str); 3] = [("com.apple.AppStore", "App Store"), ("com.burbn.instagram", "Instagram"), ("net.whatsapp.WhatsApp", "WhatsApp")];
        let catalog = Catalog::new(APPS.map(|(bundle_id, name)| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() }).to_vec());
        let atlas = APPS.iter().fold(Atlas::default(), |atlas, (app, _)| atlas::learned(&atlas, &atlas::tests::a_way_through(app), jiff::civil::date(2026, 12, 26)));
        let instagram = Screen { app: "Instagram".into(), bundle_id: "com.burbn.instagram".into(), ..Screen::default() };
        let told = |request: &str| maps(request, &catalog, &atlas, &Told::new(), &instagram).1.into_iter().collect::<Vec<_>>();
        assert_eq!(told("WhatsApp'tan Ali'ye geç kalacağım yaz"), ["net.whatsapp.WhatsApp"]);
        assert_eq!(told("Kar yağdı diye bir gönderi hazırla"), ["com.burbn.instagram"]);
        // a link leads there at once
        assert!(told("App Store'da Duolingo sayfasını aç").is_empty());
        assert_eq!(told("App Store'da hesabımı aç"), ["com.apple.AppStore"]);
    }
}
