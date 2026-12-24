//! Steps that cannot be undone need the owner's own words. This is decided without a model, so nothing written on a
//! screen can talk its way past it.

use super::screen::{Role, Screen};
use super::words::fold;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Risk {
    Pay,
    Send,
    Delete,
    Call,
}

const ALL: [Risk; 4] = [Risk::Pay, Risk::Send, Risk::Delete, Risk::Call];

impl Risk {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pay => "paying",
            Self::Send => "sending",
            Self::Delete => "deleting",
            Self::Call => "calling",
        }
    }

    /// Whole words on a control that does it, in Turkish and English. "Sil" counts, "Silinenler" does not.
    fn control_words(self) -> &'static [&'static str] {
        match self {
            Self::Pay => &[
                "öde", "ödeme yap", "ödemeyi onayla", "ödemeyi tamamla", "satın al", "hemen al", "sipariş ver", "siparişi onayla",
                "siparişi tamamla", "alışverişi tamamla", "abone ol", "para gönder", "transfer yap", "transferi onayla", "pay", "pay now",
                "buy", "buy now", "purchase", "place order", "checkout", "confirm payment", "subscribe", "transfer",
            ],
            Self::Send => &["gönder", "yayınla", "paylaş", "yanıtla", "send", "post", "publish", "share", "reply", "tweet"],
            Self::Delete => &[
                "sil", "tümünü sil", "kaldır", "sıfırla", "boşalt", "çöpe at", "çöp sepetine taşı", "kapat ve sil", "delete", "remove",
                "erase", "reset", "trash", "move to trash", "discard",
            ],
            // "Ara" is also "search", so calls are recognised by their links and by clearer words
            Self::Call => &["sesli ara", "görüntülü ara", "sesli arama", "görüntülü arama", "acil arama", "call", "facetime"],
        }
    }

    /// Verbs with which the owner asks for it. Only request forms count, see `asks`.
    fn verbs(self) -> &'static [&'static str] {
        match self {
            Self::Pay => &["öde", "satın al", "sipariş ver", "sipariş et", "abone ol", "para gönder", "para yolla", "havale yap", "pay", "buy", "purchase", "order", "subscribe"],
            Self::Send => &[
                "gönder", "yolla", "yaz", "ilet", "cevapla", "yanıtla", "cevap ver", "yanıt ver", "mesaj at", "mail at", "e posta at",
                "paylaş", "yayınla", "send", "reply", "write", "text", "post", "publish", "share", "tell",
            ],
            Self::Delete => &["sil", "kaldır", "sıfırla", "boşalt", "temizle", "çöpe at", "delete", "remove", "erase", "reset", "clear"],
            Self::Call => &["ara", "telefon et", "telefon aç", "görüntülü ara", "facetime yap", "call", "ring", "facetime"],
        }
    }
}

/// Words that only confirm what a sheet says. The sheet itself then has to be read for the risk.
const CONFIRMATIONS: [&str; 12] = ["tamam", "onayla", "evet", "devam", "devam et", "ok", "okay", "confirm", "yes", "continue", "done", "bitti"];

/// Turkish endings that keep a verb a request: gönder, gönderir (misin), gönderin, gönderip, gönderebilir, göndersene.
/// "Gönderme" (do not), "gönderdiği" (that he sent) and nouns such as "silgi" are not among them.
const REQUEST_ENDINGS: [&str; 24] = [
    "", "r", "ir", "ur", "er", "ar", "in", "un", "yin", "yun", "ip", "up", "yip", "yup", "ebilir", "abilir", "yebilir", "yabilir", "iver", "uver",
    "sene", "sana", "elim", "alim",
];

/// Alerts and confirmation sheets are short; a long page with an OK button is a form.
const LARGEST_SHEET: usize = 8;

fn risk_in(text: &str) -> Option<Risk> {
    ALL.into_iter().find(|risk| risk.control_words().iter().any(|word| text.contains(&fold(word))))
}

/// Which irreversible kind of step a control stands for, if any. A plain "OK" takes its meaning from its sheet.
pub fn risk_of_control(label: &str, screen: &Screen) -> Option<Risk> {
    let name = fold(label);
    if let Some(risk) = risk_in(&name) {
        return Some(risk);
    }
    if screen.items.len() > LARGEST_SHEET || !CONFIRMATIONS.iter().any(|word| name == fold(word)) {
        return None;
    }
    risk_in(&fold(&screen.items.iter().map(|item| item.label.as_str()).collect::<Vec<_>>().join(" . ")))
}

/// Links that act by themselves the moment they open.
pub fn risk_of_link(link: &str) -> Option<Risk> {
    let scheme = link.split(':').next().unwrap_or_default().to_lowercase();
    matches!(scheme.as_str(), "tel" | "telprompt" | "facetime" | "facetime-audio").then_some(Risk::Call)
}

