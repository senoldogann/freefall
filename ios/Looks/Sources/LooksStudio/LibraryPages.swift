#if os(macOS)
import Looks
import SwiftUI

/// Pages of an invented iPhone library app for sample chat pictures.
/// Uses iOS system typography and colours rather than Freefall's look, because it is another app that Freefall reads.
public enum LibraryPages {
    public enum Kind: String, CaseIterable, Sendable {
        case list
        case membership

        public static func matching(_ picture: ChatPicture) -> Kind? {
            switch picture.name {
            case "Kütüphane, Listem", "Library, My list": .list
            case "Kütüphane, Üyelik", "Library, Membership": .membership
            default: nil
            }
        }
    }

    @MainActor
    @ViewBuilder
    public static func screen(_ kind: Kind) -> some View {
        switch kind {
        case .list: MyListView()
        case .membership: MembershipView()
        }
    }
}

private struct Palette {
    let isDark: Bool

    var groupedBackground: Color { isDark ? Color(red: 0, green: 0, blue: 0) : Color(red: 0.949, green: 0.949, blue: 0.969) }
    var surface: Color { isDark ? Color(red: 0.110, green: 0.110, blue: 0.118) : .white }
    var field: Color { isDark ? Color(red: 0.153, green: 0.153, blue: 0.165) : Color(red: 0.890, green: 0.890, blue: 0.910) }
    var separator: Color { isDark ? Color(red: 0.329, green: 0.329, blue: 0.345, opacity: 0.65) : Color(red: 0.235, green: 0.235, blue: 0.263, opacity: 0.18) }
    var label: Color { isDark ? .white : .black }
    var secondary: Color { isDark ? Color(red: 0.922, green: 0.922, blue: 0.961, opacity: 0.62) : Color(red: 0.235, green: 0.235, blue: 0.263, opacity: 0.62) }
    var tertiary: Color { isDark ? Color(red: 0.922, green: 0.922, blue: 0.961, opacity: 0.32) : Color(red: 0.235, green: 0.235, blue: 0.263, opacity: 0.30) }
    var tint: Color { isDark ? Color(red: 0.039, green: 0.518, blue: 1.0) : Color(red: 0.0, green: 0.478, blue: 1.0) }
    var greenText: Color { isDark ? Color(red: 0.196, green: 0.843, blue: 0.294) : Color(red: 0.106, green: 0.502, blue: 0.220) }
    var greenFill: Color { isDark ? Color(red: 0.188, green: 0.820, blue: 0.345, opacity: 0.20) : Color(red: 0.204, green: 0.780, blue: 0.349, opacity: 0.14) }
    var amberText: Color { isDark ? Color(red: 1.0, green: 0.624, blue: 0.039) : Color(red: 0.710, green: 0.353, blue: 0.0) }
    var amberFill: Color { isDark ? Color(red: 1.0, green: 0.624, blue: 0.039, opacity: 0.20) : Color(red: 1.0, green: 0.584, blue: 0.0, opacity: 0.14) }
    var tabBar: Color { isDark ? Color(red: 0.082, green: 0.082, blue: 0.090) : Color(red: 0.976, green: 0.976, blue: 0.984) }
}

private struct LibraryScaffold<Toolbar: View, Content: View>: View {
    let title: String
    let activeTab: LibraryPages.Kind
    @ViewBuilder let toolbar: (Palette) -> Toolbar
    @ViewBuilder let content: (Palette) -> Content
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        let palette = Palette(isDark: colorScheme == .dark)
        VStack(spacing: 0) {
            HStack(spacing: 16) {
                Spacer()
                toolbar(palette)
            }
            .frame(height: 36)
            .padding(.horizontal, 20)

            Text(title)
                .font(.system(size: 34, weight: .bold))
                .foregroundStyle(palette.label)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 20)
                .padding(.bottom, 10)

            content(palette)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)

            LibraryTabBar(active: activeTab, palette: palette)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(palette.groupedBackground, ignoresSafeAreaEdges: .all)
    }
}

