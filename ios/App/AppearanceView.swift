import Looks
import SwiftUI

/// The page "Görünüm" with what only the app can do: keep the choice, and change the icon on the home screen.
struct AppearanceView: View {
    @AppStorage(Taste.lookKey) private var look = Look.altimeter.id
    @AppStorage(Taste.familyKey) private var family: Family?
    @AppStorage(Taste.sizeKey) private var size = TextSize.system
    @State private var icon = Self.iconInUse
    @State private var problem: String?

    var body: some View {
        AppearancePage(taste: taste, icon: UIApplication.shared.supportsAlternateIcons ? IconChoice(current: icon, change: use) : nil)
            .navigationTitle("Görünüm")
            .toolbarTitleDisplayMode(.inline)
            .alert("Simge değişmedi", isPresented: .constant(problem != nil), presenting: problem) { _ in
                Button("Tamam") { problem = nil }
            } message: { Text($0) }
    }

    private var taste: Binding<Taste> {
        Binding {
            Taste(look: look, family: family, size: size)
        } set: { new in
            let changed = look != new.look
            look = new.look
            family = new.family
            size = new.size
            if changed { use(Look.named(new.look)) }
        }
    }

    /// Changes the home screen icon with the look. iOS may ask once; a refusal leaves the look as it is.
    private func use(_ new: Look) {
        guard UIApplication.shared.supportsAlternateIcons else { return }
        guard UIApplication.shared.alternateIconName != new.iconName else { return }
        Task {
            do {
                try await UIApplication.shared.setAlternateIconName(new.iconName)
            } catch {
                problem = error.localizedDescription
            }
            icon = Self.iconInUse
        }
    }

    private static var iconInUse: Look.ID {
        let name = UIApplication.shared.alternateIconName
        return Look.all.first { $0.iconName == name }?.id ?? Look.altimeter.id
    }
}
