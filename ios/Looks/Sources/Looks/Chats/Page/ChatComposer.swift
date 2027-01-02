import SwiftUI

/// What the round key of the field does right now.
enum RoundKey: Equatable {
    case send, stop, rest

    /// `hasWords` is whether something is written. What is only added is no request: nobody knows what he wants with it.
    static func now(hasWords: Bool, isLoading: Bool, isListening: Bool, isUnderWay: Bool) -> RoundKey {
        if isListening { return .send }
        if hasWords { return isLoading ? .rest : .send }
        return isUnderWay ? .stop : .rest
    }
}

/// The field at the foot of a chat, with everything that belongs to what he says next.
struct ChatComposer: View {
    let composer: ComposerState
    @Binding var draft: String
    /// What the empty field says.
    let hint: String
    let isUnderWay: Bool
    let flight: Flight
    let level: @MainActor () -> Double
    /// Whether the stage of the look stands in the field while he speaks. On the page of a new chat it is large already.
    let hasStage: Bool
    let actions: ChatActions
    @Environment(\.look) private var look
    @Environment(\.chatScale) private var scale
    @FocusState private var isWriting: Bool

    private var isListening: Bool { flight.phase == .listening }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !composer.tray.items.isEmpty || composer.tray.mode == .loading { ChatTray(tray: composer.tray, act: actions.attach).padding(.bottom, 10) }
            words
            keys.padding(.top, 10)
        }
        .padding(.horizontal, 14)
        .padding(.top, 14)
        .padding(.bottom, 10)
        .contentShape(.rect)
        .onTapGesture { isWriting = true }
        .surface(.field, in: look.corners[\.card])
        .animation(look.motion.quick, value: isListening)
        .animation(look.motion.quick, value: composer)
    }

    @ViewBuilder
    private var words: some View {
        if isListening {
            Text(flight.heard.isEmpty ? localized("Dinliyorum") : flight.heard)
                .chat(.said)
                .lineLimit(6)
                .truncationMode(.head)
                .foregroundStyle(flight.heard.isEmpty ? .soft : .ink)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 2)
                .accessibilityAddTraits(.updatesFrequently)
        } else {
            ZStack(alignment: .topLeading) {
                if draft.isEmpty { Text(hint).chat(.said).foregroundStyle(.soft).allowsHitTesting(false).accessibilityHidden(true) }
                TextField(hint, text: $draft, prompt: Text(verbatim: ""), axis: .vertical)
                    .textFieldStyle(.plain)
                    .chat(.said)
                    .lineLimit(1...6)
                    .focused($isWriting)
                    .accessibilityLabel(hint)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 2)
        }
    }

    private var keys: some View {
        HStack(alignment: .bottom, spacing: 2) {
            if isListening {
                key(.close, localized("Vazgeç"), action: actions.stop)
                Spacer(minLength: 0)
                if hasStage { SmallStage(flight: flight, level: level, talk: actions.talk) }
            } else {
                AddMenu(tray: composer.tray, attach: actions.attach, openVault: actions.openVault)
                chips.frame(maxWidth: .infinity, alignment: .trailing)
                key(.microphone, localized("Konuş")) {
                    isWriting = false
                    actions.talk()
                }
            }
            round.padding(.leading, 4)
        }
        // the sign of the first key stands below the words, and not its edge
        .padding(.leading, -8)
        // keys do not grow as far as what is read
        .environment(\.chatScale, min(max(scale, 0.9), 1.5))
    }

    /// Both beside each other leave no room for the sign and for how much is thought, and larger letters none for the other chip. No `ViewThatFits`: it builds all it could show anew
    /// whenever the page is measured, and every second of the title measures it.
    private var chips: some View {
        let hasBoth = composer.fullTrust != nil, isTall = scale > (hasBoth ? 1.05 : 1.25)
        let row = isTall ? AnyLayout(VStackLayout(alignment: .trailing, spacing: 0)) : AnyLayout(HStackLayout(spacing: 6))
        return row {
            if let end = composer.fullTrust { TrustChip(end: end, finish: actions.endFullTrust).layoutPriority(1) }
            ThinkerChip(thinker: composer.thinker, hasEffort: !hasBoth && !isTall, hasSign: !hasBoth || isTall, choose: actions.chooseThinker)
        }
        // below each other they have room for a second line
        .lineLimit(isTall ? 2 : 1)
    }

    private func key(_ glyph: Glyph, _ name: String, action: @escaping () -> Void) -> some View {
        Button(action: action) { KeySign(glyph: glyph) }.buttonStyle(.plain).accessibilityLabel(name)
    }

    private var round: some View {
        let hasWords = !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        let now = RoundKey.now(hasWords: hasWords, isLoading: composer.tray.mode == .loading, isListening: isListening, isUnderWay: isUnderWay)
        return Button {
            switch now {
            case .send where isListening: actions.talk()
            case .send:
                // the answer needs the room of the keyboard
                isWriting = false
                actions.send()
            case .stop: actions.stop()
            case .rest: break
            }
        } label: {
            RoundSign(key: now)
        }
        .buttonStyle(.plain)
        .disabled(now == .rest)
        .accessibilityLabel(now == .stop ? localized("Durdur") : localized("Gönder"))
        .sensoryFeedback(.impact(weight: .light), trigger: now) { before, after in before == .send && after != .send }
    }
}

