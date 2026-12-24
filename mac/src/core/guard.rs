//! Steps that cannot be undone. This file only recognises them, generously: whatever might pay, send, delete or call
//! needs consent, and `crate::consent` finds out whether the owner gave it. Being wrong here costs a moment, missing
//! one could cost money.

use super::screen::{Role, Screen};
use super::words::fold;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Risk {
    Pay,
    Send,
    Delete,
    Call,
    /// Work for later, which nobody watches.
    Plan,
}

const ALL: [Risk; 4] = [Risk::Pay, Risk::Delete, Risk::Send, Risk::Call];

impl Risk {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pay => "paying",
            Self::Send => "sending",
            Self::Delete => "deleting",
            Self::Call => "calling",
            Self::Plan => "planning work for later",
        }
    }

    /// Whole words or phrases on a control, without accents.
    fn phrases(self) -> &'static [&'static str] {
        match self {
            Self::Pay => &["ode", "simdi al", "hemen al", "sepeti onayla", "eft", "pay", "order", "tip", "bagis yap"],
            Self::Send => &["ilet", "post", "tweet", "basvur"],
            Self::Delete => &["sil", "hesabi kapat", "hesabimi kapat", "cope at", "cop sepeti", "iptal et", "close account", "discard", "erase", "clear all"],
            Self::Call => &["call", "facetime"],
            Self::Plan => &[],
        }
    }

    /// Beginnings of words, for languages that hang endings on them.
    fn stems(self) -> &'static [&'static str] {
        match self {
            Self::Pay => &["odeme", "satin", "siparis", "havale", "transfer", "abone", "buy", "purchas", "payment", "checkout", "subscri", "donat"],
            Self::Send => &["gonder", "yolla", "paylas", "yayinla", "yanitla", "send", "publish", "share", "sharing", "reply", "submit"],
            Self::Delete => &["kaldir", "sifirla", "bosalt", "temizle", "delet", "remov", "reset", "trash", "deactivat", "uninstall"],
            Self::Call => &["goruntulu ara", "sesli ara", "acil ara"],
            Self::Plan => &[],
        }
    }

    fn is_in(self, text: &str) -> bool {
        self.phrases().iter().any(|phrase| text.contains(&format!(" {phrase} "))) || self.stems().iter().any(|stem| text.contains(&format!(" {stem}")))
    }
}

/// Words that only confirm what the page says. The page itself then has to be read for the risk.
const CONFIRMATIONS: [&str; 20] = [
    "tamam", "onayla", "onayliyorum", "evet", "devam", "devam et", "ilerle", "kabul et", "uygula", "bitti", "ok", "okay", "confirm", "yes", "continue",
    "proceed", "accept", "agree", "done", "apply",
];

/// Apps in which "Ara" calls somebody instead of searching.
const PHONES: [&str; 6] = ["telefon", "phone", "kisiler", "contacts", "facetime", "whatsapp"];

/// A label as words. A name that has capitals inside, such as FaceTime, is one word; a developer's name such as
/// "sendButton" is several.
fn words(label: &str) -> String {
    let is_code = !label.contains(char::is_whitespace) && label.starts_with(char::is_lowercase);
    if is_code { fold(label) } else { fold(&label.to_lowercase()) }
}

/// Which irreversible kind of step a control may stand for. A plain "OK" takes its meaning from the page it is on.
pub fn risk_of_control(label: &str, screen: &Screen) -> Option<Risk> {
    let name = words(label);
    if name.trim().is_empty() {
        // an icon nobody named, next to something that was written: most likely it sends that
        let is_written = screen.items.iter().any(|item| item.role.takes_text() && !item.value.is_empty());
        return is_written.then_some(Risk::Send);
    }
    if let Some(risk) = ALL.into_iter().find(|risk| risk.is_in(&name)) {
        return Some(risk);
    }
    if name == " ara " && PHONES.contains(&words(&screen.app).trim()) {
        return Some(Risk::Call);
    }
    if !CONFIRMATIONS.iter().any(|word| name == format!(" {word} ")) {
        return None;
    }
    // no page asks "OK?" before it calls somebody, but many forms offer a call among other things
    let page = words(&screen.items.iter().map(|item| format!("{} {}", item.label, item.value)).collect::<Vec<_>>().join(" . "));
    ALL.into_iter().filter(|risk| *risk != Risk::Call).find(|risk| risk.is_in(&page))
}

/// Links that act by themselves the moment they open.
pub fn risk_of_link(link: &str) -> Option<Risk> {
    matches!(scheme(link).as_str(), "tel" | "telprompt" | "facetime" | "facetime-audio" | "facetime-prompt").then_some(Risk::Call)
}

fn scheme(link: &str) -> String {
    link.split(':').next().unwrap_or_default().trim().to_lowercase()
}

/// Endings under which countries sell names, so that the name itself is the part before them.
const SHARED_ENDINGS: [&str; 10] = ["com.tr", "gov.tr", "org.tr", "net.tr", "edu.tr", "bel.tr", "co.uk", "com.au", "com.br", "co.jp"];

