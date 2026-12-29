@testable import Looks
import LooksStudio
import SwiftUI
import Testing

@Suite("The page Mac olmadan kur")
struct SetupTests {
    private static let claude = KeyHouse(id: "claude_key", name: "Claude", company: "Anthropic", toCompany: "Anthropic'e", console: "Claude Console", isClaude: true)
    private static let sonnet = BrainModel(id: "claude-sonnet-5-6", name: "Sonnet 5.6")

    private static let allTunnels: [SetupState.Tunnel] = [
        .off,
        .starting,
        .on,
        .shutOut,
        .failed("iOS bağlantı iznini vermedi."),
    ]

    private static let allPairings: [PairingState] = [
        .notYet,
        .waiting(name: "Freefall 4821"),
        .done,
        .failed(.tooLate),
        .failed(.noWiFi),
        .failed(.refused),
        .ended,
    ]

    private static let allImages: [SetupState.ScreenImage] = [
        .notYet,
        .loading,
        .needsWiFi,
        .needsUnlock,
        .failed("Apple sunucusuna ulaşılamadı."),
        .ready,
    ]

    private static let missingKey = key(hasKey: false, isBusy: false, trouble: nil, usedToday: 0, model: nil)
    private static let refusedTypedKey = key(hasKey: false, isBusy: false, trouble: .refused, usedToday: 0, model: nil)
    private static let offlineTypedKey = key(hasKey: false, isBusy: false, trouble: .offline, usedToday: 0, model: nil)
    private static let busyKey = key(hasKey: false, isBusy: true, trouble: nil, usedToday: 0, model: sonnet)
    private static let noModelKey = key(hasKey: true, isBusy: false, trouble: nil, usedToday: 0, model: nil)
    private static let refusedKey = key(hasKey: true, isBusy: false, trouble: .refused, usedToday: 42, model: sonnet)
    private static let noCreditKey = key(hasKey: true, isBusy: false, trouble: .noCredit, usedToday: 130, model: sonnet)
    private static let dayLimitKey = key(hasKey: true, isBusy: false, trouble: .dayLimit, usedToday: 250, model: sonnet)
    private static let offlineKey = key(hasKey: true, isBusy: false, trouble: .offline, usedToday: 42, model: sonnet)
    private static let otherTroubleKey = key(hasKey: true, isBusy: false, trouble: .other("Sağlayıcı yanıt vermiyor."), usedToday: 42, model: sonnet)
    private static let unreadableSpendKey = key(hasKey: true, isBusy: false, trouble: nil, usedToday: nil, model: sonnet)
    private static let workingKey = key(hasKey: true, isBusy: false, trouble: nil, usedToday: 42, model: sonnet)

    private static let allKeys: [OwnKeyState] = [
        missingKey,
        refusedTypedKey,
        offlineTypedKey,
        busyKey,
        noModelKey,
        refusedKey,
        noCreditKey,
        dayLimitKey,
        offlineKey,
        otherTroubleKey,
        unreadableSpendKey,
        workingKey,
    ]

    private static func key(hasKey: Bool, isBusy: Bool, trouble: OwnKeyState.Trouble?, usedToday: Int?, model: BrainModel?) -> OwnKeyState {
        OwnKeyState(houses: [claude], house: claude, model: model, efforts: [], effort: nil, hasKey: hasKey, isBusy: isBusy, trouble: trouble, usedToday: usedToday, requestLimit: 50, dayLimit: 500)
    }

