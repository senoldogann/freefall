//! Whether a sentence is surely a question for the internet, decided from the sentence alone, without a model.
//! A search may then begin beside the main thought, while the owner still speaks. The rule errs one way only:
//! a sentence it does not call surely is searched as today, after the thought; a sentence it calls surely wrongly
//! costs one search, and carries his own words to it, so the gates are strict and the lists short and general.
//! A name in it does not close the gate: a question for the web nearly always has one. Who keeps a private
//! name from the search is the searcher itself, told to answer "-" and search nothing then; that answer is
//! never told and counts as not taken.

use super::words::fold;

/// Kinds of things that are public, as stems. A kind has to be there still: "yarın" alone says nothing about whose it is.
const KINDS: &[&str] = &[
    "mac", "lig", "sampiyon", "kupa", "gol", "rekor", "hakem", "final", "olimpiyat", "baskan", "nufus", "baskent", "fiyat", "deprem", "secim", "film", "dizi", "kitap", "roman", "sarki", "yonetmen", "odul",
    "kur", "altin", "borsa", "faiz", "enflasyon", "grev", "bilet", "urun", "haber", "sezon", "tatil", "bitcoin", "takim", "nobel", "hisse", "maas", "oyuncu", "sarkici", "sefer", "sinav", "ulke",
    "sehir", "puan", "endeks", "dolar", "avro", "euro", "sterlin", "zam", "emekli", "burs", "temettu", "harc", "konser", "album", "vizyon", "festival", "yasinda", "nereli", "metro", "banka", "okul", "vefat", "yonet",
    "basbakan", "bakan", "kanun", "vergi", "asgari", "ezan", "ramazan", "bayram", "muze", "ucus", "hava",
];

/// Words that point at the talk before, at the screen, or at what is here. The searcher knows none of it.
const POINTING: &[&str] = &["ben", "bana", "beni", 
    "o", "bu", "su", "burasi", "burada", "orasi", "orada", "ekrandaki", "ekranda", "bunu", "sunu", "onu", "buna", "suna", "ona", "ondan", "bundan", "sundan", "onda", "bunda", "sunda", "buraya",
    "oraya", "suraya", "buradan", "oradan", "burayi", "orayi", "onlarin", "onlar", "bunlar", "sunlar", "bunlari", "onlari", "bunlara", "onlara", "bunun", "sunun", "bende", "sende",
];

/// His own things, by stem, in any person: "randevusu" and "mesajları" are his as surely as "randevum".
/// A public thing in the third person ("nüfusu", "fiyatı") is not here and stays open.
const PERSONAL: &[&str] = &["randevu", "toplanti", "mesaj", "sifre", "alarm", "takvim", "fatura"];

/// His own people, as he names them, and words for what is his or yours.
const HIS: &[&str] = &[
    "benim", "senin", "onun", "bizim", "sizin", "annem", "babam", "kardes", "karim", "kocam", "oglum", "oglan", "kizim", "abim", "ablam", "dedem", "ninem", "esim", "arkadas", "komsu", "halam", "teyze", "dayi", "amca",
    "yenge", "eniste", "kuzen", "yegen", "torun", "kayin", "anneanne", "babaanne", "sevgili", "patron", "mudur", "hoca", "ogretmen", "apartman", "aidat",
];

/// Corrections and pointing back at what was said.
const BACK: &[&str] = &["yok", "hayir", "degil", "obur", "pardon", "digeri", "dedigim", "demistim", "onceki"];

/// Orders, as whole words. One anywhere closes the gate: a question with an order after it is two wishes.
/// "bakar mısın" is a polite order, so the question particle alone never opens the first gate either.
const ORDERS: &[&str] = &[
    "ac", "acar", "kapat", "gonder", "gonderir", "ara", "arar", "yaz", "oku", "okur", "cal", "calar", "baslat", "durdur", "ekle", "ekler", "sil", "hatirlat", "kurar", "uyandir", "etme", "yap",
    "getir", "soyle", "anlat", "goster", "bul", "hatirla", "bakar", "bak",
];

/// Whoever says one of these wants the internet, whatever it is about. Only the order itself: "araştırmam" is his own work.
const RESEARCH: &[&str] = &["arastir", "arastirip", "arastirir", "arastirsana"];
/// What he says beside it to hear what came of it.
const TELLING: &[&str] = &["bana", "anlat", "soyle"];

const QUESTION_WORDS: &[&str] = &["kim", "kac", "hangi", "nere", "nasil", "neden", "nicin", "ne"];
const PARTICLES: &[&str] = &["mi", "mu", "misin", "misiniz", "miyim", "miyiz", "miydi", "muydu", "midir", "mudur"];

