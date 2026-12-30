import Looks

/// What is made up is made up in the language of the picture.
func said(_ turkish: String, _ english: String) -> String { Language.now == .turkish ? turkish : english }

/// Invented moments of the app, one for every phase. All names and texts are made up.
public enum Samples {
    public static let level = 0.55
    /// A moment in which nothing that circles points straight up.
    public static let time = 1000.3

    public static func home(_ phase: Phase) -> HomeState {
        let notices: [Notice] = switch phase {
        case .idle: [.noMac]
        case .working: [.fullTrust(end: said("bitiş 14:30", "until 2:30 PM"))]
        default: []
        }
        return HomeState(flight: flight(phase), notices: notices, needsPermission: false, hasPast: phase == .landed || phase == .failed)
    }

    /// The first start: nothing is allowed, nothing is connected, nothing was asked.
    public static var firstStart: HomeState { HomeState(flight: flight(.idle), notices: [.noMac], needsPermission: true, hasPast: false) }

    /// As the app is opened most of the time: connected, and used before.
    public static var used: HomeState { HomeState(flight: flight(.idle), notices: [], needsPermission: false, hasPast: true) }

    /// Everything at once, and an answer that takes many lines. It has to be read by scrolling, not cut off.
    public static var crowded: HomeState { HomeState(
        flight: Flight(
            phase: .landed, altitude: 0, heard: said("Bugün neler var, akşam hava nasıl olacak ve yarın için alarmım kurulu mu?", "What's on today, how will the weather be this evening, and is my alarm set for tomorrow?"),
            status: said("Üç randevun var: 09.30'da diş hekimi, 13.00'te Elif'le öğle yemeği, 17.45'te veli toplantısı. Akşam yağmur bekleniyor, eve dönerken trafik yoğun olabilir. Yarın sabah için alarmın 07.00'ye kurulu.", "You have three appointments: dentist at 9:30 AM, lunch with Emma at 1 PM, parents' evening at 5:45 PM. Rain is expected this evening, and traffic may be heavy on your way home. Your alarm for tomorrow morning is set for 7 AM."),
            inquiry: nil
        ),
        notices: [.warning(ending), .fullTrust(end: said("sen bitirene kadar", "until you end it"))], needsPermission: true, hasPast: true
    ) }

    /// A request of several steps that waits for the owner, with every state a step can have.
    public static func job(_ phase: Phase) -> HomeState {
        var state = home(phase)
        state.notices = []
        state.flight.heard = said("Yarınki yemeğe gelen herkese iptal yaz ve rezervasyonu sil", "Tell everyone who is coming to dinner tomorrow that it's canceled, and delete the reservation")
        state.flight.altitude = 0.5
        if phase == .working { state.flight.status = "3/7 · WhatsApp" }
        state.steps = [
            JobStep(title: said("Takvimdeki yemeğe kimler geliyor", "Who is coming to the dinner in the calendar"), state: .done),
            JobStep(title: said("Ali'ye yarınki yemeğin iptal olduğunu, başka bir gün haber vereceğimi yaz", "Text Tom that tomorrow's dinner is canceled and that I'll suggest another day"), state: .running),
            JobStep(title: said("Ayşe'ye yemeğin iptal olduğunu yaz", "Text Emma that dinner is canceled"), state: .parked),
            JobStep(title: said("Mehmet'e yemeğin iptal olduğunu yaz", "Text Liam that dinner is canceled"), state: .waiting),
            JobStep(title: said("Restorandaki rezervasyonu sil", "Delete the reservation at the restaurant"), state: .failed),
            JobStep(title: said("Yemeği takvimden sil", "Delete the dinner from the calendar"), state: .unsure),
            JobStep(title: said("İptal olduğunu not et", "Write down that it was canceled"), state: .skipped),
        ]
        return state
    }

