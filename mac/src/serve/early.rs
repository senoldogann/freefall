//! What the owner's words lead to before he has finished: the app he speaks of opens, or the page he looks at is read. Both loops that listen
//! to him ask here, the one of a Mac that is in the phone and the one of a phone that reads itself.

use super::known::{Known, Way};
use crate::companion::FromApp;
use crate::core::catalog::{Catalog, points_at_page};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Early {
    /// The app with this id can come to the front.
    Opens(String),
    /// What stands in front is of use: the page he looks at, or the app that was opened for this sentence.
    Reads,
    Nothing,
}

/// `known`: what is to be done if that was all. `opened`: the app that was opened for this sentence already. `is_undisturbed`: a job waits for
/// what he does at a page of his, and he may only be telling about it (`Runner::is_undisturbed`).
pub(super) fn early(text: &str, known: Option<&Known>, catalog: &Catalog, opened: Option<&str>, is_undisturbed: bool) -> Early {
    let (app, has_use_for_page) = match known.map(|known| known.way(catalog)) {
        None | Some(Way::FromPage) => (catalog.headed_for(text), true),
        Some(Way::ToApp(app)) => (catalog.find(&app), false),
        Some(Way::ToPage) => (None, true),
        Some(Way::Nowhere) => (None, false),
    };
    match app {
        Some(app) if !is_undisturbed && opened != Some(app.bundle_id.as_str()) => Early::Opens(app.bundle_id.clone()),
        // "WhatsApp'tan bunu gönder": whoever thinks has to see what stood there when the app opened, and not the app
        _ if opened.is_some() && points_at_page(text) => Early::Nothing,
        _ if has_use_for_page => Early::Reads,
        _ => Early::Nothing,
    }
}

/// The app that was opened for the sentence he is speaking, after this message. One he gave up is over when the next one begins.
pub(super) fn still_opened(opened: Option<String>, message: &FromApp) -> Option<String> {
    opened.filter(|_| !matches!(message, FromApp::Listening | FromApp::Task { .. } | FromApp::Answered))
}

#[cfg(test)]
mod tests {
    use super::super::known::From;
    use super::*;
    use crate::core::catalog::App;
    use crate::core::public;

    const WHATSAPP: &str = "net.whatsapp.WhatsApp";

    fn catalog() -> Catalog {
        let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
        Catalog::new(vec![app(WHATSAPP, "WhatsApp"), app("com.apple.AppStore", "App Store")])
    }

    fn doing(lines: &[&str]) -> Known {
        Known { from: From::Habit, pattern: None, lines: lines.iter().map(|&line| line.to_owned()).collect() }
    }

    #[test]
    fn the_app_he_names_opens_once_for_a_sentence() {
        let after = |opened| early("WhatsApp'ta aramaları", None, &catalog(), opened, false);
        assert_eq!(after(None), Early::Opens(WHATSAPP.into()));
        assert_eq!(after(Some(WHATSAPP)), Early::Reads);
        assert_eq!(after(Some("com.apple.AppStore")), Early::Opens(WHATSAPP.into()), "he has named another one since");
        assert_eq!(early("ilk satırı oku", None, &catalog(), None, false), Early::Reads);
    }

    #[test]
    fn whoever_speaks_of_his_page_is_understood_from_that_page() {
        assert_eq!(early("WhatsApp'tan bunu Ali'ye", None, &catalog(), Some(WHATSAPP), false), Early::Nothing, "the app is open already");
        assert_eq!(early("bunu WhatsApp'tan Ali'ye", None, &catalog(), None, false), Early::Reads);
    }

    #[test]
    fn an_opening_counts_for_its_own_sentence_only() {
        let after = |message: &FromApp| still_opened(Some(WHATSAPP.into()), message);
        assert_eq!(after(&FromApp::Hearing { text: "WhatsApp'ta aramaları".into() }).as_deref(), Some(WHATSAPP));
        assert_eq!(after(&FromApp::Listening), None, "he gave the last one up");
        assert_eq!(after(&FromApp::Task { id: "a1".into(), text: "WhatsApp'ta aramaları göster".into(), is_called: true }), None);
        assert_eq!(after(&FromApp::Answered), None);
    }

    #[test]
    fn nothing_takes_him_away_from_a_page_where_a_job_waits_for_him() {
        assert_eq!(early("WhatsApp'ta kodu bekliyorum", None, &catalog(), None, true), Early::Reads);
        assert_eq!(early("WhatsApp'ı aç", Some(&doing(&["open \"WhatsApp\""])), &catalog(), None, true), Early::Nothing);
    }

    #[test]
    fn what_is_known_goes_where_it_begins_and_waits_for_no_page() {
        let after = |text, lines: &[&str]| early(text, Some(&doing(lines)), &catalog(), None, false);
        assert_eq!(after("WhatsApp'ı aç", &["open \"WhatsApp\"", "done \"\""]), Early::Opens(WHATSAPP.into()));
        assert_eq!(after("son mesajları göster", &["find \"WhatsApp\" \"son\""]), Early::Opens(WHATSAPP.into()), "it names no app");
        assert_eq!(after("yeni oyunları göster", &["find \"App Store\" \"oyun\""]), Early::Nothing, "a link leads there");
        assert_eq!(after("WhatsApp'ta Ali'yi göster", &["open \"WhatsApp\" at \"whatsapp://send?phone=1\""]), Early::Nothing, "a link leads there");
        assert_eq!(after("WhatsApp'ı kapat", &["close \"WhatsApp\""]), Early::Nothing);
        assert_eq!(after("bunu unut", &[]), Early::Nothing);
        assert_eq!(after("devam et", &["tap \"Devam\""]), Early::Reads);
    }

    /// A search begins beside the thought only where no app is named, so none ever goes on beside an app that opens for the same words.
    #[test]
    fn a_question_for_the_internet_opens_only_an_app_it_is_asked_in() {
        let catalog = catalog();
        for (text, is_searched_ahead, then) in [
            ("ligde lider kim", true, Early::Reads),
            ("WhatsApp'ın hissesi kaç dolar", false, Early::Reads),
            ("App Store'da en ucuz film hangisi", false, Early::Opens("com.apple.AppStore".into())),
        ] {
            assert!(public::surely(text, &[]), "{text}");
            assert_eq!(catalog.mentioned(text).is_none(), is_searched_ahead, "{text}");
            assert_eq!(early(text, None, &catalog, None, false), then, "{text}");
        }
    }

    #[test]
    fn an_app_that_is_to_be_closed_stays_where_it_is() {
        for text in ["WhatsApp", "WhatsApp'ı", "WhatsApp'ı hemen", "WhatsApp'ı hemen kapat", "WhatsApp uygulamasını", "WhatsApp ve App Store'u", "WhatsApp kapansın"] {
            assert_eq!(early(text, None, &catalog(), None, false), Early::Reads, "{text}");
        }
    }
}
