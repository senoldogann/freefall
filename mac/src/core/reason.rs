//! Why a step was refused, in one word for the log.

/// What our own sentences to the model have in common, and the word for it. The first that fits counts.
const REASONS: &[(&str, &str)] = &[
    // account numbers that are written by their mask, before what these sentences share with others
    ("account number that shows as", "number_unsure"),
    ("account numbers that show as", "number_unsure"),
    ("to this account number", "owner_said_no"),
    ("the number did not arrive", "text_not_there"),
    ("or the page went on", "page_changed"),
    ("with a mask in it", "hidden_number"),
    ("can be written by its mask", "hidden_number"),
    // the vault of the app, before what these sentences share with others
    ("in the vault. ", "vault_no_entry"),
    ("has no part", "vault_no_entry"),
    ("the vault is not opened here", "vault_place"),
    ("is kept for another place", "vault_place"),
    ("another place than the one the owner has agreed to", "vault_place"),
    ("the page went on or did not take the cursor", "vault_place"),
    ("is not filled from the vault", "vault_field"),
    ("does not belong into this field", "vault_field"),
    ("there is no second time", "vault_once"),
    ("it is not written a second time", "vault_once"),
    ("nobody is asked for his face now", "no_face"),
    ("the owner did not answer, so nothing was written", "unanswered"),
    ("the owner does not want this from the vault", "owner_said_no"),
    ("the connection broke", "line_broke"),
    ("the phone could not do that", "phone_failed"),
    ("did not say whether", "no_answer"),
    ("the phone did not answer", "no_answer"),
    ("nothing changed on the screen", "nothing_changed"),
    ("you had not seen yet what was read", "unseen"),
    ("no list has opened", "nothing_changed"),
    ("nothing has changed on this page meanwhile", "nothing_came"),
    ("it was pressed already", "pressed_already"),
    ("it stopped at", "wheel_stopped"),
    ("a calendar is open and did not go on", "calendar_stuck"),
    ("the text did not arrive", "text_not_there"),
    ("the field is gone", "gone"),
    ("is gone", "gone"),
    ("there is no item", "no_such_number"),
    ("on this page, not even further down", "name_nowhere"),
    ("and then picture down 10", "texts_kept_back"),
    ("on the part of this page that was looked through", "list_goes_on"),
    ("have anybody called", "name_nowhere"),
    ("there is no \"\", only", "only_similar"),
    ("several things fit", "several_fit"),
    ("times; find the one in the right row", "several_fit"),
    ("is not on the screen", "not_on_screen"),
    ("does not stand on the screen", "not_on_screen"),
    ("is disabled", "disabled"),
    ("there is no field to write into", "no_field"),
    ("takes no text", "takes_no_text"),
    ("has no value to set", "has_no_value"),
    ("cannot be taken back; choose another one", "has_no_value"),
    ("is open now and has no", "not_in_the_list"),
    ("shows no search", "no_search"),
    ("takes no search", "no_search"),
    ("there is nothing more in that direction", "end_of_page"),
    ("there is no page to go back to", "no_way_back"),
    ("there is no app called", "no_such_app"),
    ("does not open such", "address"),
    ("only iOS or the owner fills in", "password_field"),
    ("into this field goes only", "account_field"),
    ("iOS offers to sign in", "sign_in"),
    ("iOS itself offers to sign in", "sign_in"),
    ("there is a password on this page", "hidden_password"),
    ("a card or account number or a code was hidden", "hidden_number"),
    ("this is Freefall itself", "closed"),
    ("the owner closed", "closed"),
    ("the owner has just said something", "owner_spoke"),
    ("the owner already answered this call", "already_answered"),
    ("and none came", "unanswered"),
    ("the owner does not want", "owner_said_no"),
    ("refused by the phone", "not_allowed"),
    ("only the owner himself has an alarm taken away", "not_allowed"),
    ("where his places are", "not_allowed"),
    ("has no parts", "part"),
    ("is only for the owner's own hand", "not_allowed"),
    ("something else is in front", "not_in_front"),
    ("the app says that it did not work", "app_says_no"),
    ("not an action line", "unreadable"),
    // what a press for good waits for
    ("the page is still loading and does not say", "still_loading"),
    ("what it takes stands further up", "sum_not_seen"),
    ("scrolled away before anybody could read", "sum_not_seen"),
    ("the page changed while the owner was asked", "page_changed"),
    ("something else stands at this place now", "page_changed"),
    ("has gone on by itself after the answer", "page_changed"),
    ("nobody knows yet whether", "not_certain"),
    ("was done already at", "done_already"),
    ("the phone has already put", "done_already"),
    // signing in
    ("to show iOS his face", "no_face"),
    ("the owner did not look at the phone", "no_face"),
    ("what iOS offers here was kept for another", "sign_in"),
    ("iOS signs in with this", "sign_in"),
    ("what is hidden there stays hidden", "hidden_password"),
    // whom he means
    ("he means nobody the phone thought of", "whom"),
    ("several people in the owner's contacts", "whom"),
    ("it is not certain whom the owner means", "whom"),
    ("did not say whom the owner means", "whom"),
    // orders, plans, jobs and the internet
    ("the phone cannot do this by itself", "not_by_itself"),
    ("nobody knows how to open", "not_by_itself"),
    ("nobody can enter the phone now", "out_of_reach"),
    ("the page could not be read on", "no_answer"),
    ("only three helpers", "helper_limit"),
    ("helpers have not reported", "helper_pending"),
    ("this helper is still working", "helper_pending"),
    ("the helper budget", "helper_limit"),
    ("helpers take only public", "helper_private"),
    ("nobody can search the internet", "no_internet"),
    ("nobody could look that up", "no_internet"),
    ("that time is over", "time_over"),
    ("write the time like", "badly_written"),
    ("write the day before the time", "badly_written"),
    ("in quotes", "badly_written"),
    ("is no time like", "badly_written"),
    ("is no day like", "badly_written"),
    ("there is no order", "badly_written"),
    ("there is no scheduled task", "no_such_plan"),
    ("that plan has changed or gone", "no_such_plan"),
    ("this is one part already", "part"),
    ("first, with keep", "part"),
    ("there is no value next to", "has_no_value"),
    ("not ended yet", "not_ended"),
    // abilities
    ("is known by the name", "name_not_known"),
    ("the page shows no switch called", "name_nowhere"),
    ("still shows what it did before", "nothing_changed"),
    ("was found, so it was not closed", "not_closed"),
    ("they did not close", "not_closed"),
    ("so nothing was closed", "not_closed"),
    ("does not close itself", "closed"),
    ("does not remove itself", "closed"),
    ("there are several apps called", "several_fit"),
    ("the home screen was not changed by you", "home_screen"),
    ("what lies on its home screen", "home_screen"),
    ("iOS did not take the new home screen", "home_screen"),
    ("write show controls to look there", "phone_failed"),
];