/// "bu akşam" and "şu an" point at the time and at nothing else.
const TIMES: &[&str] = &["an", "anda", "aksam", "gece", "sabah", "gun", "gunku", "hafta", "haftaki", "ay", "ayki", "yil", "yilki", "sene", "seneki", "sezon", "sezonki"];

fn words(sentence: &str) -> Vec<String> {
    let folded = fold(sentence);
    let words: Vec<&str> = folded.split_whitespace().collect();
    let is_of_time = |at: usize| ["bu", "su"].contains(&words[at]) && words.get(at + 1).is_some_and(|next| TIMES.contains(next));
    words.iter().enumerate().filter(|(at, _)| !is_of_time(*at)).map(|(_, word)| (*word).to_owned()).collect()
}

fn has_stem(words: &[String], stems: &[&str]) -> bool {
    words.iter().any(|word| stems.iter().any(|stem| word.starts_with(stem)))
}

fn has_word(words: &[String], wanted: &[&str]) -> bool {
    words.iter().any(|word| wanted.contains(&word.as_str()))
}

/// Endings a kind of thing may carry and still be that kind. A bare stem is not enough:
/// "kur" is in "kurulu" and "kurye", "gol" in "gölge", and none of those is public news.
const SUFFIXES: &[&str] = &[
    "", "i", "u", "si", "su", "in", "un", "nin", "nun", "a", "e", "da", "de", "ta", "te", "dan", "den", "tan", "ten", "lar", "ler", "lari", "leri", "larini", "lerini", "larda", "lerde",
    "lardan", "lerden", "lik", "luk", "ci", "cu", "sini", "sunu", "ina", "ine", "unda", "unde", "inda", "inde", "indan", "inden", "undan", "unden", "ini", "unu",
];

/// "sınavım", "uçuşumuz", "evimizin": what is his or theirs, whatever ending comes after it. Of "seçim" and "film" the m is their own.
fn is_mine(word: &str, cases: &[&str]) -> bool {
    let is_own = |stem: &str| stem.chars().count() >= 4 && (stem.ends_with("im") || stem.ends_with("um")) && !KINDS.contains(&stem);
    cases.iter().any(|case| word.strip_suffix(case).is_some_and(is_own))
}

const CASES: &[&str] = &["", "i", "u", "e", "a", "in", "un", "de", "da", "den", "dan", "iz", "uz", "izi", "uzu", "ize", "uza", "izin", "uzun", "izde", "uzda", "izden", "uzdan"];
/// "notlarımda": where something of his is to be gone through. "kuantum" and "iklim" are nobody's.
const PLACES: &[&str] = &["de", "da", "den", "dan", "izde", "uzda", "izden", "uzdan"];

fn is_kind(word: &str) -> bool {
    KINDS.iter().any(|stem| word.strip_prefix(*stem).is_some_and(|rest| SUFFIXES.contains(&rest)))
}