private struct LibraryTabBar: View {
    let active: LibraryPages.Kind
    let palette: Palette

    var body: some View {
        HStack(spacing: 0) {
            tab(icon: "magnifyingglass", title: said("Katalog", "Catalog"), isSelected: false)
            tab(icon: active == .list ? "bookmark.fill" : "bookmark", title: said("Listem", "My list"), isSelected: active == .list)
            tab(icon: active == .membership ? "person.text.rectangle.fill" : "person.text.rectangle", title: said("Üyelik", "Membership"), isSelected: active == .membership)
        }
        .padding(.top, 8)
        .padding(.bottom, 4)
        .frame(maxWidth: .infinity)
        .background(alignment: .top) {
            palette.separator.frame(height: 0.5)
        }
        .background(palette.tabBar, ignoresSafeAreaEdges: .bottom)
    }

    private func tab(icon: String, title: String, isSelected: Bool) -> some View {
        VStack(spacing: 3) {
            Image(systemName: icon)
                .font(.system(size: 20, weight: isSelected ? .semibold : .regular))
                .frame(height: 24)
            Text(title)
                .font(.system(size: 10.5, weight: .medium))
                .lineLimit(1)
        }
        .foregroundStyle(isSelected ? palette.tint : palette.secondary)
        .frame(maxWidth: .infinity)
    }
}

// MARK: - My list

private struct MyListView: View {
    private struct Book: Identifiable {
        let id: Int
        let title: String
        let author: String
        let available: Bool
        let cover: Color
        let spine: Color
    }

    private var books: [Book] {
        [
            Book(id: 1, title: said("Kış Limanı", "The Winter Quay"), author: said("Selim Karahan", "Nora Halstead"), available: true, cover: Color(red: 0.13, green: 0.38, blue: 0.42), spine: Color(red: 0.08, green: 0.27, blue: 0.31)),
            Book(id: 2, title: said("Taş Köprü Notları", "Notes from Stonebridge"), author: said("Defne Koray", "Martin Kells"), available: true, cover: Color(red: 0.72, green: 0.31, blue: 0.22), spine: Color(red: 0.54, green: 0.21, blue: 0.14)),
            Book(id: 3, title: said("Uzun Kısa Dalga", "Shortwave at Dusk"), author: said("Kerem Baysal", "Clara Whitfield"), available: false, cover: Color(red: 0.22, green: 0.28, blue: 0.50), spine: Color(red: 0.15, green: 0.20, blue: 0.37)),
            Book(id: 4, title: said("Gölge Ölçümü", "Measuring the Shade"), author: said("Nihal Erdem", "David Bramwell"), available: true, cover: Color(red: 0.30, green: 0.44, blue: 0.28), spine: Color(red: 0.21, green: 0.33, blue: 0.19)),
            Book(id: 5, title: said("Buzlu Cam Arkası", "Behind Frosted Glass"), author: said("Tarık Özkan", "Maren Solvik"), available: true, cover: Color(red: 0.74, green: 0.50, blue: 0.15), spine: Color(red: 0.56, green: 0.36, blue: 0.09)),
            Book(id: 6, title: said("Eski İstasyonlar", "Quiet Branch Lines"), author: said("Ceren Soylu", "Owen Redfern"), available: false, cover: Color(red: 0.44, green: 0.24, blue: 0.37), spine: Color(red: 0.32, green: 0.16, blue: 0.26)),
            Book(id: 7, title: said("Kuzey Rüzgârı Atlası", "An Atlas of North Winds"), author: said("Barış Tuncer", "Claire Aldridge"), available: true, cover: Color(red: 0.23, green: 0.40, blue: 0.55), spine: Color(red: 0.16, green: 0.29, blue: 0.42)),
        ]
    }

