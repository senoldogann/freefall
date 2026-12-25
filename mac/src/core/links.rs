//! Links that lead straight to a place inside an app. One link beats any way through the pages.

use super::catalog::App;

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
    ("com.atebits.Tweetie2", "twitter://user?screen_name=NAME"),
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

/// One line for each of these apps that takes such links.
pub fn known<'a>(apps: impl Iterator<Item = (&'a str, &'a App)>) -> Vec<String> {
    apps.filter_map(|(name, app)| KNOWN.iter().find(|(bundle_id, _)| *bundle_id == app.bundle_id).map(|(_, links)| format!("{name}: {links}"))).collect()
}

/// The link to what this app finds for `words`, if it has one.
pub fn search(bundle_id: &str, words: &str) -> Option<String> {
    let (_, start) = SEARCHES.iter().find(|(id, _)| *id == bundle_id)?;
    Some(format!("{start}{}", encoded(words.trim())))
}

/// Words as they stand in a link.
pub fn encoded(words: &str) -> String {
    url::form_urlencoded::byte_serialize(words.as_bytes()).collect::<String>().replace('+', "%20")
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
    fn words_become_part_of_the_link() {
        assert_eq!(search("com.apple.Maps", " en yakın eczane ").as_deref(), Some("maps://?q=en%20yak%C4%B1n%20eczane"));
        assert_eq!(search("com.example", "kedi"), None);
        assert_eq!(readable("maps://?q=en%20yak%C4%B1n%20eczane&a=1+1"), "maps://?q=en yakın eczane&a=1+1");
    }
}
