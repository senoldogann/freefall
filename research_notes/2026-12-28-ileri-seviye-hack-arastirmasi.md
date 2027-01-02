# İleri seviye iOS yolları: Freefall için ne gerçekten işe yarar

28 Aralık 2026. Sahibin "iOS servislerini hackle, web'de kötü yolları dene" isteğine cevap: üç gerçek teknik, kaynaklarıyla, hangisi Freefall'a uyuyor hangisi uymuyor.

## 1. IOHIDEventSystemClient — doğrudan dokunuş enjeksiyonu

`IOHIDEventSystemClientCreate` + `IOHIDEventSystemClientDispatchEvent` SpringBoard'un kendi dokunuşları üretme yolu (veency, SimulateTouch, hidspringboard kaynak kodları hâlâ halka açık). Mevcut AX tabanlı yönteminden (650ms+ gecikme, `guard.rs:403`'teki ikinci dokunuş sorunu) çok daha hızlı ve güvenilir.

**Ama:** çağrı `com.apple.springboard` bundle id'siyle platform imzası ister; jailbreak'siz cihazda çalışmaz (StackOverflow 2014'ten beri aynı, entitlement kontrolü hâlâ duruyor).

## 2. pymobiledevice3 / DVT instrümentasyon servisleri — jailbreak'siz, Mac üzerinden

`lockdownd` + `RemoteXPC` ile telefon zaten Mac'e güveniyor (Freefall'ın `setup.rs`/`Link.swift` tasarımı bunu kullanıyor). `pymobiledevice3` bu güveni kullanarak Developer Mode + AMFI servisini açıp DVT tabanlı (Instruments'ın kullandığı) süreç kontrolü, ekran yakalama ve XCTest otomasyon servislerine ulaşıyor — jailbreak gerekmiyor, yalnız "Geliştirici Modu" açık olmalı.

Rapordaki terk edilmiş XCTest denemesi muhtemelen yanlış kütüphaneyle (iphone-cli'nin `ax::set_value`) yapılmıştı; `pymobiledevice3`'ün kendi DVT yolu farklı, ölçülmeye değer. Kaynak: `doronz88.github.io/pymobiledevice3` (Developer Mode, RemoteXPC, Mobile Image Mounter sayfaları).

**Önerim:** mevcut AX+clipboard yöntemini değiştirmeden, DVT servislerini ayrı bir hız denemesi olarak test edin; tutarsa yazma/okuma hızındaki asıl darboğazı (research_notes'taki "too-fast", "long-tasks" notlarındaki ölçümler) çözebilir.

## 3. TrollStore — artık işe yaramıyor, boşuna zaman harcama

TrollStore (CoreTrust/AMFI açığıyla jailbreak'siz kalıcı kurulum + geniş entitlement) yalnız iOS 14.0–17.0.1 öncesi sürümlerde çalışıyor; iOS 26'da kapalı (builds.io, 2026 kaynağı). Freefall'ın hedef cihazları güncel iOS olduğu için bu yol artık kapalı; TrollStore'a dayanan bir plan yapmayın.

## 4. Gerçek, hemen uygulanabilir açık: Link.swift kimliksiz soket (rapordaki #16)

Bu üçünden farklı olarak, SON-RAPOR.md'nin 16. bulgusu zaten gerçek ve küçük: `47811` portu kimlik sormadan son bağlanan işlemi Mac sayıyor; telefondaki başka bir uygulama bağlanıp trafiği okuyabilir/sahte cevap verebilir. Çözüm tek satırlık: Mac ile ortak bir HMAC anahtarı paylaşıp her mesajı imzalamak. Bu, "ileri seviye" araştırmanın aksine bugün, jailbreak'siz, hemen düzeltilebilir bir güvenlik açığı.

## Sonuç

Sahibin istediği "kötü yollar"ın ikisi (IOHID enjeksiyonu, TrollStore) jailbreak'siz cihazda gerçekçi değil; biri (pymobiledevice3/DVT) gerçek ve ölçülmeye değer bir hız denemesi; dördüncüsü zaten kendi raporumuzda bulunmuş gerçek bir açık ve en öncelikli iş budur.
