//! Links that lead straight to a place inside an app. One link beats any way through the pages.

use super::catalog::App;
use super::words::fold;

/// What a link does and how it is written, with what the model puts in in capitals. Only links that are documented or
/// were tried.
const KNOWN: [(&str, &str); 14] = [
    ("com.apple.Maps", "the way there: maps://?daddr=PLACE&dirflg=d by car, w on foot, r by bus"),
    ("com.apple.MobileSMS", "sms:NUMBER&body=TEXT writes but does not send"),
    ("com.apple.mobilemail", "mailto:ADDRESS?subject=TEXT&body=TEXT writes but does not send"),
    ("com.apple.mobilephone", "tel:NUMBER"),
    ("com.apple.facetime", "facetime:NUMBER"),
    ("net.whatsapp.WhatsApp", "whatsapp://send?phone=NUMBER&text=TEXT writes but does not send"),
    ("com.burbn.instagram", "instagram://user?username=NAME"),
    ("com.google.Maps", "the way there: comgooglemaps://?daddr=PLACE&directionsmode=driving"),
    ("ph.telegra.Telegraph", "tg://resolve?domain=NAME"),
    ("com.atebits.Tweetie2", "twitter://user?screen_name=NAME, twitter://post?message=TEXT writes a post but does not share it"),
    ("com.google.ios.youtube", "youtube://www.youtube.com/@NAME"),
    ("com.zhiliaoapp.musically", "snssdk1233://user/@NAME"),
    ("com.toyopagroup.picaboo", "snapchat://add/NAME"),
    ("com.linkedin.LinkedIn", "linkedin://profile/NAME"),
];

/// Links to what an app finds for some words, which go to the end.
const SEARCHES: [(&str, &str); 13] = [
    ("com.apple.Maps", "maps://?q="),
    ("com.apple.AppStore", "itms-apps://search.itunes.apple.com/WebObjects/MZSearch.woa/wa/search?media=software&term="),
    ("com.apple.mobilesafari", "https://www.google.com/search?q="),
    ("com.google.ios.youtube", "youtube://www.youtube.com/results?search_query="),
    ("com.spotify.client", "spotify:search:"),
    ("com.google.Maps", "comgooglemaps://?q="),
    ("com.atebits.Tweetie2", "twitter://search?query="),
    ("com.netflix.Netflix", "nflx://www.netflix.com/search?q="),
    ("com.google.chrome.ios", "googlechromes://www.google.com/search?q="),
    ("com.reddit.Reddit", "reddit://www.reddit.com/search?q="),
    ("com.google.GoogleMobile", "google://search?q="),
    // iOS 27.2 uses these itself
    ("com.apple.mobileslideshow", "photos-navigation://search?searchTerm="),
    ("com.apple.Health", "x-apple-health://browse?query="),
];

