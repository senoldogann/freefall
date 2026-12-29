import SwiftUI

/// Shown until iOS has asked for everything the phone can do by itself, which it does only once and only in here.
struct PermissionCard: View {
    let isShown: Bool
    let allow: () -> Void
    @Environment(\.look) private var look

    var body: some View {
        if isShown {
            VStack(alignment: .leading, spacing: 14) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(localized("Alarm, takvim ve anımsatıcıları anında yapayım")).typeset(\.heading)
                    Text(localized("Bir kere izin vermen yeterli. Mac'in kapalıyken de çalışır.")).typeset(\.detail).foregroundStyle(.soft)
                }
                Button(action: allow) {
                    Text(localized("İzinleri ver"))
                        .typeset(\.heading)
                        .foregroundStyle(.onDeep)
                        .frame(maxWidth: .infinity, minHeight: 48)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .surface(.main, in: look.corners[\.button])
            }
            .multilineTextAlignment(.leading)
            .padding(16)
            .surface(.card, in: look.corners[\.card])
            .placed(.permission)
            .entering(\.entrance)
        }
    }
}