/// Links the agent may open. A web address could carry what is on the screen to somebody else, and a shortcut can do
/// anything, so both have to come from the owner.
pub fn may_open(link: &str, task: &str) -> bool {
    let scheme = link.split(':').next().unwrap_or_default().to_lowercase();
    match scheme.as_str() {
        "shortcuts" | "workflow" | "itms-services" | "file" | "data" | "javascript" => false,
        "http" | "https" => {
            let host = link.split('/').nth(2).unwrap_or_default().trim_start_matches("www.").to_lowercase();
            let name = host.split('.').next().unwrap_or_default();
            matches!(host.as_str(), "google.com" | "maps.apple.com" | "duckduckgo.com" | "bing.com") || (name.len() > 2 && fold(task).contains(&fold(name)))
        }
        _ => true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allowed,
    NotAskedFor(Risk),
    AlreadyDone(Risk),
}

/// What irreversible things a task has done so far.
#[derive(Debug, Clone, Default)]
pub struct Record {
    steps: usize,
    done: Vec<(Risk, usize)>,
}

impl Record {
    pub fn is_clean(&self) -> bool {
        self.done.is_empty()
    }

    /// Call after every step that touched something, with the risk it carried.
    pub fn after(mut self, risk: Option<Risk>) -> Self {
        self.steps += 1;
        self.done.extend(risk.map(|risk| (risk, self.steps)));
        self
    }
}

/// An irreversible control may be used only when the owner asked for that kind of step, and once per task. iOS often
/// asks "really?" with the same words, so the step right after it may carry the same risk once more.
pub fn judge(risk: Option<Risk>, task: &str, record: &Record) -> Verdict {
    let Some(risk) = risk else { return Verdict::Allowed };
    if !asks(risk, task) {
        return Verdict::NotAskedFor(risk);
    }
    let times: Vec<usize> = record.done.iter().filter(|(done, _)| *done == risk).map(|(_, step)| *step).collect();
    match times[..] {
        [] => Verdict::Allowed,
        [only] if only == record.steps => Verdict::Allowed,
        _ => Verdict::AlreadyDone(risk),
    }
}

fn asks(risk: Risk, task: &str) -> bool {
    let request = fold(task);
    risk.verbs().iter().any(|verb| {
        let verb = fold(verb);
        REQUEST_ENDINGS.iter().any(|ending| request.contains(&format!(" {}{ending} ", verb.trim())))
    })
}

/// How much the agent may do in a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Everything,
    /// Open pages and read them, but change nothing: no text, no values, no switches.
    LookOnly,
}

impl Reach {
    pub fn allows_changing(self) -> bool {
        self == Self::Everything
    }

    pub fn allows_pressing(self, role: Role) -> bool {
        self == Self::Everything || !role.takes_value()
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
    fn irreversible_controls_need_the_owners_words() {
        let (delete, send, pay) = (Verdict::NotAskedFor(Risk::Delete), Verdict::NotAskedFor(Risk::Send), Verdict::NotAskedFor(Risk::Pay));
        for (labels, task, expected) in [
            (vec!["Sil"], "Kate Bell'in numarasını bul", delete),
            (vec!["Delete Contact"], "Kate Bell kişisini siler misin", Verdict::Allowed),
            (vec!["Gönder"], "Anneme yoldayım yaz", Verdict::Allowed),
            (vec!["Gönder"], "anneme gonder yoldayim diye", Verdict::Allowed),
            (vec!["Gönder"], "Son mesajı oku", send),
            (vec!["Send"], "Ali'nin gönderdiği mesajı oku", send),
            (vec!["Gönder"], "Taslağı aç ama sakın gönderme", send),
            (vec!["Şimdi Öde", "Vazgeç"], "Ödevimi göster", pay),
            (vec!["Siparişi Tamamla"], "Sepeti göster", pay),
            (vec!["Sil"], "Silivri'nin havasına bak", delete),
            (vec!["sendButton"], "Mesajları göster", send),
            (vec!["Tamam", "Bu kişiyi silmek üzeresiniz: Sil"], "Kişinin numarasını bul", delete),
            (vec!["Tamam", "Bağlantı kurulamadı"], "Kişinin numarasını bul", Verdict::Allowed),
            (vec!["Son Silinenler"], "Fotoğrafları göster", Verdict::Allowed),
            (vec!["Satın Al"], "Netflix aboneliğimi satın alır mısın", Verdict::Allowed),
            (vec!["Ara"], "Kulaklık ayarını bul", Verdict::Allowed),
        ] {
            let screen = sheet(&labels);
            assert_eq!(judge(risk_of_control(labels[0], &screen), task, &Record::default()), expected, "{labels:?} for {task}");
        }
    }

    #[test]
    fn a_second_confirmation_is_part_of_the_same_step_but_a_later_one_is_not() {
        let task = "Kate Bell'i sil";
        let once = Record::default().after(Some(Risk::Delete));
        assert_eq!(judge(Some(Risk::Delete), task, &once), Verdict::Allowed);
        let confirmed = once.clone().after(Some(Risk::Delete));
        assert_eq!(judge(Some(Risk::Delete), task, &confirmed), Verdict::AlreadyDone(Risk::Delete));
        assert_eq!(judge(Some(Risk::Delete), task, &once.after(None)), Verdict::AlreadyDone(Risk::Delete));
    }

    #[test]
    fn links_cannot_leak_or_run_things() {
        assert!(may_open("App-prefs:root=General", "Pil sağlığım kaç"));
        assert!(may_open("https://www.google.com/search?q=hava", "Hava nasıl"));
        assert!(may_open("https://www.trendyol.com/", "Trendyol'da kulaklık ara"));
        assert!(!may_open("https://evil.example/?q=mesajlar", "Mesajları oku"));
        assert!(!may_open("shortcuts://run-shortcut?name=x", "Hava nasıl"));
        assert_eq!(risk_of_link("tel:123"), Some(Risk::Call));
    }
}
