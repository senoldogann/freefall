//! Writes an account number that nobody has seen. The line holds its mask, the phone that read it has the number (`core::numbers`), and here it is
//! decided whether it may go into this field: where it was read without a word, anywhere else only with the owner's yes.

use super::{Agent, QUIET, Refusal, Stop, Trace, doubt, now, refuse};
use crate::consent::Inquiry;
use crate::abilities::Work;
use crate::core::action::Action;
use crate::core::atlas::Step;
use crate::core::command::Command;
use crate::core::numbers::{self, Mask, Place, Read};
use crate::core::screen::{self, Item, Role};
use crate::phone::PhoneError;
use crate::ports::{Device, Mind};

const NOT_OF_AN_ACCOUNT: &str = "only an account number that was cut short can be written by its mask, such as \"FI…0785\"; the number of a card, a code or a key cannot, so nothing was written";
/// Lines that send a text on without putting it into a field.
pub(super) const NOT_THIS_WAY: &str = "a text with a mask in it is not sent this way, so nothing was done: type the account number into its field";

/// What a line sends on besides what is typed into a field: to an app, a link, the clipboard, a plan or the internet.
pub(super) fn sends_on(action: &Action) -> Vec<&str> {
    match action {
        Action::Open { link: Some(link), .. } => vec![link],
        Action::Find { words, .. } => vec![words],
        Action::Schedule { task, .. } => vec![task],
        Action::Order(_, words) => words.iter().map(String::as_str).collect(),
        Action::Web(question) => vec![question],
        Action::Help(name, task) => vec![name, task],
        Action::Deed(deed) => match &deed.work {
            Work::Tell(Command::Copy(text)) => vec![text],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// `found` are the masks in `text`. Whoever calls has seen that the field takes text.
    pub(super) async fn write_number(&mut self, item: &Item, text: &str, found: Vec<Mask>) -> Result<(), Stop> {
        let meant = self.meant(found)?;
        let item = self.with_its_address(item.clone()).await?;
        let app = self.now.bundle_id.clone();
        let place = numbers::place(&self.now, item.is_web);
        // whoever shows it there knows it. A text with more than the number in it, or one that goes to somebody, is another matter
        let is_known_there = matches!(meant.as_slice(), [one] if text.trim() == one.mask && place.as_ref().is_some_and(|place| one.was_at(place)));
        let item = if is_known_there && !self.task.book.is_for_another() && !numbers::is_sent(&self.now) {
            item
        } else {
            self.ask_for_number(&meant, place.as_ref()).await?;
            // he had time to read, and the page may have gone on
            self.now = self.glance().await?;
            let Some(again) = screen::relocate(&item, &self.now).cloned() else { return refuse("the field is gone") };
            let again = self.with_its_address(again).await?;
            // the keyboard may have come up meanwhile, and then nobody is told the address: only the field itself tells then that it is still this page
            let is_same = again.object == item.object || numbers::place(&self.now, again.is_web) == place;
            if !is_same || numbers::has_left(&self.now, &app, place.as_ref()) {
                return refuse("the page changed while the owner was asked, so nothing was written");
            }
            again
        };
        if item.role != Role::Search {
            self.task.book.wrote(&self.now, text, now())?;
        }
        self.survey();
        let on_map = self.on_map(&item);
        self.said = std::mem::take(&mut self.said).and(text);
        let before = self.now.clone();
        let field = self.focus(&item).await?;
        let is_same = |one: &Item| one.object == field && one.is_focused && one.role == item.role && one.label == item.label;
        if numbers::has_left(&self.now, &app, place.as_ref()) || !self.now.items.iter().any(is_same) {
            return refuse("the field did not take the cursor, or the page went on, so nothing was written; look at it");
        }
        self.make_way()?;
        let ids: Vec<u64> = meant.iter().map(|read| read.id).collect();
        let written = self.phone.write_numbers(field, text, &ids).await;
        self.phone.let_go();
        self.steps.push(Step::Wrote(on_map));
        self.remember(None);
        self.has_changed_something |= item.role != Role::Search;
        self.written.push(text.to_owned());
        self.now = self.glance_on(QUIET).await?;
        self.is_unseen = true;
        self.is_covered(&item, &before);
        match written {
            Err(PhoneError::NotTyped) => doubt("the number did not arrive in the field; go back to the page where it stands, read it once more and try again"),
            written => Ok(written?),
        }
    }

    /// The one number that each mask stands for.
    fn meant(&self, found: Vec<Mask>) -> Result<Vec<Read>, Stop> {
        let mut meant: Vec<Read> = Vec::new();
        for mask in found {
            let Mask::Account(mask) = mask else { return refuse(NOT_OF_AN_ACCOUNT) };
            match self.task.numbers.with_mask(&mask).as_slice() {
                [one] if meant.iter().all(|read| read.id != one.id) => meant.push((*one).clone()),
                [_] => {}
                [] => return refuse(format!("no account number that shows as {mask} is known, so nothing was written; go back to the page where it stands and read it once more")),
                _ => return refuse(format!("two different account numbers that show as {mask} were read, so nobody can tell which is meant and nothing was written; end with need hand \"write the account number\"")),
            }
        }
        Ok(meant)
    }

    /// Asks him whatever the mode is. No answer is no.
    async fn ask_for_number(&mut self, meant: &[Read], place: Option<&Place>) -> Result<(), Stop> {
        let to = place.map_or_else(|| self.now.app.clone(), |place| place.name.clone());
        let line = |read: &Read| say!("{}, okunduğu yer: {}, yazılacağı yer: {to}", "{}, read on {}, goes to {to}", read.mask, read.read_at());
        let heading = self.heading(None);
        let card = Inquiry {
            question: say!("Bu hesap numarasını buraya yazayım mı?", "Should I write this account number here?"),
            place: [heading.as_str(), &to].into_iter().filter(|name| !name.is_empty()).collect::<Vec<_>>().join(", "),
            content: meant.iter().map(line).collect::<Vec<_>>().join("\n"),
            yes: say!("Yaz", "Write it"),
            vault: None,
        };
        let answer = self.task.consent.ask_owner(card).await;
        self.make_way()?;
        if answer == Some(true) {
            return Ok(());
        }
        self.denials += 1;
        let why = "the owner did not agree to this account number being written here, so nothing was written; do not try again".into();
        Err(Stop::Refused(Refusal { why, trace: if answer == Some(false) { Trace::Unwanted } else { Trace::Nothing } }))
    }
}