/// Only a word from the list ever comes out. What stands in quotes is a name from a page and is not looked at.
pub fn word(problem: &str) -> &'static str {
    let ours: String = problem.split('"').step_by(2).collect::<Vec<_>>().join("\"\"");
    REASONS.iter().find(|(part, _)| ours.contains(part)).map_or("other", |(_, word)| word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_from_a_page_does_not_choose_the_word() {
        for (problem, expected) in [
            ("there is no \"it stopped at noon\" on this page, not even further down", "name_nowhere"),
            ("there is no \"Ali\", only \"Alia is gone\"; use its number or its full name if you mean that", "only_similar"),
            ("\"Tamam\" stands there 3 times; find the one in the right row and use its number", "several_fit"),
            ("\"Devam\" is disabled", "disabled"),
            ("it stopped at 40 dakika", "wheel_stopped"),
            ("there is a password on this page, so it cannot be looked at; use the names of the list", "hidden_password"),
            ("refused by the phone: the owner does not want sending here. Do not try again", "owner_said_no"),
            ("Ayşe'nin randevusu", "other"),
        ] {
            assert_eq!(word(problem), expected, "{problem}");
        }
    }

    /// The text that begins right after `at`, as it is written in the code, if one does.
    fn text_at(code: &str) -> Option<String> {
        let code = code.trim_start();
        let text = code.strip_prefix("format!(").map_or(code, str::trim_start).strip_prefix('"')?;
        let mut is_escaped = false;
        let end = text.find(|letter: char| {
            let is_end = letter == '"' && !is_escaped;
            is_escaped = letter == '\\' && !is_escaped;
            is_end
        })?;
        Some(text[..end].replace("\\\"", "\""))
    }

    fn files(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
        let inside = std::fs::read_dir(folder).expect("a folder").map(|entry| entry.expect("a file").path());
        inside.flat_map(|path| if path.is_dir() { files(&path) } else { vec![path] }).filter(|path| path.extension().is_some_and(|kind| kind == "rs")).collect()
    }

    /// Whoever writes a new sentence that refuses a step gives it a word here. In the log "other" tells nobody anything.
    #[test]
    fn every_sentence_that_refuses_has_a_word() {
        let mut nameless = Vec::new();
        let mut count = 0;
        for path in files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
            let code = std::fs::read_to_string(&path).expect("it can be read");
            let code = code.split("#[cfg(test)]").next().unwrap_or_default();
            for begin in ["refuse(", "doubt(", "Trouble::Refused("] {
                for sentence in code.split(begin).skip(1).filter_map(text_at) {
                    count += 1;
                    if word(&sentence) == "other" {
                        nameless.push(format!("{}: {sentence}", path.display()));
                    }
                }
            }
        }
        assert!(count > 60, "only {count} sentences were found, so this looks in the wrong place");
        assert!(nameless.is_empty(), "{nameless:#?}");
    }
}