    /// Four moments for the README: a request, its parts, a question before paying, and what is said at the end. The request and the answer are those of a real try
    /// on the phone (2026-12-30), with a note that was made up for it.
    public static var story: [(name: String, state: HomeState)] {
        let request = said("Sunum notuma bak. Taksim'den yürüyeceğim ve on dakika erken varmak istiyorum. Ne zaman çıkacağımı ve ne alacağımı hatırlat.", "Check my talk note. I'm walking there from Taksim and want to be ten minutes early. Remind me when to leave and what to bring.")
        let moment = { (phase: Phase, altitude: Double, heard: String, status: String, inquiry: Inquiry?) in
            HomeState(flight: Flight(phase: phase, altitude: altitude, heard: heard, status: status, inquiry: inquiry), notices: [], needsPermission: false, hasPast: true)
        }
        var working = moment(.working, 0.6, request, said("2/3 · Harita", "2/3 · Maps"), nil)
        working.steps = [
            JobStep(title: said("Sunum notunu oku", "Read the talk note"), state: .done),
            JobStep(title: said("Taksim'den Galata Kulesi'ne yürüyüş süresini bul", "Find the walking time from Taksim to Galata Tower"), state: .running),
            JobStep(title: said("Ne zaman çıkacağını ve ne alacağını hatırlat", "Set a reminder when to leave and what to bring"), state: .waiting),
        ]
        let paying = Inquiry(question: said("Ödeme yapayım mı?", "Should I pay?"), place: said("Ödeme, Safari", "Checkout, Safari"), content: said("249,90 TL öde", "Pay €12.90"), yes: said("Öde", "Pay"), no: said("Vazgeç", "Cancel"))
        return [
            ("listening", moment(.listening, 1, request, "", nil)),
            ("working", working),
            ("asking", moment(.asking, 0.2, said("Yedek bir HDMI kablosu sipariş et", "Order a spare HDMI cable"), paying.question, paying)),
            ("landed", moment(.landed, 0, request, said("Sunumun 14.00'te Galata Kulesi kuzey kapısında, Taksim'den 24 dakika yürüyüş. 31 Aralık Perşembe 13.26'da çıkmanı ve HDMI kablosunu almanı hatırlatacağım.", "Your talk is at 14:00 at Galata Tower, north door, a 24-minute walk from Taksim. You'll be reminded on Thursday, December 31 at 13:26 to leave and bring the HDMI cable."), nil)),
        ]
    }

    /// As the Mac says it (mac/src/core/account.rs).
    public static var ending: String { said("Mac'indeki Claude oturumunun son günü 1 Ocak. Yenilemek için Mac'te Terminal'i açıp claude auth login yaz.", "Claude on your Mac is signed in until January 1. To renew it, type claude auth login in Terminal on your Mac.") }

    public static func flight(_ phase: Phase) -> Flight {
        switch phase {
        case .idle: Flight(phase: phase, altitude: 0, heard: "", status: "", inquiry: nil)
        case .listening: Flight(phase: phase, altitude: 1, heard: said("Yarın sabah yediye alarm kur ve", "Set an alarm for seven tomorrow and"), status: "", inquiry: nil)
        case .working: Flight(phase: phase, altitude: 0.43, heard: said("Ali'ye geliyorum yaz", "Text Tom that I'm on my way"), status: said("WhatsApp açılıyor", "Opening WhatsApp"), inquiry: nil)
        case .asking: Flight(phase: phase, altitude: 0.2, heard: said("Ali'ye geliyorum yaz", "Text Tom that I'm on my way"), status: inquiry.question, inquiry: inquiry)
        case .landed: Flight(phase: phase, altitude: 0, heard: said("Yarın hava nasıl olacak?", "What will the weather be like tomorrow?"), status: said("Yarın Oulu'da kar var. En yüksek 2°, en düşük -1°.", "It will snow in Oulu tomorrow. High 2°, low -1°."), inquiry: nil)
        case .failed: Flight(phase: phase, altitude: 0.5, heard: said("Netflix'i aç", "Open Netflix"), status: said("Mac'ine ulaşamadım, isteğini göndermedim. Bir daha söyle.", "I couldn't reach your Mac, so I didn't send your request. Tell me again."), inquiry: nil)
        }
    }