    var body: some View {
        LibraryScaffold(title: said("Listem", "My list"), activeTab: .list) { palette in
            Image(systemName: "line.3.horizontal.decrease.circle")
                .font(.system(size: 20))
                .foregroundStyle(palette.tint)
            Image(systemName: "plus")
                .font(.system(size: 20, weight: .medium))
                .foregroundStyle(palette.tint)
        } content: { palette in
            VStack(spacing: 0) {
                HStack(spacing: 6) {
                    Image(systemName: "magnifyingglass")
                        .font(.system(size: 15, weight: .medium))
                        .foregroundStyle(palette.secondary)
                    Text(said("Listemde ara", "Search my list"))
                        .font(.system(size: 16))
                        .foregroundStyle(palette.secondary)
                    Spacer()
                }
                .padding(.horizontal, 10)
                .frame(height: 36)
                .background(palette.field, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                .padding(.horizontal, 16)

                HStack {
                    Text(said("OKUMA LİSTESİ", "READING LIST"))
                    Spacer()
                    Text(said("12’den 9’u rafta", "9 of 12 on shelf"))
                }
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(palette.secondary)
                .padding(.horizontal, 24)
                .padding(.top, 14)
                .padding(.bottom, 6)

                VStack(spacing: 0) {
                    let list = books
                    ForEach(Array(list.enumerated()), id: \.element.id) { index, book in
                        HStack(spacing: 12) {
                            BookCover(cover: book.cover, spine: book.spine, isDark: palette.isDark)
                            VStack(alignment: .leading, spacing: 3) {
                                Text(book.title)
                                    .font(.system(size: 16, weight: .semibold))
                                    .foregroundStyle(palette.label)
                                    .lineLimit(1)
                                Text(book.author)
                                    .font(.system(size: 14))
                                    .foregroundStyle(palette.secondary)
                                    .lineLimit(1)
                            }
                            Spacer(minLength: 6)
                            Text(book.available ? said("Rafta", "On shelf") : said("Sırada", "In line"))
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundStyle(book.available ? palette.greenText : palette.amberText)
                                .padding(.horizontal, 9)
                                .padding(.vertical, 4)
                                .background(book.available ? palette.greenFill : palette.amberFill, in: Capsule())
                                .fixedSize()
                        }
                        .padding(.horizontal, 14)
                        .padding(.vertical, 10)

                        if index < list.count - 1 {
                            palette.separator
                                .frame(height: 0.5)
                                .padding(.leading, 64)
                        }
                    }
                }
                .background(palette.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .padding(.horizontal, 16)

                Text(said("12 kayıtlı kitaptan 7’si gösteriliyor", "Showing 7 of 12 saved books"))
                    .font(.system(size: 12.5))
                    .foregroundStyle(palette.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 24)
                    .padding(.top, 10)
            }
        }
    }
}

private struct BookCover: View {
    let cover: Color
    let spine: Color
    let isDark: Bool

    var body: some View {
        ZStack(alignment: .leading) {
            RoundedRectangle(cornerRadius: 4.5, style: .continuous)
                .fill(LinearGradient(colors: [cover, spine], startPoint: .topLeading, endPoint: .bottomTrailing))
            Rectangle()
                .fill(spine.opacity(0.65))
                .frame(width: 5.5)
            Rectangle()
                .fill(.white.opacity(0.22))
                .frame(width: 0.75)
                .offset(x: 5.5)
            VStack(alignment: .leading, spacing: 3) {
                RoundedRectangle(cornerRadius: 1)
                    .fill(.white.opacity(0.75))
                    .frame(width: 19, height: 2.5)
                RoundedRectangle(cornerRadius: 1)
                    .fill(.white.opacity(0.45))
                    .frame(width: 13, height: 2)
                Spacer()
                RoundedRectangle(cornerRadius: 1)
                    .fill(.white.opacity(0.32))
                    .frame(width: 15, height: 1.5)
            }
            .padding(.leading, 10)
            .padding(.vertical, 9)
        }
        .frame(width: 38, height: 54)
        .clipShape(RoundedRectangle(cornerRadius: 4.5, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: 4.5, style: .continuous)
                .strokeBorder(isDark ? Color.white.opacity(0.16) : Color.black.opacity(0.12), lineWidth: 0.5)
        }
    }
}

// MARK: - Membership

private struct MembershipView: View {
    var body: some View {
        LibraryScaffold(title: said("Üyelik", "Membership"), activeTab: .membership) { palette in
            Image(systemName: "qrcode")
                .font(.system(size: 20))
                .foregroundStyle(palette.tint)
        } content: { palette in
            VStack(spacing: 0) {
                MembershipCard()
                    .padding(.horizontal, 16)

                HStack(spacing: 12) {
                    QuotaCard(
                        title: said("Ödünç", "On loan"),
                        icon: "book.closed",
                        count: 5,
                        limit: 8,
                        note: said("Gecikmiş yok", "None overdue"),
                        accent: palette.tint,
                        palette: palette
                    )
                    QuotaCard(
                        title: said("Sırada", "In line"),
                        icon: "clock",
                        count: 3,
                        limit: 10,
                        note: said("7 yer boş", "7 slots free"),
                        accent: palette.amberText,
                        palette: palette
                    )
                }
                .padding(.horizontal, 16)
                .padding(.top, 14)

                Text(said("HESAP", "ACCOUNT"))
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(palette.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 24)
                    .padding(.top, 20)
                    .padding(.bottom, 6)

                VStack(spacing: 0) {
                    accountRow(icon: "arrow.clockwise.circle.fill", iconColor: palette.tint, title: said("Üyeliği yenile", "Renew membership"), titleColor: palette.tint, value: nil, chevron: true, palette: palette)
                    divider(palette)
                    accountRow(icon: "building.columns", iconColor: palette.secondary, title: said("Teslim şubesi", "Pickup branch"), titleColor: palette.label, value: said("Merkez", "Central"), chevron: true, palette: palette)
                    divider(palette)
                    accountRow(icon: "clock.arrow.circlepath", iconColor: palette.secondary, title: said("Ödünç geçmişi", "Loan history"), titleColor: palette.label, value: "24", chevron: true, palette: palette)
                    divider(palette)
                    accountRow(icon: "bell", iconColor: palette.secondary, title: said("Bildirimler", "Notifications"), titleColor: palette.label, value: said("Açık", "On"), chevron: true, palette: palette)
                }
                .background(palette.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .padding(.horizontal, 16)

                Text(said("ÜCRETLER", "FEES"))
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(palette.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 24)
                    .padding(.top, 18)
                    .padding(.bottom, 6)

                VStack(spacing: 0) {
                    accountRow(icon: "creditcard", iconColor: palette.secondary, title: said("Bakiye", "Balance"), titleColor: palette.label, value: said("0,00 €", "€0.00"), chevron: false, palette: palette)
                }
                .background(palette.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .padding(.horizontal, 16)
            }
        }
    }

    private func divider(_ palette: Palette) -> some View {
        palette.separator
            .frame(height: 0.5)
            .padding(.leading, 48)
    }

    private func accountRow(icon: String, iconColor: Color, title: String, titleColor: Color, value: String?, chevron: Bool, palette: Palette) -> some View {
        HStack(spacing: 12) {
            Image(systemName: icon)
                .font(.system(size: 18))
                .foregroundStyle(iconColor)
                .frame(width: 24)
            Text(title)
                .font(.system(size: 16, weight: titleColor == palette.tint ? .medium : .regular))
                .foregroundStyle(titleColor)
                .lineLimit(1)
            Spacer(minLength: 8)
            if let value {
                Text(value)
                    .font(.system(size: 15))
                    .foregroundStyle(palette.secondary)
                    .lineLimit(1)
            }
            if chevron {
                Image(systemName: "chevron.right")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(palette.tertiary)
            }
        }
        .padding(.horizontal, 14)
        .frame(height: 46)
    }
}

private struct MembershipCard: View {
    private static let bars: [CGFloat] = [2, 1, 3, 1, 1, 2, 1, 3, 2, 1, 2, 1, 3, 1, 2, 1, 1, 3, 2, 1, 2, 3, 1, 1, 2, 1, 2, 1, 3, 1, 2]

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .center) {
                HStack(spacing: 7) {
                    Image(systemName: "books.vertical.fill")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(.white.opacity(0.85))
                    Text(said("Şehir Kütüphanesi", "City Library"))
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(.white)
                }
                Spacer()
                Text(said("Süresi doldu", "Expired"))
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(Color(red: 1.0, green: 0.84, blue: 0.82))
                    .padding(.horizontal, 9)
                    .padding(.vertical, 4)
                    .background(Color(red: 0.92, green: 0.26, blue: 0.22, opacity: 0.36), in: Capsule())
                    .overlay { Capsule().strokeBorder(Color(red: 1.0, green: 0.65, blue: 0.62, opacity: 0.45), lineWidth: 0.5) }
            }

            Text(verbatim: "4820 1937 0614")
                .font(.system(size: 22, weight: .semibold, design: .monospaced))
                .tracking(1.1)
                .foregroundStyle(.white)
                .padding(.top, 18)

            HStack(spacing: 2) {
                ForEach(Array(Self.bars.enumerated()), id: \.offset) { index, width in
                    Rectangle()
                        .fill(.white.opacity(index.isMultiple(of: 2) ? 0.82 : 0.24))
                        .frame(width: width, height: 18)
                }
            }
            .padding(.top, 8)

            HStack(alignment: .bottom) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(said("GEÇERLİLİK", "VALID UNTIL"))
                        .font(.system(size: 10.5, weight: .semibold))
                        .tracking(0.6)
                        .foregroundStyle(.white.opacity(0.62))
                    Text(said("31 Aralık 2026", "Dec 31, 2026"))
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(.white)
                }
                Spacer()
                VStack(alignment: .trailing, spacing: 2) {
                    Text(said("ŞUBE", "BRANCH"))
                        .font(.system(size: 10.5, weight: .semibold))
                        .tracking(0.6)
                        .foregroundStyle(.white.opacity(0.62))
                    Text(said("Merkez", "Central"))
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(.white)
                }
            }
            .padding(.top, 18)
        }
        .padding(18)
        .background(
            LinearGradient(
                colors: [Color(red: 0.125, green: 0.243, blue: 0.388), Color(red: 0.075, green: 0.145, blue: 0.243)],
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            ),
            in: RoundedRectangle(cornerRadius: 20, style: .continuous)
        )
        .overlay {
            RoundedRectangle(cornerRadius: 20, style: .continuous)
                .strokeBorder(.white.opacity(0.14), lineWidth: 0.75)
        }
    }
}

private struct QuotaCard: View {
    let title: String
    let icon: String
    let count: Int
    let limit: Int
    let note: String
    let accent: Color
    let palette: Palette

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(title)
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(palette.secondary)
                Spacer()
                Image(systemName: icon)
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(accent)
            }

            HStack(alignment: .firstTextBaseline, spacing: 2) {
                Text(verbatim: "\(count)")
                    .font(.system(size: 28, weight: .bold, design: .rounded))
                    .monospacedDigit()
                    .foregroundStyle(palette.label)
                Text(verbatim: "/ \(limit)")
                    .font(.system(size: 17, weight: .medium, design: .rounded))
                    .monospacedDigit()
                    .foregroundStyle(palette.secondary)
            }
            .padding(.top, 6)

            GeometryReader { proxy in
                ZStack(alignment: .leading) {
                    Capsule().fill(palette.field)
                    Capsule()
                        .fill(accent)
                        .frame(width: proxy.size.width * CGFloat(count) / CGFloat(max(limit, 1)))
                }
            }
            .frame(height: 5)
            .padding(.top, 8)

            Text(note)
                .font(.system(size: 12))
                .foregroundStyle(palette.secondary)
                .lineLimit(1)
                .padding(.top, 7)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(palette.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }
}
#endif