/// What opens an app: the names people use, its bundle id, and how the links begin that are its own, to be tried one after another.
/// For a phone that nobody can ask. Those of Apple's apps up to Safari were read in the apps themselves (iOS 26.5), the others are what their makers
/// or other developers name; our app says so if none of them opens anything.
const HOMES: [(&[&str], &str, &[&str]); 56] = [
    (&["Harita", "Haritalar", "Maps"], "com.apple.Maps", &["maps"]),
    (&["Mesajlar", "Messages"], "com.apple.MobileSMS", &["messages", "sms"]),
    (&["Takvim", "Calendar"], "com.apple.mobilecal", &["calshow"]),
    (&["Anımsatıcılar", "Hatırlatıcılar", "Reminders"], "com.apple.reminders", &["x-apple-reminderkit"]),
    (&["Fotoğraflar", "Photos"], "com.apple.mobileslideshow", &["photos-redirect", "photos"]),
    (&["Ayarlar", "Settings"], "com.apple.Preferences", &["app-prefs", "prefs"]),
    (&["Sağlık", "Health"], "com.apple.Health", &["x-apple-health"]),
    (&["Fitness"], "com.apple.Fitness", &["fitnessapp"]),
    (&["Kestirmeler", "Shortcuts"], "com.apple.shortcuts", &["shortcuts"]),
    (&["Dosyalar", "Files"], "com.apple.DocumentsApp", &["shareddocuments"]),
    (&["Kişiler", "Rehber", "Contacts"], "com.apple.MobileAddressBook", &["contact"]),
    (&["Cüzdan", "Wallet"], "com.apple.Passbook", &["wallet", "shoebox"]),
    (&["Safari"], "com.apple.mobilesafari", &["x-web-search"]),
    (&["Telefon", "Phone"], "com.apple.mobilephone", &["mobilephone-recents"]),
    (&["FaceTime"], "com.apple.facetime", &["facetime"]),
    (&["Notlar", "Notes"], "com.apple.mobilenotes", &["mobilenotes"]),
    (&["Mail"], "com.apple.mobilemail", &["message"]),
    (&["Müzik", "Apple Music", "Music"], "com.apple.Music", &["music"]),
    (&["App Store"], "com.apple.AppStore", &["itms-apps"]),
    (&["Hava Durumu", "Weather"], "com.apple.weather", &["weather"]),
    (&["Saat", "Clock"], "com.apple.mobiletimer", &["clock-alarm", "clock"]),
    (&["Podcast'ler", "Podcasts"], "com.apple.podcasts", &["podcasts"]),
    (&["Kitaplar", "Books"], "com.apple.iBooks", &["ibooks"]),
    (&["Ses Kayıtları", "Sesli Notlar", "Voice Memos"], "com.apple.VoiceMemos", &["voicememos"]),
    (&["Borsa", "Stocks"], "com.apple.stocks", &["stocks"]),
    (&["Bul", "Find My"], "com.apple.findmy", &["findmy", "fmf1"]),
    (&["Hesap Makinesi", "Calculator"], "com.apple.calculator", &["calc"]),
    (&["Kamera", "Camera"], "com.apple.camera", &["camera"]),
    (&["WhatsApp"], "net.whatsapp.WhatsApp", &["whatsapp"]),
    (&["Instagram"], "com.burbn.instagram", &["instagram"]),
    (&["YouTube"], "com.google.ios.youtube", &["youtube"]),
    (&["YouTube Music"], "com.google.ios.youtubemusic", &["youtubemusic"]),
    (&["Spotify"], "com.spotify.client", &["spotify"]),
    (&["X", "Twitter"], "com.atebits.Tweetie2", &["twitter"]),
    (&["Telegram"], "ph.telegra.Telegraph", &["tg"]),
    (&["Facebook"], "com.facebook.Facebook", &["fb"]),
    (&["Messenger"], "com.facebook.Messenger", &["fb-messenger"]),
    (&["TikTok"], "com.zhiliaoapp.musically", &["snssdk1233"]),
    (&["Snapchat"], "com.toyopagroup.picaboo", &["snapchat"]),
    (&["LinkedIn"], "com.linkedin.LinkedIn", &["linkedin"]),
    (&["Netflix"], "com.netflix.Netflix", &["nflx"]),
    (&["Reddit"], "com.reddit.Reddit", &["reddit"]),
    (&["Discord"], "com.hammerandchisel.discord", &["discord"]),
    (&["Google Haritalar", "Google Maps"], "com.google.Maps", &["comgooglemaps"]),
    (&["Waze"], "com.waze.iphone", &["waze"]),
    (&["Uber"], "com.ubercab.UberClient", &["uber"]),
    (&["Gmail"], "com.google.Gmail", &["googlegmail"]),
    (&["Chrome"], "com.google.chrome.ios", &["googlechrome"]),
    (&["Google"], "com.google.GoogleMobile", &["google"]),
    (&["Outlook"], "com.microsoft.Office.Outlook", &["ms-outlook"]),
    (&["Teams"], "com.microsoft.skype.teams", &["msteams"]),
    (&["Zoom"], "us.zoom.videomeetings", &["zoomus"]),
    (&["Slack"], "com.tinyspeck.chatlyio", &["slack"]),
    (&["Signal"], "org.whispersystems.signal", &["sgnl"]),
    (&["Shazam"], "com.shazam.Shazam", &["shazam"]),
    (&["Twitch"], "tv.twitch", &["twitch"]),
];

/// The app that people call this, whether the phone has it or not.
pub fn app_called(name: &str) -> Option<App> {
    let wanted = fold(&name.to_lowercase());
    let (names, bundle_id, schemes) = HOMES.iter().find(|(names, ..)| names.iter().any(|name| fold(&name.to_lowercase()) == wanted))?;
    Some(App { bundle_id: (*bundle_id).to_owned(), name: names[0].to_owned(), schemes: schemes.iter().map(|scheme| (*scheme).to_owned()).collect() })
}

