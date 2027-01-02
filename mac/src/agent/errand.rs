//! What our app does on the phone without the screen.

use std::time::Duration;

use jiff::civil::Date;
use tokio::sync::oneshot;

use super::{Agent, Errand, Hands, Next, OrderReply, Outcome, Stop, doubt, now, refuse};
use crate::consent::{self, Question, Step};
use crate::core::action::Action;
use crate::core::guard::Risk;
use crate::core::job::Gate;
use crate::core::ledger::State;
use crate::core::order::{self, Order};
use crate::core::prompt;
use crate::core::public;
use crate::core::screen::Screen;
use crate::core::words::fold;
use crate::jobs::Book;
use crate::ports::{Device, Mind};
use crate::store::StoreError;

/// Taking longer than this, an order counts as failed. The weather comes from the internet.
const HANDS_PATIENCE: Duration = Duration::from_secs(5);

/// The phone may have to ask iOS and the owner before it watches a place, and waits for his answer.
const WATCH_PATIENCE: Duration = Duration::from_secs(60);

/// The phone may have to ask the owner whom he means, and gives him 40 s for it.
const WHO_PATIENCE: Duration = Duration::from_secs(45);
/// The phone gives itself 5 s to find out where the owner is and 6 s for the places.
const NEAR_PATIENCE: Duration = Duration::from_secs(13);

const WEATHER: &str = "com.apple.weather";

/// What our app says about a name (`KnownPeople.Failure`).
const NOT_ALLOWED: &str = "notAllowed";
const UNKNOWN: &str = "unknown";
const NOBODY_OF_THEM: &str = "nobodyOfThem";
const TOO_MANY: &str = "tooMany";