/// A sign that is a key: as large as its letters, with room for a finger around it.
private struct KeySign: View {
    let glyph: Glyph
    @Environment(\.chatScale) private var scale
    static let side: CGFloat = 36

    var body: some View {
        Sign(glyph)
            .font(.system(size: 18 * scale, weight: .regular))
            .frame(width: max(Self.side, 30 * scale), height: max(Self.side, 30 * scale))
            .contentShape(.rect)
    }
}

private struct RoundSign: View {
    let key: RoundKey
    @Environment(\.look) private var look
    @Environment(\.chatScale) private var scale

    var body: some View {
        let side = 30 * max(scale, 1)
        Sign(key == .stop ? .stop : .send)
            .font(.system(size: (key == .stop ? 13 : 16) * max(scale, 1), weight: .semibold))
            .contentTransition(.symbolEffect(.replace))
            .foregroundStyle(ink)
            .frame(width: side, height: side)
            .background(ground, in: .circle)
            .padding((max(KeySign.side, side) - side) / 2)
            .contentShape(.circle)
            .animation(look.motion.quick, value: key)
    }

    private var ink: Ink {
        switch key {
        case .send: .onSignal
        case .stop: .onDeep
        case .rest: .soft
        }
    }

    private var ground: Ink {
        switch key {
        case .send: .signal
        case .stop: .deep
        case .rest: .quiet
        }
    }
}

/// What goes along with the next words, from the menu of iOS.
private struct AddMenu: View {
    let tray: AttachmentTray
    let attach: (AttachmentTray.Action) -> Void
    let openVault: () -> Void

    var body: some View {
        Menu {
            item(.vault, localized("Kasadan"), action: openVault)
            Group {
                item(.file, localized("Dosya seç")) { attach(.file) }
                item(.picture, localized("Fotoğraf ya da video seç")) { attach(.photos) }
                item(.camera, localized("Fotoğraf çek")) { attach(.camera) }
            }
            .disabled(!tray.canAdd)
        } label: {
            KeySign(glyph: .plus)
        }
        .menuOrder(.fixed)
        .menuStyle(.button)
        .menuIndicator(.hidden)
        .buttonStyle(.plain)
        .fixedSize()
        .accessibilityLabel(localized("Ek ekle"))
    }

    private func item(_ glyph: Glyph, _ name: String, action: @escaping () -> Void) -> some View {
        Button(action: action) { Label { Text(name) } icon: { Sign(glyph) } }
    }
}

/// Who thinks in this chat. A touch opens the choice.
private struct ThinkerChip: View {
    let thinker: ComposerState.Thinker
    let hasEffort: Bool
    let hasSign: Bool
    let choose: () -> Void

    var body: some View {
        Button(action: choose) {
            HStack(spacing: 6) {
                if hasSign { Sign(.brain).foregroundStyle(.signalText) }
                Text(thinker.name).fontWeight(.semibold).minimumScaleFactor(0.85)
                if hasEffort, let effort = thinker.effort { Text(effort).foregroundStyle(.soft) }
                Sign(.unfold).imageScale(.small).foregroundStyle(.soft)
            }
            .chat(.step)
            .padding(.horizontal, 6)
            .frame(minHeight: KeySign.side)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel([localized("Düşünen: \(thinker.name)"), thinker.effort].compactMap(\.self).joined(separator: ", "))
    }
}

/// That nothing is asked any more, and until when. A touch ends it.
private struct TrustChip: View {
    let end: String
    let finish: () -> Void