    public static func island(_ phase: Phase, _ outfit: Outfit) -> IslandState {
        let flight = flight(phase)
        let text = phase == .listening ? flight.heard : flight.status
        return IslandState(phase: phase, text: text, altitude: flight.altitude, inquiry: flight.inquiry, outfit: outfit, doing: phase == .working ? .searching : nil)
    }

    public static var inquiry: Inquiry { Inquiry(
        question: said("Göndereyim mi?", "Should I send it?"), place: said("Ali, WhatsApp", "Tom, WhatsApp"),
        content: said("Yarın akşam yedide sizde oluruz, gelirken bir şey getirelim mi?", "We'll be at your place at seven tomorrow evening. Should we bring something?"), yes: said("Gönder", "Send"), no: said("Vazgeç", "Cancel")
    ) }

    /// Long answers of every kind: a day, a list with distances, a recipe, steps, and nothing but prose.
    public static var answers: [(name: String, state: HomeState)] { [
        ("day", said("Bugün neler var, akşam hava nasıl, yarın alarmım kurulu mu?", "What's on today, how is the weather this evening, is my alarm set for tomorrow?"), said("Üç randevun var, akşam yağmurlu. 09.30'da diş hekimi, Merkez Kliniği, 2. kat. 13.00'te Elif'le öğle yemeği, Liman Lokantası. 17.45'te veli toplantısı, okulda B salonu. En yüksek 4°, en düşük -1°. Eve dönerken trafik yoğun olabilir, toplantıdan sonra 25 dakika sürer. Yarın sabah için alarmın 07.00'ye kurulu.", "Three appointments, rain tonight. 9:30 AM dentist, Central Clinic, 2nd floor. 1 PM lunch with Emma, Harbor Diner. 5:45 PM parents' evening, room B at school. High 4°, low -1°. Traffic may be heavy on your way home, 25 minutes after the meeting. Your alarm for tomorrow morning is set for 7 AM.")),
        ("list", said("Yakınımdaki açık eczaneleri söyle", "Tell me the pharmacies near me that are open"), said("En yakını Merkez Eczanesi, 350 metre. Açık yedi eczane daha var: Çınar Eczanesi, 600 m, 20.00'ye kadar; İstasyon Eczanesi, 900 m, 22.00'ye kadar; Güneş Eczanesi, 1,2 km, 20.00'ye kadar; Liman Eczanesi, 1,4 km, 21.00'e kadar; Park Eczanesi, 1,9 km, 19.00'a kadar; Şifa Eczanesi, 2,3 km, gece yarısına kadar; Üniversite Eczanesi, 3,1 km, 21.00'e kadar.", "The nearest is Central Pharmacy, 350 meters. Seven more are open: Maple Pharmacy, 600 m, until 8 PM; Station Pharmacy, 900 m, until 10 PM; Sun Pharmacy, 1.2 km, until 8 PM; Harbor Pharmacy, 1.4 km, until 9 PM; Park Pharmacy, 1.9 km, until 7 PM; Care Pharmacy, 2.3 km, until midnight; Campus Pharmacy, 3.1 km, until 9 PM.")),
        ("recipe", said("Mercimek çorbası nasıl yapılır?", "How do I make lentil soup?"), said("Mercimek çorbası 35 dakikada hazır. Malzemeler: 1,5 su bardağı kırmızı mercimek, 1 soğan, 1 havuç, 2 yemek kaşığı tereyağı, 7 su bardağı su, tuz.\nYapılışı:\n1. Soğanı ve havucu tereyağında kavur, 5 dakika.\n2. Mercimeği ve suyu koy, kapağı kapalı kısık ateşte pişir, 25 dakika.\n3. Blenderdan geçir, limonla servis et.\nKoyu gelirse sıcak su ekle. Buzdolabında kapalı kapta üç gün durur.", "Lentil soup is ready in 35 minutes. Ingredients: 1.5 cups red lentils, 1 onion, 1 carrot, 2 tablespoons butter, 7 cups water, salt.\nSteps:\n1. Fry the onion and the carrot in the butter, 5 minutes.\n2. Add the lentils and the water, cover and simmer, 25 minutes.\n3. Blend it and serve with lemon.\nIf it gets too thick, add hot water. It keeps for three days in a closed container in the fridge.")),
        ("prose", said("Kuzey ışıkları neden oluşur?", "What causes the northern lights?"), said("Güneşten gelen parçacıklar havayı ısıtır. Güneş sürekli elektrik yüklü parçacıklar saçar, Dünya'nın manyetik alanı da bunları kutuplara doğru yönlendirir. Parçacıklar yüz kilometre kadar yukarıda oksijen ve azota çarpar. Yeşil ve kırmızı ışık oksijenden, mavi ve mor ışık azottan gelir. Görmek için gökyüzü karanlık ve açık olmalı, en iyi zaman eylülle mart arasında gece yarısına yakın saatlerdir.", "Particles from the sun make the air glow. The sun constantly throws out electrically charged particles, and the Earth's magnetic field leads them toward the poles. About a hundred kilometers up, the particles hit oxygen and nitrogen. Green and red light comes from oxygen, blue and violet light from nitrogen. To see it, the sky has to be dark and clear, and the best time is around midnight between September and March.")),
        ("written", said("Bu yazıyı özetle", "Summarize this article"), said("Belediye yalıtım masrafının yüzde kırkını geri ödeyecek. Son başvuru **15 Şubat**.\n\n## Kimler başvurabilir\n- **2000'den önce** yapılmış binalar\n- Kararı çoğunlukla alan apartmanlar\n\n## Ne gerekiyor\n1. Apartman kararı\n2. Keşif raporu\n3. Üç ayrı firmadan teklif\n\n## Bilmen gerekenler\nPara iş bittikten sonra, **altı ay içinde** yatıyor. Masrafı önce siz karşılıyorsunuz.", "The city will pay back forty percent of what insulation costs. Apply by **February 15**.\n\n## Who can apply\n- Buildings from **before 2000**\n- Houses where most owners agree\n\n## What you need\n1. The decision of the owners\n2. A survey\n3. Quotes from three companies\n\n## Good to know\nThe money comes **within six months** after the work is done. You pay for it first.")),
        ("table", said("Üç yolculuğu tek tabloda karşılaştır", "Compare the three trips in one table"), said("İki yolculuk için vize gerekiyor, aktarma için **gerekmiyor**. En pahalısı kurs.\n\n## Karşılaştırma\n| Yolculuk | Gereken | Ücret | En erken başvuru |\n|---|---|---|---|\n| Londra, 4 gün | Ziyaretçi vizesi | 135 £ | 3 ay önce |\n| Aktarma | Oturum kartın yeterli | yok | - |\n| Leeds, 9 ay | Öğrenci vizesi | 558 £ ve 776 £ sağlık katkısı | 6 ay önce |\n\nÜcretler 30 Aralık'ta okundu.", "Two of the trips need a visa, the change of planes needs **none**. The course costs most.\n\n## Side by side\n| Trip | What you need | Cost | Apply from |\n|---|---|---|---|\n| London, 4 days | Visitor visa | £135 | 3 months before |\n| Changing planes | Your residence card | nothing | - |\n| Leeds, 9 months | Student visa | £558 and £776 for health care | 6 months before |\n\nThe fees were read on 30 December.")),
    ].map { name, question, text in
        var state = HomeState(flight: Flight(phase: .landed, altitude: 0, heard: question, status: text, inquiry: nil), notices: [], needsPermission: false, hasPast: true)
        // what is on a map has one more key below it
        state.hasPlaces = name == "list"
        return (name, state)
    } }

    /// The same, but nearly everything else is there as well.
    public static var crowdedAnswer: HomeState {
        var state = crowded
        state.flight = answers[0].state.flight
        state.isReading = true
        return state
    }
}
