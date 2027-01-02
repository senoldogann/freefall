//! How the Mac is signed in with Claude, and what the owner has to know about it.

use std::time::{Duration, Instant};

use jiff::Zoned;
use tokio::sync::mpsc;
use tracing::{info, warn};

use super::Service;
use super::talk::{Conversation, judge};
use crate::brain::{self, BrainError};
use crate::core::account::{self, SignIn};
use crate::core::provider::{Provider, Trouble, explain};

const BETWEEN_LOOKS_AT_SIGN_IN: Duration = Duration::from_secs(6 * 60 * 60);

/// The same once a plan is used up: many owners go on with another account then. A look takes a tenth of a second.
const BETWEEN_LOOKS_AT_LIMIT: Duration = Duration::from_secs(60);

pub(super) type SignIns = (mpsc::UnboundedSender<SignIn>, mpsc::UnboundedReceiver<SignIn>);

/// Looks at the sign-in now and then. It ends after some weeks, and then nothing works any more.
pub(super) fn watch_sign_in() -> SignIns {
    let (tell, sign_ins) = mpsc::unbounded_channel();
    let teller = tell.clone();
    tokio::spawn(async move {
        while look_at_sign_in(&teller).await {
            tokio::time::sleep(BETWEEN_LOOKS_AT_SIGN_IN).await;
        }
    });
    (tell, sign_ins)
}

/// Returns whether anybody still wants to know.
async fn look_at_sign_in(tell: &mpsc::UnboundedSender<SignIn>) -> bool {
    match brain::sign_in().await {
        Ok(sign_in) => tell.send(sign_in).is_ok(),
        Err(error) => {
            warn!(%error, "cannot tell how claude is signed in");
            !tell.is_closed()
        }
    }
}

impl Service {
    /// They are about the owner's plan, which matters only while it is used.
    pub(super) fn notices(&self) -> Vec<String> {
        let sign_in = self.sign_in.as_ref().filter(|_| self.brains.provider() == Provider::ClaudePlan);
        sign_in.map(|sign_in| account::notices(sign_in, &self.talk.current.allowance(), &Zoned::now())).unwrap_or_default()
    }

    /// Takes in how the Mac is signed in. With another account nobody is asked any more who still knows the last one, and what
    /// was known about its plan is forgotten. Returns whether it is another one.
    pub(super) fn meet(&mut self, sign_in: SignIn) -> bool {
        let is_another = self.sign_in.as_ref().is_some_and(|last| sign_in.is_another(last));
        self.sign_in = Some(sign_in);
        if is_another {
            self.brains.meets_another_account();
        }
        if is_another && self.brains.provider() == Provider::ClaudePlan {
            info!("the Mac is signed in with another account");
            self.talk = Conversation::new(&self.brains.thinker());
            self.judge = judge(&self.talk.thinker);
        }
        is_another
    }

    /// Nothing that he waits for is to wait for this.
    pub(super) fn look_around(&mut self) {
        if self.beside.is_empty() && !self.has_work(true) {
            self.brains.look_around();
        }
    }

    /// Whoever has used up his plan may sign in with another account at any moment, and nobody tells.
    pub(super) fn look_at_limit(&mut self) {
        if self.talk.current.allowance().is_used_up() && self.looked_at_limit.elapsed() >= BETWEEN_LOOKS_AT_LIMIT {
            self.looked_at_limit = Instant::now();
            let tell = self.sign_ins.0.clone();
            tokio::spawn(async move { look_at_sign_in(&tell).await });
        }
    }

    /// Why whoever thinks did not answer, for the owner.
    pub(super) fn why_silent(&self, error: &BrainError) -> String {
        let trouble = error.trouble();
        if !matches!(trouble, Trouble::Costs | Trouble::Declined) {
            // a limit on his own plan is told with the time it comes back; a closed session is told first, waiting fixes nothing there
            let closed = self.sign_in.as_ref().is_some_and(|sign_in| !sign_in.logged_in);
            if !closed
                && self.brains.provider() == Provider::ClaudePlan
                && matches!(trouble, Trouble::Limit { .. } | Trouble::Wait { .. })
                && let Some(sentence) = self.talk.current.allowance().used_up_sentence(&Zoned::now())
            {
                return sentence;
            }
            if let Some(notice) = self.notices().into_iter().next() {
                return notice;
            }
        }
        explain(self.brains.provider(), trouble)
    }
}