/// Whether his words are the whole question about the weather there. Then they are being looked up already. Where the place came out of the
/// memory, or the day out of the talk before, nobody who has only his words would know it.
fn is_all_said(request: &str, place: &str, before: &str) -> bool {
    before.is_empty() && fold(request).contains(fold(place).trim_end()) && public::surely(request, &[])
}

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Tells the weather. Where Apple does not give it to our app, Hava Durumu has the one here; for another place it would have
    /// to be searched there first, and the internet is faster (4 instead of 14 s, 2026-12-27).
    pub(super) async fn tell_weather(&mut self, order: Order, day: Date, place: Option<&str>) -> Result<Next, Stop> {
        let why = match self.hand_over(order).await {
            Err(Stop::Refused(why)) => why,
            told => return told,
        };
        if let Some(place) = place.filter(|_| self.task.web.is_some()) {
            // the same that our app tells of a day; whoever wants the wind or an hour is sent to the internet by Claude itself
            let question = say!("{place}, {day}: hava nasıl olacak, en düşük ve en yüksek sıcaklık kaç derece, yağış bekleniyor mu?", "{place}, {day}: what will the weather be like, what are the lowest and highest temperatures, and is rain or snow expected?");
            return self.look_up(if is_all_said(self.task.request, place, &self.task.before) { self.task.request } else { &question }, None).await;
        }
        let Some(app) = self.catalog.name(WEATHER).filter(|_| self.phone.is_in_reach()).map(str::to_owned) else { return Err(Stop::Refused(why)) };
        // whoever thinks without a search of the internet
        self.have_screen(&Action::Open { app: app.clone(), link: None }, &Screen::default()).await?;
        let line = match place {
            Some(place) => {
                self.find(&app, place).await?;
                format!("find \"{app}\" \"{place}\"")
            }
            None => {
                self.open(&app, None).await?;
                format!("open \"{app}\"")
            }
        };
        Ok(Next::Instead { line, text: format!("the phone cannot tell it by itself, so {app} is open; go on there") })
    }

    /// Puts whom the owner means in the place of every name in braces, as his contacts write it. The list of them stays on the phone.
    pub(super) async fn with_people(&mut self, action: Action) -> Result<Action, Stop> {
        for name in action.people() {
            if !self.people.iter().any(|(said, _)| *said == name) {
                let (meant, is_stranger) = self.who(&name).await?;
                // what was to be proven of the one that was heard is proven of the one that was meant
                self.task.book.call(&name, &meant)?;
                self.people.push((name.clone(), meant));
                if is_stranger {
                    self.strangers.push(name);
                }
            }
        }
        let people = &self.people;
        Ok(action.with_people(|name| people.iter().find(|(said, _)| said == name).map_or(name, |(_, meant)| meant).to_owned()))
    }

    /// Asks the phone, which asks the owner if it is not certain. Nobody goes on with a name that is in doubt. The answer says
    /// whether the contacts know nobody of that name, which is the one answer that shortens the way.
    async fn who(&mut self, name: &str) -> Result<(String, bool), Stop> {
        let Some(hands) = self.task.hands.clone() else { return Ok((name.to_owned(), false)) };
        let id = format!("{:016x}", rand::random::<u64>());
        let answer = deliver(&hands, &mut self.task.book, &id, &Order::Person { text: name.to_owned() }, None).await.map_err(|error| Stop::Broken(error.into()))?;
        match answer {
            Some(Ok(meant)) => Ok((meant, false)),
            // nobody can look there, or nobody in it sounds like that: he is looked for as he was heard
            Some(Err(why)) if [order::NO_APP, order::OLD_APP, NOT_ALLOWED, UNKNOWN].contains(&why.as_str()) => {
                tracing::info!(why, "a name stays as it was heard");
                Ok((name.to_owned(), why == UNKNOWN))
            }
            Some(Err(why)) if why == NOBODY_OF_THEM => refuse(format!("the owner says that by \"{name}\" he means nobody the phone thought of; end with fail, say that nobody in his contacts is written like that and ask how the contacts write the name")),
            Some(Err(why)) if why == TOO_MANY => refuse(format!("several people in the owner's contacts are called \"{name}\"; end with fail and ask him for the family name, too")),
            Some(Err(why)) => refuse(format!("it is not certain whom the owner means by \"{name}\" ({why}); end with fail")),
            _ => refuse(format!("the phone did not say whom the owner means by \"{name}\"; end with fail")),
        }
    }

    /// Before a plan of a place is made, the app has to be able to watch it. Else nothing is planned, and he hears why.
    pub(super) async fn watch(&mut self, place: String) -> Result<(), Stop> {
        let cannot = |why: String| Err(Stop::Ended(Box::new(Outcome::Failed(why))));
        let without_app = || say!("Bunu planlamak için telefonundaki Freefall gerekiyor. Aç ve bir daha söyle; eskiyse güncelle.", "Freefall on your phone has to watch the place for this. Open it and ask again, or update it.");
        let Some(hands) = self.task.hands.clone() else { return cannot(without_app()) };
        let id = format!("{:016x}", rand::random::<u64>());
        match deliver(&hands, &mut self.task.book, &id, &Order::Watch { place }, None).await.map_err(|error| Stop::Broken(error.into()))? {
            Some(Ok(_)) => Ok(()),
            Some(Err(why)) if [order::NO_APP, order::OLD_APP].contains(&why.as_str()) => cannot(without_app()),
            // the app says why in words for him
            Some(Err(why)) => cannot(why),
            None => cannot(say!("Telefonun yeri izleyip izleyemeyeceğini söylemedi, o yüzden planlamadım.", "Your phone didn't say whether it can watch the place, so I didn't plan it.")),
        }
    }

    /// Has our app do something without the screen.
    pub(super) async fn hand_over(&mut self, order: Order) -> Result<Next, Stop> {
        let is_question = order.is_question();
        let leaves_nothing = order.leaves_nothing();
        if !leaves_nothing {
            self.may_change()?;
            self.heard_first()?;
            // the book tells the same alarm in other words from a second one, and this one would not know of the first
            if self.task.book.may_be_lost() {
                return refuse("refused by the phone: nothing here would remember that it was set, so it could be there twice. The owner was not asked. End with fail and say that the phone cannot set this by itself yet");
            }
        }
        let talk = prompt::exchanges(&self.task.before);
        if matches!(order, Order::Silence { .. }) && !order::speaks_of_alarms(&self.owner) && !talk.iter().any(|(said, _)| order::speaks_of_alarms(said)) {
            return refuse("only the owner himself has an alarm taken away, and he did not speak of one");
        }
        if matches!(order, Order::Here { .. }) && self.task.book.is_for_another() {
            return refuse("only the owner himself says where his places are");
        }
        let other_way = if self.phone.is_in_reach() { "do it on the screen" } else { "end with fail" };
        let Some(hands) = self.task.hands.clone() else { return refuse(format!("the phone cannot do this by itself now; {other_way}")) };
        // he may have set it himself while the line was gone. It is written down only after his yes: what stands open in the book is told to our app
        // without a question if this Mac stops now. What was told before the break only gets its number again
        let is_new_after_break = !leaves_nothing && self.task.book.is_new_after_break(&order);
        // a television can say "alarmları kapat", too, and he would oversleep. About the one that he has just been told of he may have thought better
        let is_overheard = !self.task.is_called && matches!(&order, Order::Silence { text } if !talk.last().is_some_and(|(said, heard)| order::speaks_of_alarms(said) && order::tells_time(heard, text)));
        if is_new_after_break || is_overheard {
            if let Some(why) = self.task.book.doubt() {
                return refuse(why);
            }
            // the page that is open has nothing to do with it, and another one would make it another card
            let (title, goal) = (order.title(), self.task.book.goal());
            let risk = if is_overheard { Risk::Delete } else { Risk::Plan };
            let question = Question { risk, times: 0, owner: &self.owner, people: &self.people, part: &goal, app: "Freefall", page: "", control: &title, written: &[], trail: &[], page_says: None, is_his: false, failed: None };
            let step = self.task.consent.ask(&question, self.task.book.answer()).await;
            self.make_way()?;
            match step {
                Step::Go => {}
                Step::AskOwner => return Err(Stop::Ended(Box::new(Outcome::Needs(Gate::answer(consent::for_owner(&question), now()))))),
                _ => {
                    self.task.book.decline(consent::for_owner(&question))?;
                    return refuse("the owner does not want this now; perhaps he has done it himself. End with done and say so");
                }
            }
        }
        let (id, order, prior) = if leaves_nothing {
            (format!("{:016x}", rand::random::<u64>()), order, None)
        } else {
            let intended = self.task.book.intend_order(&order, now())?;
            if intended.is_err() {
                self.not_elsewhere()?;
            }
            intended.or_else(refuse)?
        };
        match deliver(&hands, &mut self.task.book, &id, &order, prior).await? {
            Some(Ok(text)) => {
                self.told.push(text.clone());
                return Ok(Next::Said { text, is_question });
            }
            Some(Err(why)) => return refuse(format!("the phone cannot do this by itself ({why}); {other_way}")),
            None => {}
        }
        if leaves_nothing {
            return refuse(format!("the phone did not answer; {other_way}"));
        }
        doubt("the phone did not say whether it did this. Do not do it another way, or it may be there twice; end with fail and say that it is not certain")
    }
}