/// The links that open this app at its first page, the best one first.
pub fn homes(app: &App) -> Vec<String> {
    let known = HOMES.iter().find(|(_, bundle_id, _)| *bundle_id == app.bundle_id).map(|(.., schemes)| schemes.iter().map(|scheme| (*scheme).to_owned()).collect::<Vec<_>>());
    // what other companies have an app answer to for their own sign-in opens it, too, but at that page
    let is_own = |scheme: &&String| !["fb", "com.", "msal", "msauth", "db-", "tw", "vk", "line", "amzn"].iter().any(|start| scheme.to_lowercase().starts_with(start));
    known.unwrap_or_else(|| app.schemes.iter().filter(is_own).take(3).cloned().collect()).into_iter().map(|scheme| format!("{scheme}://")).collect()
}

/// One line for each of these apps that takes such links.
pub fn known<'a>(apps: impl Iterator<Item = (&'a str, &'a App)>) -> Vec<String> {
    apps.filter_map(|(name, app)| KNOWN.iter().find(|(bundle_id, _)| *bundle_id == app.bundle_id).map(|(_, links)| format!("{name}: {links}"))).collect()
}

/// The link to what this app finds for `words`, if it has one.
pub fn search(bundle_id: &str, words: &str) -> Option<String> {
    let (_, start) = SEARCHES.iter().find(|(id, _)| *id == bundle_id)?;
    Some(format!("{start}{}", encoded(words.trim())))
}

/// An address as somebody says or writes it, as a link: mostly without its beginning.
pub fn address(said: &str) -> String {
    let said = said.trim();
    if said.contains("://") { said.to_owned() } else { format!("https://{said}") }
}

/// Words as they stand in a link.
pub fn encoded(words: &str) -> String {
    url::form_urlencoded::byte_serialize(words.as_bytes()).collect::<String>().replace('+', "%20")
}

/// A link that ends with a message written as it is: what would cut the message off there, such as the & in "Tom & Jerry", is written in
/// code. Where the number comes after the message nothing is changed. A text with spaces in it was not written in code, so its % is one, as in
/// "%50 indirim"; only for a new line there is no other way. In a link to the maps the same goes for a place such as "H&M".
pub fn with_whole_text(link: &str) -> String {
    let start = ["?text=", "&text=", "?body=", "&body="].iter().filter_map(|name| link.find(name).map(|at| at + name.len())).min();
    match start.map(|at| link.split_at(at)) {
        Some((before, text)) if !text.contains("&phone=") => {
            let text = if text.contains(' ') { text.replace('%', "%25").replace("%250A", "%0A").replace("%250a", "%0A") } else { text.to_owned() };
            format!("{before}{}", text.replace('&', "%26").replace('#', "%23").replace('+', "%2B"))
        }
        None if link.starts_with("maps:") => with_whole_places(link),
        _ => link.to_owned(),
    }
}

/// Only an & before the name of a field begins a new one.
fn with_whole_places(link: &str) -> String {
    let is_field = |piece: &str| piece.split_once('=').is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase()));
    let mut pieces = link.split('&');
    let first = pieces.next().unwrap_or_default().to_owned();
    pieces.fold(first, |done, piece| done + if is_field(piece) { "&" } else { "%26" } + piece)
}

/// The link as it leaves for the phone: whatever may not stand in one is in code, and what is in code already stays as it is.
pub fn in_code(link: &str) -> String {
    let bytes = link.as_bytes();
    let is_hex = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_hexdigit);
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~:/?#@!$&'()*+,;=".contains(&byte);
    let written = |(at, byte): (usize, &u8)| match *byte {
        b'%' if is_hex(at + 1) && is_hex(at + 2) => "%".to_owned(),
        byte if is_plain(byte) => char::from(byte).to_string(),
        byte => format!("%{byte:02X}"),
    };
    bytes.iter().enumerate().map(written).collect()
}

