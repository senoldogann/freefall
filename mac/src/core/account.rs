//! What the owner has to know about the Claude his Mac thinks with: when the sign-in ends, when he has used up what his
//! plan gives him, and that nothing he would have to pay for is ever used.

use std::collections::BTreeMap;

use jiff::{Timestamp, ToSpan, Zoned};
use serde::Deserialize;

use super::schedule::TURKISH_MONTHS;

/// How the Mac is signed in, as `claude auth status` tells it (Claude Code 2.1.358).
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SignIn {
    pub logged_in: bool,
    pub login_expires_at: Option<Timestamp>,
    /// Whose plan it is. Only to notice that it is somebody else's; it is shown to nobody and never written down.
    org_id: Option<String>,
    email: Option<String>,
}

impl SignIn {
    /// Whether the Mac is signed in with another account by now. What was known about the plan holds no longer then.
    pub fn is_another(&self, last: &Self) -> bool {
        self.logged_in && (&self.org_id, &self.email) != (&last.org_id, &last.email)
    }
}

/// How much of the plan is used. Claude sends it along with every answer.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Allowance {
    pub status: String,
    /// Seconds since 1970.
    pub resets_at: i64,
    /// What goes beyond the plan costs money.
    pub is_using_overage: bool,
    pub unified_windows: BTreeMap<String, Window>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Window {
    /// From 0 to 1.
    pub utilization: f64,
    pub resets_at: i64,
}

impl Allowance {
    pub fn is_used_up(&self) -> bool {
        self.status == "rejected"
    }

    /// What he hears when his plan is used up, with the time it comes back.
    pub fn used_up_sentence(&self, now: &Zoned) -> Option<String> {
        (self.is_used_up() && self.resets_at > now.timestamp().as_second())
            .then(|| format!("Claude hakkın doldu. Yenilenme: {}.", moment(self.resets_at, now)))
    }
}

/// The owner is reminded this long before the sign-in ends.
const DAYS_AHEAD: i64 = 7;
/// From here on he is told what to do as well.
const DAYS_TO_ACT: i64 = 3;
const NEARLY_USED_UP: f64 = 0.9;
const RENEW: &str = "Mac'te Terminal'i açıp claude auth login yaz.";

/// What to show him now, the most urgent first.
pub fn notices(sign_in: &SignIn, allowance: &Allowance, now: &Zoned) -> Vec<String> {
    let mut notices = Vec::new();
    if !sign_in.logged_in {
        notices.push(format!("Mac'indeki Claude oturumu kapalı. {RENEW}"));
    } else if let Some(end) = sign_in.login_expires_at.filter(|end| *end <= now.timestamp() + (24 * DAYS_AHEAD).hours()) {
        // it stands on the first page every day, so it is short until there is something to be done
        let is_soon = end <= now.timestamp() + (24 * DAYS_TO_ACT).hours();
        notices.push(if is_soon { format!("Mac'indeki Claude oturumunun son günü {}. Yenilemek için {RENEW}", day(end, now)) } else { format!("Claude oturumunun son günü: {}", day(end, now)) });
    }
    if let Some(sentence) = allowance.used_up_sentence(now) {
        notices.push(sentence);
    } else if let Some(window) = allowance.unified_windows.values().filter(|window| window.utilization >= NEARLY_USED_UP && window.resets_at > now.timestamp().as_second()).max_by(|one, other| one.utilization.total_cmp(&other.utilization)) {
        notices.push(format!("Claude hakkının %{:.0} kadarı doldu. Yenilenme: {}.", window.utilization * 100.0, moment(window.resets_at, now)));
    }
    notices
}

fn day(time: Timestamp, now: &Zoned) -> String {
    let time = time.to_zoned(now.time_zone().clone());
    format!("{} {}", time.day(), TURKISH_MONTHS[time.month() as usize - 1])
}

