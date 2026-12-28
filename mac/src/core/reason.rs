//! Why a step was refused, in one word for the log.

/// What our own sentences to the model have in common, and the word for it. The first that fits counts.
const REASONS: &[(&str, &str)] = &[
    ("the connection broke", "line_broke"),
    ("the phone could not do that", "phone_failed"),
    ("did not say whether", "no_answer"),
    ("the phone did not answer", "no_answer"),
    ("nothing changed on the screen", "nothing_changed"),
    ("it was pressed already", "pressed_already"),
    ("it stopped at", "wheel_stopped"),
    ("the text did not arrive", "text_not_there"),
    ("the field is gone", "gone"),
    ("is gone", "gone"),
    ("there is no item", "no_such_number"),
    ("on this page, not even further down", "name_nowhere"),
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
    ("shows no search", "no_search"),
    ("takes no search", "no_search"),
    ("there is nothing more in that direction", "end_of_page"),
    ("there is no page to go back to", "no_way_back"),
    ("there is no app called", "no_such_app"),
    ("does not open such", "address"),
    ("only iOS or the owner fills in", "password_field"),
    ("into this field goes only", "account_field"),
    ("iOS offers to sign in", "sign_in"),
    ("there is a password on this page", "hidden_password"),
    ("a card or account number or a code was hidden", "hidden_number"),
    ("this is Freefall itself", "closed"),
    ("the owner closed", "closed"),
    ("and none came", "unanswered"),
    ("refused by the phone", "not_allowed"),
    ("something else is in front", "not_in_front"),
    ("the app says that it did not work", "app_says_no"),
    ("not an action line", "unreadable"),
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
            ("Ayşe'nin randevusu", "other"),
        ] {
            assert_eq!(word(problem), expected, "{problem}");
        }
    }
}