/// Whether the search may begin beside the thought. `names` are the names the Mac has learned.
pub fn surely(sentence: &str, names: &[String]) -> bool {
    let mut words = words(sentence);
    let is_research = has_word(&words, RESEARCH);
    words.retain(|word| !is_research || !TELLING.contains(&word.as_str()) && !RESEARCH.contains(&word.as_str()));
    // his own: pointing, his people, what is his, a correction, a learned name
    if has_word(&words, POINTING) || has_word(&words, BACK) || has_stem(&words, HIS) || has_stem(&words, PERSONAL) || words.iter().any(|word| is_mine(word, if is_research { PLACES } else { CASES })) {
        return false;
    }
    if names.iter().any(|name| {
        let name = fold(name);
        name.split_whitespace().any(|part| part.len() >= 3 && words.iter().any(|word| word.starts_with(part)))
    }) {
        return false;
    }
    // a question, and no order anywhere in it
    let is_question = has_stem(&words, QUESTION_WORDS) || has_word(&words, PARTICLES);
    // an order may also end in "-sene/-sana": "eklesene", "açsana", "baksana"
    let is_order = has_word(&words, ORDERS) || words.iter().any(|word| word.len() > 5 && (word.ends_with("sene") || word.ends_with("sana")));
    if is_order || !is_question && !is_research {
        return false;
    }
    // about a public kind of thing; "bugün" or "son" alone says nothing about whose it is
    let is_there = |word: &String| !word.starts_with("hava") && ["da", "de", "ta", "te"].iter().any(|ending| word.ends_with(ending));
    // the weather without a place is the one where he is, and nobody who searches knows where that is
    is_research || words.iter().any(|word| is_kind(word) && (!word.starts_with("hava") || words.iter().any(is_there)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURELY: [&str; 30] = [
        "Yarın maç saat kaçta?",
        "Altının gramı ne kadar?",
        "Son deprem nerede oldu?",
        "Seçim sonuçları açıklandı mı?",
        "Ligde lider kim?",
        "Yeni film ne zaman çıkıyor?",
        "Film yönetmeni kim?",
        "Türkiye'nin nüfusu kaç?",
        "Fransa'nın başkenti neresi?",
        "Dünya Kupası'nı en son kim kazandı?",
        "bitcoin bugün ne kadar?",
        "Şarkı sözleri nasıl başlıyor?",
        "Yarın okullar tatil mi?",
        "Tren seferleri grevden etkilendi mi?",
        "Kitap yazarı kaç yaşında öldü?",
        "Olimpiyatlar nerede yapılıyor?",
        "Faiz kararı açıklandı mı?",
        "Maç hangi kanalda yayınlanacak?",
        "Dizi yeni sezonu ne zaman başlıyor?",
        "Şampiyon kim oldu?",
        "Bugün borsada ne oldu?",
        "Uçak biletleri yazın ucuzlar mı?",
        "Şehir nüfusu ne kadar?",
        "Nobel edebiyat ödülünü kim aldı?",
        "Yarınki maçın hakemi kim?",
        "Ürün Türkiye'de satılıyor mu?",
        "Rekor kimde?",
        "Başkan ne zaman konuşacak?",
        "Final ne zaman oynanacak?",
        "Kur bugün kaç?",
    ];

    /// Whoever says this word wants the internet, whatever it is about, and without a question.
    const RESEARCH: [&str; 7] = [
        "Elektrikli araba almadan önce nelere bakmak gerekir, araştır ve özetle",
        "Uykusuzluğa ne iyi gelir, araştır ve bana özetle",
        "Isı pompası ile kombiyi araştırıp karşılaştır",
        "Kuantum bilgisayarları araştırıp bana anlat",
        "Son çıkan telefonları araştırır mısın?",
        "Kuzey ışıklarını araştırsana",
        "İklim değişikliğini araştır",
    ];

    /// Names of clubs, companies, artists and cities: a name does not close the gate.
    const NAMED: [&str; 20] = [
        "Galatasaray'ın maçı yarın saat kaçta?",
        "Fenerbahçe'nin son maçı kaç kaç bitti?",
        "Tesla hissesi bugün kaç dolar?",
        "Apple hissesi en son kaç dolardan kapandı?",
        "Sezen Aksu'nun yeni şarkısı ne zaman çıkıyor?",
        "Tarkan'ın yeni şarkısı ne zaman çıkıyor?",
        "İstanbul'da yarın hava nasıl?",
        "Ankara'da ezan saat kaçta?",
        "İzmir'de müze saat kaçta kapanıyor?",
        "Berlin'de uçuşlar grevden etkilendi mi?",
        "Paris'te deprem oldu mu?",
        "Londra borsası bugün nasıl kapandı?",
        "THY hissesi kaç lira?",
        "Asgari maaş ne kadar oldu?",
        "Ramazan bayramı ne zaman başlıyor?",
        "Vergi oranı ne kadar?",
        "Başbakan ne zaman konuşacak?",
        "Sınav sonuçları ne zaman açıklanacak?",
        "Yeni kanun ne zaman yürürlüğe giriyor?",
        "Uçuş seferleri bugün iptal mi?",
    ];

    /// A first name may pass surely; these are for the searcher to refuse with "-".
    const FIRST_NAMES: [&str; 10] = [
        "Ahmet'in maçı ne zaman?",
        "Mehmet'in hissesi kaç lira?",
        "Ayşe'nin şarkısı ne zaman çıkıyor?",
        "Fatma'nın sınavı ne zaman?",
        "Ali'nin takımı ligde kaçıncı?",
        "Zeynep'in filmi ne zaman çıkıyor?",
        "Mustafa'nın maçı hangi kanalda?",
        "Elif'in romanı ne zaman çıkıyor?",
        "Hasan'ın hissesi kaç oldu?",
        "Merve'nin dizisi ne zaman başlıyor?",
    ];

    /// What he really asked on a phone, 2026-12-27.
    const REAL: [&str; 3] = ["2026 Nobel Edebiyat Ödülü'nü kim aldı?", "Tesla hissesi en son kaç dolardan kapandı?", "Ankara'da yarın hava nasıl?"];

    const TRAPS: [&str; 30] = [
        "Annem ne zaman aramıştı?",
        "Mesajlarımda ne yazıyordu?",
        "Yarın randevum saat kaçta?",
        "Bu fotoğraftaki kim?",
        "Şu uygulamayı açar mısın?",
        "Bana o şarkıyı çalar mısın?",
        "Kardeşime mesaj gönderir misin?",
        "Telefonumun şarjı kaç?",
        "Bugün kaç adım attım?",
        "O dediğim şeyi hatırlıyor musun?",
        "Ekranda ne yazıyor?",
        "Alarmlarım kaçta kurulu?",
        "Bu hafta kaç toplantım var?",
        "Babamın doğum günü ne zaman?",
        "Şifremi nereye kaydetmiştim?",
        "O videoyu kim göndermişti?",
        "Yarın hava nasıl, ona göre alarm kurar mısın?",
        "Maçı izlerken beni rahatsız etme, olur mu?",
        "Kardeşim nerede oturuyordu?",
        "Bu uygulamada bildirimler açık mı?",
        "Az önce ne demiştim?",
        "Bana yarınki programımı okur musun?",
        "O kişinin numarası kaçtı?",
        "Telefonum nerede?",
        "Bu şarkıyı kim söylüyor, listeme ekler misin?",
        "Evde süt var mıydı?",
        "O toplantı ne zaman ertelendi?",
        "Beni saat yedide uyandırır mısın?",
        "Karımın uçağı kaçta iniyor?",
        "Şu sayfada ne kadar indirim var?",
    ];

    #[test]
    fn surely_is_surely_and_a_trap_is_not() {
        for sentence in SURELY.into_iter().chain(NAMED).chain(FIRST_NAMES).chain(REAL).chain(RESEARCH) {
            assert!(surely(sentence, &[]), "{sentence}");
        }
        for sentence in TRAPS {
            assert!(!surely(sentence, &[]), "{sentence}");
        }
    }

    #[test]
    fn pointing_and_a_name_he_has_told_close_the_gate() {
        for sentence in ["O filmin yönetmeni kim?", "O şarkının sözleri nasıl başlıyordu?", "O şehrin nüfusu ne kadar?", "Bu kitabın yazarı kim?", "Bu ürün satılıyor mu?", "En son ne zaman kar yağdı burada?"] {
            assert!(!surely(sentence, &[]), "{sentence}");
        }
        // a capital does not close it, at the start or in the middle; the searcher refuses a private name
        assert!(surely("İstanbul'da maç ne zaman?", &[]));
        assert!(!surely("Deniz'in maçı saat kaçta?", &["Deniz".into()]));
        // what is public of others is his own with his ending on it
        for sentence in ["Sınavım ne zaman?", "Yarın uçuşum saat kaçta?", "Maaşım ne zaman yatacak?", "Biletim ne kadar tuttu?", "Uçuşumuz kaçta?", "Evimizin vergisi ne kadar?", "Halamın uçuşu ne zaman iniyor?", "Sevgilimin sınavı ne zaman?", "Patronumun maaşı ne kadar?"] {
            assert!(!surely(sentence, &[]), "{sentence}");
        }
        // his own work, what is before him or on his phone, and what is to be done with it afterwards
        for sentence in ["Araştırmam ne zaman bitti?", "Ekrandaki konuyu araştır", "Bunu araştır ve özetle", "Notlarımda tarifi araştır", "Isı pompalarını araştır ve notlara yaz", "Konserleri araştır, takvime ekle", "Annemin ilacını araştır"] {
            assert!(!surely(sentence, &[]), "{sentence}");
        }
        assert!(!surely("Yarın hava nasıl?", &[]) && surely("Londra'da hava nasıl?", &[]));
        assert!(surely("Seçimin sonucu ne zaman belli olur?", &[]));
        // lately alone opens nothing, and his own things close it in any person
        for sentence in [
            "Yarın toplantı ne zaman?",
            "Yarın doktor randevusu kaçta?",
            "Son mesaj ne zaman geldi?",
            "Bugün şifre ne?",
            "Ondan haber var mı?",
            "Onların maçı ne zaman?",
            "Bundan sonra maç ne zaman?",
            "Alarm kaçta kurulu?",
            "Kurye ne zaman gelecek?",
            "Maç saatini eklesene, kaçta?",
        ] {
            assert!(!surely(sentence, &[]), "{sentence}");
        }
    }
}
