import SwiftUI

/// The page "Hafıza": everything that is remembered about the owner, by kind. Its rows lead to a `MemoryPlace`.
public struct MemoryScreen: View {
    private let state: MemoryState
    private let actions: MemoryActions

    public init(state: MemoryState, actions: MemoryActions) {
        self.state = state
        self.actions = actions
    }

    public var body: some View {
        PageScreen(localized("Hafıza")) {
            if state.isSearching {
                FoundEntries(state: state, actions: actions)
            } else {
                PageGroup { hero }
                if !state.places.isEmpty { Places(places: state.places, forget: actions.forgetPlace) }
                if state.entries.isEmpty {
                    if state.isMacThere { Teaching() }
                } else {
                    ForEach(MemoryState.chapters(of: state.entries), id: \.kind) { Chapter(kind: $0.kind, entries: $0.entries, isMacThere: state.isMacThere, actions: actions) }
                }
                PageGroup(localized("Hiç saklamadıklarım")) {
                    StatusLine(.shield, localized("Parolalar, kodlar, kart ve kimlik numaraları, para ve sağlık konuları, ekranda gördüklerim."), tone: .calm)
                }
                if !state.isEmpty {
                    PageGroup { DangerLink(localized("Hepsini unut"), to: MemoryPlace.forgetting) }
                }
            }
        }
    }

    private var hero: HeroRow {
        // without the Mac only what it knows is spoken of, with it everything that is kept
        switch (state.isMacThere, state.isMacThere ? state.isEmpty : state.entries.isEmpty) {
        case (false, _) where state.isAlone: HeroRow(.mac, title: localized("Hafızam Mac'te bekliyor"), detail: localized("Mac olmadan çalışırken bunları kullanamam, yenisini de aklımda tutamam."), tone: .calm)
        case (true, true): HeroRow(.memory, title: localized("Henüz bir şey bilmiyorum"), detail: localized("Bana söylemen yeter, aklımda tutarım."), tone: .calm)
        case (true, false): HeroRow(.memory, title: localized("\(state.entries.count + state.places.count) kayıt"), detail: localized("Yenisini öğretmek için söylemen yeter."), tone: .calm)
        case (false, true): HeroRow(.warning, title: localized("Mac'ine bağlı değil"), detail: localized("Hafıza Mac'inde durur. Bağlanınca burada görürsün."), tone: .urgent)
        case (false, false): HeroRow(.warning, title: localized("Mac'ine bağlı değil"), detail: localized("Bunlar son bildiklerim. Bağlanınca değiştirebilirsin."), tone: .urgent)
        }
    }
}

/// Everything of one kind, for those of which there are too many for the first page.
public struct MemoryKindScreen: View {
    private let kind: MemoryKind
    private let state: MemoryState
    private let actions: MemoryActions

    public init(kind: MemoryKind, state: MemoryState, actions: MemoryActions) {
        self.kind = kind
        self.state = state
        self.actions = actions
    }

    public var body: some View {
        let entries = state.found.filter { $0.kind == kind }
        PageScreen(kind.title) {
            if entries.isEmpty {
                PageNote(state.isSearching ? localized("Böyle bir kayıt yok.") : localized("Burada bir şey kalmadı."))
            } else {
                if !state.isSearching, let note = kind.note { PageNote(note) }
                LongGroup(localized("\(entries.count) kayıt"), entries) { EntryRow(entry: $0, isMacThere: state.isMacThere, actions: actions) }
            }
        }
    }
}

private struct FoundEntries: View {
    let state: MemoryState
    let actions: MemoryActions

    var body: some View {
        let chapters = MemoryState.chapters(of: state.found)
        if !state.foundPlaces.isEmpty { Places(places: state.foundPlaces, forget: actions.forgetPlace) }
        if chapters.isEmpty, state.foundPlaces.isEmpty {
            PageNote(localized("Böyle bir kayıt yok."))
        } else {
            ForEach(chapters, id: \.kind) { chapter in
                LongGroup("\(chapter.kind.title) (\(chapter.entries.count))", chapter.entries) { EntryRow(entry: $0, isMacThere: state.isMacThere, actions: actions) }
            }
        }
    }
}

/// The places of his. There is no page behind one: its name is all that is shown.
private struct Places: View {
    let places: [SavedPlace]
    let forget: (SavedPlace) -> Void

    var body: some View {
        PageGroup(localized("Yerlerin"), note: localized("Nerede oldukları yalnızca bu telefonda kalır.")) {
            // the button to delete is always there: nothing else can be done with one
            ForEach(places) { place in RemovableRow(RowLabel(place.name).sign(.place), isEditing: true) { forget(place) } }
        }
    }
}

private struct Chapter: View {
    let kind: MemoryKind
    let entries: [MemoryEntry]
    let isMacThere: Bool
    let actions: MemoryActions

    var body: some View {
        let firsts = MemoryState.firsts(of: entries)
        PageGroup("\(kind.title) (\(entries.count))", note: kind.note) {
            ForEach(firsts) { EntryRow(entry: $0, isMacThere: isMacThere, actions: actions) }
            if firsts.count < entries.count { LinkRow(RowLabel(localized("Tümünü göster")), to: MemoryPlace.kind(kind)) }
        }
    }
}

/// The fact first, and quietly why it is known. What can be done on its page a swipe or a long touch does, too.
private struct EntryRow: View {
    let entry: MemoryEntry
    let isMacThere: Bool
    let actions: MemoryActions
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        LinkRow(to: MemoryPlace.entry(entry)) {
            VStack(alignment: .leading, spacing: 3) {
                PageText(entry.text, \.body)
                reason.foregroundStyle(.soft)
            }
        }
        // without the Mac there is nothing to offer
        .contextMenu { if isMacThere { offers } }
        .accessibilityActions { if isMacThere { offers } }
        #if os(iOS)
        .swipeActions { if isMacThere { offers } }
        #endif
    }

    @ViewBuilder
    private var offers: some View {
        Button(role: .destructive) { actions.forget(entry) } label: { Label { Text(localized("Unut")) } icon: { Sign(.trash) } }
        if let isLocked = entry.isLocked {
            Button { actions.setLocked(entry, !isLocked) } label: { Label { Text(isLocked ? localized("Kilidi aç") : localized("Kilitle")) } icon: { Sign(isLocked ? .unlock : .lock) } }
        }
    }

    @ViewBuilder
    private var reason: some View {
        let isLocked = entry.isLocked == true
        if textSize.isAccessibilitySize {
            // very large words need the whole width
            if isLocked {
                HStack(spacing: 8) {
                    Sign(.lock).typeset(\.detail).capped(\.detail)
                    PageText(localized("Kilitli"), \.detail)
                }
                .accessibilityElement(children: .combine)
            }
            PageText(entry.reason, \.detail)
        } else {
            HStack(alignment: .firstTextBaseline, spacing: 5) {
                if isLocked { Sign(.lock).typeset(\.detail).accessibilityElement().accessibilityLabel(localized("Kilitli")) }
                // a long quotation is read in full on the page behind
                PageText(entry.reason, \.detail).lineLimit(2)
            }
        }
    }
}

/// What the owner can say as long as nothing is remembered.
private struct Teaching: View {
    var body: some View {
        PageGroup(localized("Örneğin şöyle de")) {
            ValueRow(RowLabel(localized("“Müziği bundan sonra hep Spotify'dan aç”")))
            ValueRow(RowLabel(localized("“Annem dediğim Fatma Hanım”")))
            ValueRow(RowLabel(localized("“Kahveyi sütlü içerim, aklında olsun”")))
        }
    }
}