    @Test("a later step is never offered before an earlier one is done, across every combination")
    func strictOrder() {
        for tunnel in Self.allTunnels {
            for pairing in Self.allPairings {
                for image in Self.allImages {
                    for ownKey in Self.allKeys {
                        let state = SetupState(tunnel: tunnel, pairing: pairing, image: image, ownKey: ownKey)
                        let keyReady = ownKey.isWorking && ownKey.usedToday != nil

                        if tunnel != .on {
                            #expect([SetupState.NextStep.turnOnTunnel, .waitForTunnel, .toggleAirplaneMode].contains(state.nextStep))
                            #expect(state.action == nil || state.action?.kind == .turnOnTunnel)
                            #expect(!state.isReady)
                        } else if pairing != .done {
                            #expect(state.nextStep == .pair)
                            #expect(state.action?.kind == .openPairing)
                            #expect(!state.isReady)
                        } else if image != .ready {
                            #expect([SetupState.NextStep.loadImage, .waitForImage, .connectWiFiForImage, .unlockForImage].contains(state.nextStep))
                            #expect(state.action == nil || state.action?.kind == .loadImage)
                            #expect(!state.isReady)
                        } else if !keyReady {
                            #expect([SetupState.NextStep.setUpKey, .waitForKey, .waitForInternetForKey, .spendUnreadable].contains(state.nextStep))
                            #expect(state.action == nil || state.action?.kind == .openOwnKey)
                            #expect(!state.isReady)
                        } else {
                            #expect(state.nextStep == .ready)
                            #expect(state.isReady)
                            #expect(state.action == nil)
                            #expect(state.airplaneSteps == nil)
                            #expect(state.hero.tone == .calm)
                            #expect(state.rows.allSatisfy { $0.kind == .done })
                        }

                        // at most one row shows a spinner at any time
                        #expect(state.rows.filter { $0.kind == .waiting }.count <= 1)
                        // airplane mode steps never appear alongside a button
                        #expect(!(state.action != nil && state.airplaneSteps != nil))
                    }
                }
            }
        }
    }

    @Test("all done is promised only when all four steps are ready and working")
    func nothingPromisedEarly() {
        let ready = SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.workingKey)
        #expect(ready.isReady)
        #expect(ready.hero.title == "Mac olmadan hazırım")