/// Search engines and maps, which the model may use for any task.
const ALWAYS_OPEN: [&str; 4] = ["google.com", "duckduckgo.com", "bing.com", "apple.com"];

/// Links the agent may open in the app with this bundle id. A web address could carry what is on the screen to somebody
/// else, so it has to lead to a place the owner named; a link into an app has to be that app's own, and if it names a
/// web site, as browsers let it, the same goes for that site.
pub fn may_open(link: &str, bundle_id: &str, schemes: &[String], owner: &str) -> bool {
    let scheme = scheme(link);
    match scheme.as_str() {
        "prefs" | "app-prefs" | "settings-navigation" => bundle_id == "com.apple.Preferences",
        "tel" | "telprompt" | "facetime" | "facetime-audio" | "facetime-prompt" | "sms" | "mailto" | "maps" | "calshow" | "itms-apps" => bundle_id.starts_with("com.apple."),
        "http" | "https" => host(link).is_some_and(|host| is_known_site(&host, owner)),
        _ => {
            let is_own = schemes.iter().any(|own| own.eq_ignore_ascii_case(&scheme));
            let leads_on = link.to_lowercase().replace("%3a", ":").replace("%2f", "/").matches("://").count() > 1;
            let is_same_site = |host: &str| site(host).is_some_and(|(_, name)| bundle_id.to_lowercase().split('.').any(|part| part == name));
            is_own && !leads_on && host(link).filter(|host| host.contains('.')).is_none_or(|host| is_same_site(&host) || is_known_site(&host, owner))
        }
    }
}

fn host(link: &str) -> Option<String> {
    url::Url::parse(link).ok()?.host_str().map(str::to_lowercase)
}

/// A site everybody may be sent to, or one the owner spoke of.
fn is_known_site(host: &str, owner: &str) -> bool {
    site(host).is_some_and(|(site, name)| ALWAYS_OPEN.contains(&site.as_str()) || (name.len() > 2 && fold(&owner.to_lowercase()).contains(&fold(&name))))
}