/// Only a newly issued number on its first delivery can treat an unreadable history as a definite refusal.
async fn deliver(hands: &Hands, book: &mut Book<'_>, id: &str, order: &Order, prior: Option<State>) -> Result<Option<Result<String, String>>, StoreError> {
    // whatever takes long on the phone has its own limit there, and asking the same again would only wait for it twice
    let tries = if order.names_somebody() || matches!(order, Order::Near { .. } | Order::Watch { .. }) { 1 } else { 2 };
    let mut result = None;
    for attempt in 0..tries {
        let (reply, answer) = oneshot::channel();
        // an app that has gone does not answer
        let _ = hands.send(Errand { id: id.to_owned(), order: order.clone(), reply: OrderReply(reply) });
        let patience = match order {
            order if order.names_somebody() => WHO_PATIENCE,
            Order::Near { .. } => NEAR_PATIENCE,
            Order::Watch { .. } => WATCH_PATIENCE,
            _ => HANDS_PATIENCE,
        };
        if let Ok(Ok(receipt)) = tokio::time::timeout(patience, answer).await {
            result = receipt.answer(!order.leaves_nothing() && (prior.is_some() || attempt != 0));
            break;
        }
    }
    // A question says nothing about the preceding action. A missing receipt cannot undo an earlier positive one.
    if !order.leaves_nothing() {
        match &result {
            Some(Ok(_)) => book.settle(State::Confirmed)?,
            Some(Err(_)) => book.settle(State::Absent)?,
            None if prior != Some(State::Confirmed) => book.settle(State::Unknown)?,
            None => {}
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn an_unreadable_receipt_refuses_only_a_new_keys_first_delivery() {
        use crate::companion::FromApp;
        use crate::jobs::find;
        use crate::store::Passing;
        use tokio::sync::mpsc;

        let now = jiff::civil::DateTime::default();
        for (old, miss_first, flag, expected) in [
            (None, false, true, State::Absent),
            (None, true, true, State::Unknown),
            (Some(State::Intended), false, true, State::Unknown),
            (Some(State::Unknown), false, true, State::Unknown),
            (Some(State::Confirmed), false, true, State::Confirmed),
            (Some(State::Absent), false, true, State::Unknown),
            (None, true, false, State::Absent),
        ] {
            let mut store = Passing::default();
            let order = Order::Timer { seconds: 1 };
            if let Some(state) = old {
                let mut first = Book::new(&mut store, "fixture", "fixture", None);
                first.intend_order(&order, now).expect("kept").expect("intended");
                first.settle(state).expect("kept");
            }
            let mut book = Book::new(&mut store, "fixture", "fixture", None);
            let (id, order, prior) = book.intend_order(&order, now).expect("kept").expect("intended");
            assert_eq!(prior, old);
            let (hands, mut incoming) = mpsc::unbounded_channel::<Errand>();
            let app = async {
                // Hold the first reply past the timeout, as when a receipt got lost after the phone acted.
                let _lost = if miss_first {
                    let first = incoming.recv().await.expect("first delivery");
                    assert_eq!(first.id, id);
                    Some(first.reply)
                } else { None };
                let heard = incoming.recv().await.expect("expected delivery");
                assert_eq!(heard.id, id);
                let mut line = serde_json::json!({"type":"did", "id":id, "is_done":false, "text":"fixture"});
                if flag { line["prior_unknown"] = true.into(); }
                let FromApp::Did { receipt, .. } = serde_json::from_value(line).expect("receipt") else { panic!("not a receipt") };
                heard.reply.0.send(receipt).expect("waiting");
            };
            let (answer, ()) = tokio::join!(deliver(&hands, &mut book, &id, &order, prior), app);
            let expected_answer = (expected == State::Absent).then(|| Err("fixture".to_owned()));
            assert_eq!(answer.expect("kept"), expected_answer);
            assert!(incoming.try_recv().is_err(), "nothing is sent after the receipt");
            assert_eq!(find(&store, "fixture").expect("present").ledger[0].state, expected);
        }
    }

    #[test]
    fn his_words_ask_for_the_weather_only_if_the_place_and_nothing_before_is_in_them() {
        assert!(is_all_said("Ankara'da yarın hava nasıl", "Ankara", ""));
        for (request, place, before) in [
            ("Yarın hava nasıl", "Ankara", ""),
            ("Ankara'da hava nasıl olacak", "Ankara", "<before>\nhe said: yarın Londra'da hava nasıl\n</before>\n"),
            ("Ankara'da yarın hava nasılsa anneme yaz", "Ankara", ""),
        ] {
            assert!(!is_all_said(request, place, before), "{request}");
        }
    }
}