        let incomplete: [SetupState] = [
            SetupState(tunnel: .off, pairing: .done, image: .ready, ownKey: Self.workingKey),
            SetupState(tunnel: .starting, pairing: .done, image: .ready, ownKey: Self.workingKey),
            SetupState(tunnel: .shutOut, pairing: .done, image: .ready, ownKey: Self.workingKey),
            SetupState(tunnel: .failed("İzin yok."), pairing: .done, image: .ready, ownKey: Self.workingKey),
            SetupState(tunnel: .on, pairing: .notYet, image: .ready, ownKey: Self.workingKey),
            SetupState(tunnel: .on, pairing: .waiting(name: "Freefall 1234"), image: .ready, ownKey: Self.workingKey),
            SetupState(tunnel: .on, pairing: .ended, image: .ready, ownKey: Self.workingKey),
            SetupState(tunnel: .on, pairing: .done, image: .notYet, ownKey: Self.workingKey),
            SetupState(tunnel: .on, pairing: .done, image: .loading, ownKey: Self.workingKey),
            SetupState(tunnel: .on, pairing: .done, image: .needsWiFi, ownKey: Self.workingKey),
            SetupState(tunnel: .on, pairing: .done, image: .needsUnlock, ownKey: Self.workingKey),
            SetupState(tunnel: .on, pairing: .done, image: .failed("Bağlantı koptu."), ownKey: Self.workingKey),
            SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.missingKey),
            SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.busyKey),
            SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.noModelKey),
            SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.refusedKey),
            SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.noCreditKey),
            SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.dayLimitKey),
            SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.offlineKey),
            SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.otherTroubleKey),
            SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.unreadableSpendKey),
        ]
        for state in incomplete {
            #expect(!state.isReady)
            #expect(!state.hero.title.localizedCaseInsensitiveContains("hazırım"))
            #expect(!state.hero.detail.localizedCaseInsensitiveContains("hazırım"))
        }
    }

    @Test("after a restart without Wi-Fi, airplane mode is the one next step while ready steps stay checked")
    func restartWithoutWiFi() {
        let state = SetupState(tunnel: .shutOut, pairing: .done, image: .ready, ownKey: Self.workingKey)
        #expect(state.nextStep == .toggleAirplaneMode)
        #expect(state.hero.tone == .urgent)
        #expect(state.hero.title == "Uçak modunu açıp kapat")
        #expect(state.action == nil)
        #expect(state.airplaneSteps?.count == 3)
        #expect(state.rows.map(\.kind) == [.pending, .done, .done, .done])
    }

    @Test("each step shows its own exact states and next action")
    func eachStepStates() {
        // Step 1: tunnel
        let start = SetupState(tunnel: .off, pairing: .notYet, image: .notYet, ownKey: Self.missingKey)
        #expect(start.nextStep == .turnOnTunnel && start.hero.tone == .calm && start.action?.title == "Dışarıda da çalış'ı aç")

        let starting = SetupState(tunnel: .starting, pairing: .notYet, image: .notYet, ownKey: Self.missingKey)
        #expect(starting.nextStep == .waitForTunnel && starting.action == nil && starting.rows[0].kind == .waiting)

        let tunnelFailed = SetupState(tunnel: .failed("İzin verilmedi."), pairing: .notYet, image: .notYet, ownKey: Self.missingKey)
        #expect(tunnelFailed.nextStep == .turnOnTunnel && tunnelFailed.hero.tone == .urgent && tunnelFailed.hero.detail == "İzin verilmedi." && tunnelFailed.action?.title == "Yeniden aç")

        // Step 2: pairing
        let pairNotYet = SetupState(tunnel: .on, pairing: .notYet, image: .notYet, ownKey: Self.missingKey)
        #expect(pairNotYet.nextStep == .pair && pairNotYet.hero.tone == .calm && pairNotYet.action?.title == "Eşleşmeye başla")
        #expect(pairNotYet.hero.detail.contains("Bir dakika"))

        let pairWaiting = SetupState(tunnel: .on, pairing: .waiting(name: "Freefall 4821"), image: .notYet, ownKey: Self.missingKey)
        #expect(pairWaiting.nextStep == .pair && pairWaiting.hero.detail.contains("Pair with Freefall 4821") && pairWaiting.rows[1].kind == .waiting)

        let pairEnded = SetupState(tunnel: .on, pairing: .ended, image: .ready, ownKey: Self.workingKey)
        #expect(pairEnded.nextStep == .pair && pairEnded.hero.tone == .urgent && pairEnded.rows.map(\.kind) == [.done, .pending, .done, .done])

        // Step 3: Apple's screen-reading image
        let imageNotYet = SetupState(tunnel: .on, pairing: .done, image: .notYet, ownKey: Self.workingKey)
        #expect(imageNotYet.nextStep == .loadImage && imageNotYet.hero.tone == .calm && imageNotYet.action?.title == "Yükle")
        #expect(imageNotYet.rows.map(\.kind) == [.done, .done, .pending, .done])

        let imageLoading = SetupState(tunnel: .on, pairing: .done, image: .loading, ownKey: Self.missingKey)
        #expect(imageLoading.nextStep == .waitForImage && imageLoading.action == nil && imageLoading.rows[2].kind == .waiting)

        let imageWiFi = SetupState(tunnel: .on, pairing: .done, image: .needsWiFi, ownKey: Self.missingKey)
        #expect(imageWiFi.nextStep == .connectWiFiForImage && imageWiFi.hero.tone == .urgent && imageWiFi.action == nil)

        let imageUnlock = SetupState(tunnel: .on, pairing: .done, image: .needsUnlock, ownKey: Self.missingKey)
        #expect(imageUnlock.nextStep == .unlockForImage && imageUnlock.hero.tone == .urgent && imageUnlock.action == nil)

        let imageFailed = SetupState(tunnel: .on, pairing: .done, image: .failed("Sunucu yanıt vermedi."), ownKey: Self.missingKey)
        #expect(imageFailed.nextStep == .loadImage && imageFailed.hero.tone == .urgent && imageFailed.hero.detail == "Sunucu yanıt vermedi." && imageFailed.action?.title == "Yeniden dene")

        // Step 4: own key
        let keyMissing = SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.missingKey)
        #expect(keyMissing.nextStep == .setUpKey && keyMissing.hero.tone == .calm && keyMissing.action?.title == "Anahtar ekle")

        let keyBusy = SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.busyKey)
        #expect(keyBusy.nextStep == .waitForKey && keyBusy.action == nil && keyBusy.rows[3].kind == .waiting)

        let keyNoModel = SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.noModelKey)
        #expect(keyNoModel.nextStep == .setUpKey && keyNoModel.hero.tone == .calm && keyNoModel.action?.title == "Model seç")

        let keyOffline = SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.offlineKey)
        #expect(keyOffline.nextStep == .waitForInternetForKey && keyOffline.hero.tone == .urgent && keyOffline.action == nil)

        let keyOfflineTyped = SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.offlineTypedKey)
        #expect(keyOfflineTyped.nextStep == .waitForInternetForKey && !keyOfflineTyped.hero.detail.contains("kendiliğinden çalışırım"))
        #expect(keyOfflineTyped.rows[3].value == "İnternet yok")

        let keyUnreadable = SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: Self.unreadableSpendKey)
        #expect(keyUnreadable.nextStep == .spendUnreadable && keyUnreadable.action == nil && !keyUnreadable.isReady)
    }

    @Test("no Turkish copy contains exclamation marks, technical jargon, or unverified timing promises")
    func wordingRules() {
        let forbiddenExact = ["!", "VPN", "DDI", "RSD", "API"]
        let forbiddenWords = ["vpn", "tünel", "ddi", "rsd", "imaj", "api", "hemen", "birazdan"]
        let samples: [SetupState] =
            Self.allTunnels.map { SetupState(tunnel: $0, pairing: .notYet, image: .notYet, ownKey: Self.missingKey) }
            + Self.allPairings.map { SetupState(tunnel: .on, pairing: $0, image: .notYet, ownKey: Self.missingKey) }
            + Self.allImages.map { SetupState(tunnel: .on, pairing: .done, image: $0, ownKey: Self.missingKey) }
            + Self.allKeys.map { SetupState(tunnel: .on, pairing: .done, image: .ready, ownKey: $0) }

        for state in samples {
            let texts = [state.hero.title, state.hero.detail, state.action?.title ?? ""]
                + (state.airplaneSteps ?? [])
                + state.rows.flatMap { [$0.title, $0.value] }
            for text in texts {
                for token in forbiddenExact {
                    #expect(!text.contains(token), "unexpected '\(token)' in '\(text)'")
                }
                let words = text.lowercased(with: Locale(identifier: "tr_TR"))
                    .split { !$0.isLetter }
                    .map(String.init)
                for forbidden in forbiddenWords {
                    #expect(!words.contains { $0.hasPrefix(forbidden) }, "unexpected '\(forbidden)' in '\(text)'")
                }
                if state.nextStep != .toggleAirplaneMode {
                    #expect(!text.localizedCaseInsensitiveContains("saniye"), "timing promise in '\(text)'")
                }
                if state.nextStep != .pair {
                    #expect(!text.localizedCaseInsensitiveContains("dakika"), "timing promise in '\(text)'")
                }
            }
        }
    }

    @MainActor
    @Test("every long word of the setup page stays whole at the largest text size, in every look and font", arguments: Look.all, [nil] + Family.allCases)
    func largestTextFits(look: Look, family: Family?) throws {
        try Fonts.register()
        let taste = Taste(look: look.id, family: family, size: .system)
        let checks: [(cut: @Sendable (TypeStyle) -> Cut, words: [String], room: CGFloat)] = [
            ({ $0.pageTitle }, ["olmadan"], 338),
            ({ $0.heading }, ["Eşleşmeye", "Eşleşmemiz", "adımlarını", "bağlantıyı"], 300),
            ({ $0.body }, ["Dışarıda", "anahtarın", "Yüklenemedi", "okunamıyor"], 300),
            ({ $0.detail }, ["güncellenince", "düşünebilmem", "kendiliğinden", "büyütebilirsin."], 260),
        ]
        for (cut, words, room) in checks {
            for word in words {
                let width = Survey.width(of: PageText(word, cut: cut).wearing(taste).dynamicTypeSize(.accessibility5))
                #expect(width <= room, "\(word) is \(width.rounded()) wide")
            }
        }
    }
}
