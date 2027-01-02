import SwiftUI

/// Stands at the foot of the list in the place of `ChatsBar` while he marks chats.
struct ChosenChatsBar: View {
    let count: Int
    /// Something is under way in one of them, and ends with it.
    let endsWork: Bool
    let delete: () -> Void
    @State private var isAsking = false

    var body: some View {
        Button(role: .destructive) { isAsking = true } label: {
            HStack(spacing: 8) {
                Sign(.trash).font(.system(size: 17, weight: .semibold))
                Text(count == 0 ? localized("Sil") : localized("\(count) sohbeti sil")).chat(.rowTitleActive).contentTransition(.numericText())
            }
            .foregroundStyle(count == 0 ? AnyShapeStyle(.soft) : AnyShapeStyle(.danger))
            .padding(.horizontal, 20)
            .frame(maxWidth: .infinity, minHeight: 62)
            .contentShape(.capsule)
            .surface(.card, in: .capsule)
        }
        .buttonStyle(.plain)
        .disabled(count == 0)
        // what is deleted is gone from the phone
        .confirmationDialog(localized("\(count) sohbet silinsin mi?"), isPresented: $isAsking, titleVisibility: .visible) {
            Button(localized("Sil"), role: .destructive, action: delete)
        } message: {
            Text(endsWork ? localized("Süren işler de durur. Yazılanlar ve resimler telefondan silinir.") : localized("Yazılanlar ve resimler telefondan silinir."))
        }
        .padding(.horizontal, 20)
        .padding(.top, 16)
        .padding(.bottom, 6)
        .background(alignment: .bottom) {
            ChatGround()
                .mask { LinearGradient(colors: [.clear, Shade(0x000000, opacity: 0.92).color, Shade(0x000000, opacity: 1).color], startPoint: .top, endPoint: .bottom) }
                .ignoresSafeArea(edges: .bottom)
                .allowsHitTesting(false)
        }
    }
}