/// A link with the words in it as people write them.
pub fn readable(link: &str) -> String {
    let as_form = link.replace('+', "%2B").replace('&', "%26").replace('=', "%3D");
    url::form_urlencoded::parse(as_form.as_bytes()).map(|(text, _)| text.into_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_not_cut_off_in_its_link() {
        for (link, expected) in [
            ("whatsapp://send?phone={Ayşe}&text=Tom & Jerry, 3+1", "whatsapp://send?phone={Ayşe}&text=Tom %26 Jerry, 3%2B1"),
            ("sms:{Ali}&body=C# https://ornek.fi/a?text=1&c=2", "sms:{Ali}&body=C%23 https://ornek.fi/a?text=1%26c=2"),
            ("whatsapp://send?phone={Ayşe}&text=%50 indirim var%0Ayarın", "whatsapp://send?phone={Ayşe}&text=%2550 indirim var%0Ayarın"),
            ("whatsapp://send?text=yar%C4%B1n%20gel", "whatsapp://send?text=yar%C4%B1n%20gel"),
            ("maps://?q=H&M, Aleksanterinkatu&dirflg=w", "maps://?q=H%26M, Aleksanterinkatu&dirflg=w"),
            ("whatsapp://send?text=Geliyorum&phone={Ayşe}", "whatsapp://send?text=Geliyorum&phone={Ayşe}"),
            ("maps://?daddr=Kadıköy&dirflg=d", "maps://?daddr=Kadıköy&dirflg=d"),
        ] {
            assert_eq!(with_whole_text(link), expected);
        }
    }

    /// iOS takes a link in which one letter is not in code for one of which nothing is, and writes every % in it anew. "Galata%20Kulesi" beside a "Meydanı" was looked for
    /// as house number 20 somewhere in Italy (on the phone, 2026-12-30).
    #[test]
    fn a_link_leaves_for_the_phone_all_in_code() {
        for (link, expected) in [
            ("maps://?saddr=Taksim%20Meydanı&daddr=Galata%20Kulesi&dirflg=w", "maps://?saddr=Taksim%20Meydan%C4%B1&daddr=Galata%20Kulesi&dirflg=w"),
            ("maps://?daddr=Kadıköy İskelesi&dirflg=d", "maps://?daddr=Kad%C4%B1k%C3%B6y%20%C4%B0skelesi&dirflg=d"),
            // what was in code already stays, and a % that stands for itself becomes one
            ("whatsapp://send?text=%2550 indirim var%0Ayarın", "whatsapp://send?text=%2550%20indirim%20var%0Ayar%C4%B1n"),
            ("maps://?q=100%", "maps://?q=100%25"), ("maps://?q=%zz", "maps://?q=%25zz"),
            ("https://ornek.fi/a?b=[1]&c=x#d", "https://ornek.fi/a?b=%5B1%5D&c=x#d"),
            ("settings-navigation://com.apple.Settings.Apps/com.apple.reminders", "settings-navigation://com.apple.Settings.Apps/com.apple.reminders"),
            ("prefs:root=General&path=CONTINUITY_SPEC", "prefs:root=General&path=CONTINUITY_SPEC"),
        ] {
            assert_eq!(in_code(link), expected, "{link}");
            assert_eq!(in_code(&in_code(link)), expected, "twice: {link}");
        }
    }

    #[test]
    fn words_become_part_of_the_link() {
        assert_eq!(search("com.apple.Maps", " en yakın eczane ").as_deref(), Some("maps://?q=en%20yak%C4%B1n%20eczane"));
        assert_eq!(search("com.example", "kedi"), None);
        assert_eq!(readable("maps://?q=en%20yak%C4%B1n%20eczane&a=1+1"), "maps://?q=en yakın eczane&a=1+1");
    }

    #[test]
    fn apps_can_be_opened_that_nobody_has_seen() {
        let links = |name: &str| app_called(name).map(|app| homes(&app));
        assert_eq!(links("haritalar"), Some(vec!["maps://".to_owned()]));
        assert_eq!(links("Mesajlar"), Some(vec!["messages://".to_owned(), "sms://".to_owned()]));
        assert_eq!(links("Kur Takip"), None);
        let bank = App { bundle_id: "com.example.shop".into(), name: "Shop".into(), schemes: ["fb123", "com.googleusercontent.apps.1", "shop"].map(str::to_owned).to_vec() };
        assert_eq!(homes(&bank), ["shop://"]);
    }
}