/// "14.30", or "3 Ocak 14.30" if that is not today.
fn moment(seconds: i64, now: &Zoned) -> String {
    let Ok(time) = Timestamp::from_second(seconds) else { return "bilinmiyor".into() };
    let clock = time.to_zoned(now.time_zone().clone());
    let hour = clock.strftime("%H.%M").to_string();
    if clock.date() == now.date() { hour } else { format!("{} {hour}", day(time, now)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Zoned {
        "2026-12-25T10:00:00+02:00[Europe/Helsinki]".parse().expect("a time")
    }

    fn sign_in(end: &str) -> SignIn {
        serde_json::from_str(&format!(r#"{{"loggedIn":true,"authMethod":"claude.ai","loginExpiresAt":"{end}"}}"#)).expect("a sign-in")
    }

    #[test]
    fn another_account_is_told_from_the_same_one() {
        let sign_in = |json: &str| serde_json::from_str::<SignIn>(json).expect("a sign-in");
        let first = sign_in(r#"{"loggedIn":true,"orgId":"one","email":"a@example.org","loginExpiresAt":"2027-01-03T10:00:00Z"}"#);
        assert!(sign_in(r#"{"loggedIn":true,"orgId":"two","email":"b@example.org"}"#).is_another(&first));
        // the same again after it was renewed, and nobody at all
        assert!(!sign_in(r#"{"loggedIn":true,"orgId":"one","email":"a@example.org","loginExpiresAt":"2027-02-03T10:00:00Z"}"#).is_another(&first));
        assert!(!sign_in(r#"{"loggedIn":false}"#).is_another(&first));
    }

    #[test]
    fn a_sign_in_that_ends_soon_is_told_in_time() {
        let told = |end: &str| notices(&sign_in(end), &Allowance::default(), &now());
        assert_eq!(told("2026-12-31T23:30:00.185Z"), ["Claude oturumunun son günü: 1 Ocak"]);
        assert_eq!(told("2026-12-27T23:30:00.185Z"), ["Mac'indeki Claude oturumunun son günü 28 Aralık. Yenilemek için Mac'te Terminal'i açıp claude auth login yaz."]);
        assert!(told("2027-01-03T05:24:22.185Z").is_empty());
        assert_eq!(notices(&SignIn::default(), &Allowance::default(), &now()).len(), 1);
    }

    #[test]
    fn a_limit_is_told_with_its_end() {
        let told = |text: &str| notices(&sign_in("2027-02-01T00:00:00Z"), &serde_json::from_str(text).expect("an allowance"), &now());
        // 12:30 and the next day in Helsinki
        assert_eq!(told(r#"{"status":"rejected","resetsAt":1798194600}"#), ["Claude hakkın doldu. Yenilenme: 12.30."]);
        assert_eq!(told(r#"{"status":"rejected","resetsAt":1798279200}"#), ["Claude hakkın doldu. Yenilenme: 26 Aralık 12.00."]);
        assert_eq!(
            told(r#"{"status":"allowed_warning","resetsAt":1798194600,"unifiedWindows":{"five_hour":{"utilization":0.93,"resetsAt":1798194600,"status":"allowed_warning"},"seven_day":{"utilization":0.2,"resetsAt":1798279200}}}"#),
            ["Claude hakkının %93 kadarı doldu. Yenilenme: 12.30."]
        );
        assert!(told(r#"{"status":"allowed","resetsAt":1798194600,"unifiedWindows":{"five_hour":{"utilization":0.08,"resetsAt":1798194600}}}"#).is_empty());
        // what is over is over
        assert!(told(r#"{"status":"rejected","resetsAt":1798100000}"#).is_empty());
    }

    #[test]
    fn the_sentence_for_his_own_plan_carries_the_time_it_comes_back() {
        let sentence = |text: &str| serde_json::from_str::<Allowance>(text).expect("an allowance").used_up_sentence(&now());
        assert_eq!(sentence(r#"{"status":"rejected","resetsAt":1798279200}"#).as_deref(), Some("Claude hakkın doldu. Yenilenme: 26 Aralık 12.00."));
        assert_eq!(sentence(r#"{"status":"rejected","resetsAt":1798100000}"#), None);
        assert_eq!(sentence(r#"{"status":"allowed","resetsAt":1798279200}"#), None);
    }
}
