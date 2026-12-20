import SwiftUI
import OpenSimeShared

enum Sime {
    private static func adaptive(_ light: Int, _ dark: Int) -> Color {
        Color(uiColor: UIColor { traits in
            let rgb = traits.userInterfaceStyle == .dark ? dark : light
            return UIColor(red: CGFloat(rgb >> 16) / 255, green: CGFloat((rgb >> 8) & 255) / 255,
                           blue: CGFloat(rgb & 255) / 255, alpha: 1)
        })
    }

    static let canvas = adaptive(0xF4F5FB, 0x0C0D12)
    static let surface = adaptive(0xFFFFFF, 0x1C1D25)
    static let accent = adaptive(0x364EA9, 0xB7C6FF)
    static let tint = adaptive(0xDFE6FF, 0x293662)
    static let ink = adaptive(0x13265D, 0xEDF0FF)
    static let muted = adaptive(0x52586B, 0xBBC0CF)
    static let forest = adaptive(0x126448, 0x83E2BA)
    static let ochre = adaptive(0x884114, 0xFFBB8E)
    static let rose = adaptive(0x9A3144, 0xFFABB9)
    // Badge fill, lettering and shape follow the same grade bands as Android.
    static func grade(_ band: GradeBand) -> (fill: Color, text: Color, radius: CGFloat) {
        switch band.name {
        case "TOP": return (adaptive(0xB4F1C3, 0x8FD9A5), adaptive(0x002110, 0x00391A), 40)
        case "GOOD": return (adaptive(0x1B6B3A, 0x00522A), adaptive(0xFFFFFF, 0xAEF2C0), 14)
        case "OK": return (adaptive(0xFFD990, 0xFFB95F), adaptive(0x502900, 0x482900), 11)
        case "LOW": return (adaptive(0xBA1A1A, 0xFF9690), adaptive(0xFFFFFF, 0x520009), 8)
        default: return (canvas, muted, 12)
        }
    }

    static let radius: CGFloat = 22
    static let gap: CGFloat = 12
    static let inset: CGFloat = 16
}

private struct Panel: ViewModifier {
    var color: Color
    @AppStorage("contrast") private var contrast = false
    @Environment(\.colorSchemeContrast) private var systemContrast

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: Sime.radius, style: .continuous)
        content.frame(maxWidth: .infinity, alignment: .leading)
            .padding(Sime.inset)
            .background(color, in: shape)
            .overlay {
                if contrast || systemContrast == .increased { shape.stroke(Color.primary, lineWidth: 2) }
            }
            .contentShape(shape)
    }
}

extension View {
    func panel(_ color: Color = Sime.surface) -> some View { modifier(Panel(color: color)) }

    func pageButton() -> some View {
        self.font(.headline).frame(maxWidth: .infinity, minHeight: 54)
            .foregroundStyle(Sime.canvas).background(Sime.accent, in: Capsule())
            .contentShape(Capsule())
    }
}

struct Monogram: View {
    let name: String

    var body: some View {
        let initials = name.split(separator: " ").prefix(2).compactMap(\.first)
        Text(String(initials).uppercased()).font(.headline.weight(.bold))
            .foregroundStyle(Sime.ink).frame(width: 42, height: 42)
            .background(Sime.tint, in: Circle())
    }
}

struct GradeToken: View {
    let mark: GradeBadge
    let s: AppStrings
    var prominent = false

    var body: some View {
        let style = Sime.grade(mark.band)
        let shape = RoundedRectangle(cornerRadius: style.radius, style: .continuous)
        HStack(spacing: 4) {
            if mark.thesis { Text(s.thesisBadge).font(.caption.bold()) }
            Text(mark.value).font((prominent ? Font.title2 : .body).bold().monospacedDigit())
        }
        .padding(.horizontal, 8).frame(minWidth: prominent ? 46 : 34, minHeight: prominent ? 46 : 34)
        .foregroundStyle(style.text)
        .background(style.fill, in: shape)
        .overlay {
            if mark.thesis { shape.strokeBorder(style.text, lineWidth: 1.5) }
        }
        .accessibilityElement(children: .combine)
    }
}

struct EmptyPanel: View {
    let symbol: String
    let title: String
    var message: String?

    var body: some View {
        VStack(spacing: 8) {
            Image(systemName: symbol).font(.largeTitle).foregroundStyle(Sime.accent).accessibilityHidden(true)
            Text(title).font(.headline)
            if let message { Text(message).font(.subheadline).foregroundStyle(Sime.muted) }
        }
        .multilineTextAlignment(.center).frame(maxWidth: .infinity).padding(.vertical, 24).panel()
    }
}

struct GradeLine: View {
    let row: PreviewRow
    let s: AppStrings

    var body: some View {
        HStack(spacing: 12) {
            if let mark = row.badges.first { GradeToken(mark: mark, s: s, prominent: true) }
            VStack(alignment: .leading, spacing: 4) {
                Text(row.title).font(.headline)
                if let caption = row.caption { Text(caption).font(.subheadline).foregroundStyle(Sime.muted) }
            }
            Spacer(minLength: 0)
            if row.opensSubject { Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(Sime.muted) }
        }
        .frame(minHeight: 48).contentShape(Rectangle()).accessibilityElement(children: .combine)
    }
}

// Keep long grade histories and wide thesis labels visible at every text size.
struct MarkFlow: Layout {
    private func arrange(_ width: CGFloat, _ views: Subviews) -> ([CGPoint], CGFloat) {
        var points: [CGPoint] = []
        var x: CGFloat = 0
        var y: CGFloat = 0
        var height: CGFloat = 0
        for view in views {
            let size = view.sizeThatFits(.unspecified)
            if x > 0 && x + size.width > width {
                x = 0
                y += height + 6
                height = 0
            }
            points.append(CGPoint(x: x, y: y))
            x += size.width + 6
            height = max(height, size.height)
        }
        return (points, y + height)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions().width
        return CGSize(width: width, height: arrange(width, subviews).1)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (view, point) in zip(subviews, arrange(bounds.width, subviews).0) {
            view.place(at: CGPoint(x: bounds.minX + point.x, y: bounds.minY + point.y), proposal: .unspecified)
        }
    }
}