    var body: some View {
        Button(action: finish) {
            HStack(spacing: 5) {
                Sign(.unlock)
                Text(localized("Tam yetki · \(end)"))
            }
            .chat(.small)
            .foregroundStyle(.warning)
            .padding(.horizontal, 9)
            .padding(.vertical, 5)
            .background(.quiet, in: .capsule)
            .frame(minHeight: KeySign.side)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(localized("Tam yetki · \(end)"))
        .accessibilityHint(localized("Tam yetkiyi bitirir"))
    }
}

/// The stage of the look as small as a key, so that he sees that he is heard.
private struct SmallStage: View {
    let flight: Flight
    let level: @MainActor () -> Double
    let talk: () -> Void
    @Environment(\.look) private var look

    /// Stages draw lines and light of their own width, so a large one is made small instead of drawing a small one.
    private static let drawn: CGFloat = 132
    private static let side: CGFloat = 44

    var body: some View {
        ZStack {
            look.drawing.anyBackdrop(flight)
            Running(flight: flight, level: level, rate: look.motion.stageRate.inPhase(flight.phase)) {
                look.drawing.anyAura($0, around: CGRect(origin: .zero, size: CGSize(width: Self.drawn, height: Self.drawn)))
            }
            StageButton(flight: flight, level: level, talk: talk)
        }
        .frame(width: Self.drawn, height: Self.drawn)
        .clipShape(.circle)
        .scaleEffect(Self.side / Self.drawn)
        .frame(width: Self.side, height: Self.side)
        .clipped()
    }
}

/// What he has added, each with a key that takes it away.
private struct ChatTray: View {
    let tray: AttachmentTray
    let act: (AttachmentTray.Action) -> Void
    @Environment(\.look) private var look

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 8) {
                ForEach(Array(tray.items.enumerated()), id: \.offset) { place, item in
                    Button { act(.remove(place)) } label: { added(item) }.buttonStyle(.plain).accessibilityLabel(name(item, place))
                }
                if tray.mode == .loading {
                    Button { act(.cancel) } label: { named(localized("Hazırlanıyor"), .clock) }.buttonStyle(.plain).accessibilityLabel(localized("Ek hazırlamayı iptal et"))
                }
            }
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
    }

    private func name(_ item: AttachmentTray.Item, _ place: Int) -> String {
        switch item {
        case .photo: localized("\(place + 1). fotoğrafı kaldır")
        case let .file(name): localized("\(name) ekini kaldır")
        }
    }

    @ViewBuilder
    private func added(_ item: AttachmentTray.Item) -> some View {
        switch item {
        case let .photo(data):
            AddedPhoto(data: data)
                .frame(width: 60, height: 60)
                .clipShape(look.corners[\.chip])
                .overlay(alignment: .topTrailing) {
                    Sign(.close).font(.system(size: 9, weight: .bold)).foregroundStyle(.onDeep).frame(width: 20, height: 20).background(.deep, in: .circle).padding(3)
                }
        case let .file(name): named(name, .file)
        }
    }

    private func named(_ name: String, _ glyph: Glyph) -> some View {
        HStack(spacing: 8) {
            Sign(glyph).foregroundStyle(.signalText)
            Text(name).lineLimit(1).truncationMode(.middle).frame(maxWidth: 220)
            Sign(.close).imageScale(.small).foregroundStyle(.soft)
        }
        .chat(.step)
        .padding(.horizontal, 12)
        .frame(minHeight: 40)
        .background(.quiet, in: look.corners[\.chip])
    }
}

private struct AddedPhoto: View {
    let data: Data
    @State private var image: CGImage?

    var body: some View {
        Rectangle()
            .fill(.quiet)
            .overlay { if let image { Image(decorative: image, scale: 1).resizable().scaledToFill() } }
            .task(id: data) { image = await ChatPictures.small(from: data) }
    }
}