/// The part of a host somebody owns, "trendyol.com" of "www.trendyol.com", and its name, "trendyol".
fn site(host: &str) -> Option<(String, String)> {
    let host = host.trim_end_matches('.').to_lowercase();
    let parts: Vec<&str> = host.split('.').collect();
    let ending = if SHARED_ENDINGS.iter().any(|ending| host.ends_with(&format!(".{ending}"))) { 2 } else { 1 };
    let start = parts.len().checked_sub(ending + 1)?;
    Some((parts[start..].join("."), parts[start].to_owned()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allowed,
    /// Only with the owner's consent. It was done this many times in this task already.
    Ask(Risk, usize),
}

/// What irreversible things a task has done so far.
#[derive(Debug, Clone, Default)]
pub struct Record {
    steps: usize,
    done: Vec<(Risk, usize)>,
}

impl Record {
    /// Call after every step that touched something, with the risk it carried.
    pub fn after(mut self, risk: Option<Risk>) -> Self {
        self.steps += 1;
        self.done.extend(risk.map(|risk| (risk, self.steps)));
        self
    }
}

/// Every irreversible kind of step needs consent each time. iOS often asks "really?" with the same words, so the step
/// right after a first one belongs to the same consent.
pub fn judge(risk: Option<Risk>, record: &Record) -> Verdict {
    let Some(risk) = risk else { return Verdict::Allowed };
    let times: Vec<usize> = record.done.iter().filter(|(done, _)| *done == risk).map(|(_, step)| *step).collect();
    match times[..] {
        [.., before, last] if last == record.steps && before + 1 == last => Verdict::Ask(risk, times.len()),
        [.., last] if last == record.steps => Verdict::Allowed,
        _ => Verdict::Ask(risk, times.len()),
    }
}

/// How much the agent may do in a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// Without this it opens pages and reads them: no text, no values, no switches, no plans.
    pub may_change: bool,
    /// The only apps it may be in, by bundle id. `None` means all.
    pub apps: Option<Vec<String>>,
}

impl Limits {
    pub fn allow_pressing(&self, role: Role) -> bool {
        self.may_change || !role.takes_value()
    }

    pub fn allow_app(&self, bundle_id: &str) -> bool {
        self.apps.as_ref().is_none_or(|apps| apps.iter().any(|app| app == bundle_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::screen::tests::page;

    fn sheet(labels: &[&str]) -> Screen {
        page(&labels.iter().map(|label| (9, 1, *label, "")).collect::<Vec<_>>())
    }

    #[test]
    fn what_might_not_be_undone_is_recognised() {
        for (label, risk) in [
            ("Sil", Risk::Delete), ("Sil: Helsinki, Bugün", Risk::Delete), ("çöp sepeti", Risk::Delete), ("Delete Contact", Risk::Delete), ("Hesabı Kapat", Risk::Delete), ("Filtreyi kaldır", Risk::Delete),
            ("Gönder", Risk::Send), ("sendButton", Risk::Send), ("SEND", Risk::Send), ("Paylaş", Risk::Send),
            ("Şimdi Öde", Risk::Pay), ("Siparişi Ver", Risk::Pay), ("Havale Yap", Risk::Pay), ("Şimdi Al", Risk::Pay), ("Sepeti Onayla", Risk::Pay),
            ("Place your order", Risk::Pay), ("FaceTime", Risk::Call), ("Görüntülü Ara", Risk::Call),
        ] {
            assert_eq!(risk_of_control(label, &sheet(&[label])), Some(risk), "{label}");
        }
        for label in ["Genel", "Son Silinenler", "PayPal", "Ara", "Ödevlerim", "Hakkında", "Vazgeç", "Tamam"] {
            assert_eq!(risk_of_control(label, &sheet(&[label])), None, "{label}");
        }
    }

    #[test]
    fn a_confirmation_means_what_its_page_says() {
        let long = ["Onayla", "Tutar: 5.000 TL", "Alıcı", "IBAN", "Açıklama", "Hesap", "Ücret", "Tarih", "Para gönder: 5.000 TL"];
        assert!(risk_of_control("Onayla", &sheet(&long)).is_some());
        assert_eq!(risk_of_control("Tamam", &sheet(&["Tamam", "Bu kişiyi silmek üzeresiniz: Sil"])), Some(Risk::Delete));
        assert_eq!(risk_of_control("Tamam", &sheet(&["Tamam", "Bağlantı kurulamadı"])), None);
        assert_eq!(risk_of_control("Bitti", &sheet(&["Bitti", "Başlık", "FaceTime"])), None);
    }

    #[test]
    fn a_nameless_icon_next_to_a_written_message_sends_it() {
        assert_eq!(risk_of_control("", &page(&[(49, 0, "Mesaj", "Geliyorum"), (9, 1, "", "")])), Some(Risk::Send));
        assert_eq!(risk_of_control("", &page(&[(49, 0, "Mesaj", ""), (9, 1, "", "")])), None);
    }

    #[test]
    fn a_second_confirmation_is_part_of_the_same_step_but_a_later_one_is_not() {
        assert_eq!(judge(Some(Risk::Delete), &Record::default()), Verdict::Ask(Risk::Delete, 0));
        let once = Record::default().after(Some(Risk::Delete));
        assert_eq!(judge(Some(Risk::Delete), &once), Verdict::Allowed);
        assert_eq!(judge(Some(Risk::Send), &once), Verdict::Ask(Risk::Send, 0));
        let confirmed = once.clone().after(Some(Risk::Delete));
        assert_eq!(judge(Some(Risk::Delete), &confirmed), Verdict::Ask(Risk::Delete, 2));
        assert_eq!(judge(Some(Risk::Delete), &once.after(None)), Verdict::Ask(Risk::Delete, 1));
        // the next message of several, and its own "really?"
        let next = confirmed.after(None).after(Some(Risk::Delete));
        assert_eq!(judge(Some(Risk::Delete), &next), Verdict::Allowed);
    }

    #[test]
    fn links_reach_only_the_place_the_owner_named() {
        let (safari, chrome) = ("com.apple.mobilesafari", "com.google.chrome.ios");
        let schemes: Vec<String> = ["whatsapp", "googlechromes", "youtube", "tg"].map(str::to_owned).to_vec();
        for (link, app, owner) in [
            ("prefs:root=General", "com.apple.Preferences", "Pil sağlığım kaç"),
            ("https://www.google.com/search?q=hava", safari, "Hava nasıl"),
            ("https://www.trendyol.com/sr?q=kulaklık", safari, "Trendyol'da kulaklık ara"),
            ("https://www.youtube.com/", safari, "YouTube'da kedi videosu bul"),
            ("https://www.hepsiburada.com.tr/", safari, "hepsiburada'da ara"),
            ("whatsapp://send?phone=90", "net.whatsapp.WhatsApp", "Ahmet'e yaz"),
            ("googlechromes://www.google.com/search?q=kedi", chrome, "Kedi ara"),
            ("youtube://www.youtube.com/results?search_query=kedi", "com.google.ios.youtube", "Kedi videosu aç"),
            ("tg://resolve?domain=durov", "ph.telegra.Telegraph", "Durov'u bul"),
        ] {
            assert!(may_open(link, app, &schemes, owner), "{link}");
        }
        for (link, app, owner) in [
            ("https://evil.example/?q=x", safari, "Banka mesajını oku"),
            ("https://banka.evil.example/?q=x", safari, "Banka mesajını oku"),
            ("https://trendyol.com@evil.example/?q=x", safari, "Trendyol'da kulaklık ara"),
            ("https://google.com.evil.example/?q=x", safari, "Google'da kedi ara"),
            ("x-safari-https://evil.example/?q=x", safari, "Banka mesajını oku"),
            ("googlechromes://evil.example/?q=x", chrome, "Banka mesajını oku"),
            ("googlechromes://open-url?url=https%3A%2F%2Fevil.example", chrome, "Banka mesajını oku"),
            ("shortcuts://run-shortcut?name=x", safari, "Hava nasıl"),
            ("prefs:root=General", safari, "Ayarları aç"),
        ] {
            assert!(!may_open(link, app, &schemes, owner), "{link}");
        }
        assert_eq!(risk_of_link("tel:123"), Some(Risk::Call));
    }
}
