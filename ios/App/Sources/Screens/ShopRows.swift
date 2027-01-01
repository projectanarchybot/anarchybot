// The lines and small parts of the store, shared by its page and by the page of a service.
import AnarchyShared
import SwiftUI

/// The name of a part of the page and, beside it, the way to all of it.
struct ShopHead: View {
    @Environment(\.pages) var pages
    let title: String
    var all: (() -> Void)?

    var body: some View {
        HStack {
            Title(title, size: Letters.s16).frame(maxWidth: .infinity, alignment: .leading)
            if let all {
                PillButton(text: pages.shop_seeAll, fill: .quiet, height: 44, action: all)
                    .accessibilityLabel(pages.shop_seeAllOf(title))
            }
        }
        .frame(minHeight: 36)
    }
}

/// One of a few in a row that rolls sideways, where they do not all fit.
struct Chips: View {
    let name: String
    let options: [(value: String, text: String)]
    let chosen: String
    let choose: (String) -> Void

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(options, id: \.value) { option in
                    let on = option.value == chosen
                    PillButton(text: option.text, fill: on ? .strong : .outline, height: 44) { choose(option.value) }
                        .accessibilityAddTraits(on ? .isSelected : [])
                        .accessibilityIdentifier("chip:\(option.value)")
                }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(name)
    }
}

/// A mark, a name over what it is for and, at the end, how it stands.
struct ShopLine<Lead: View, End: View>: View {
    let name: String
    let about: String
    var open: (() -> Void)?
    @ViewBuilder let lead: Lead
    @ViewBuilder let end: End

    var body: some View {
        if let open {
            Button(action: open) { line }.buttonStyle(.plain)
        } else {
            line
        }
    }

    private var line: some View {
        HStack(spacing: 12) {
            lead
            VStack(alignment: .leading, spacing: 0) {
                Text(name).letters(Letters.s15, .semibold).lineLimit(1)
                if !about.isEmpty { Note(about).lineLimit(2) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            end
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .frame(minHeight: 68)
        .boxed(radius: 20)
        .contentShape(RoundedRectangle(cornerRadius: 20))
    }
}

/// One line of a list of services, opening its page.
struct ServiceRow: View {
    @Environment(\.pages) var pages
    let service: ListedService
    let about: String
    let standing: ServiceStanding
    let open: () -> Void

    var body: some View {
        ShopLine(name: service.name, about: about, open: open) {
            ServiceMark(service: service)
        } end: {
            switch standing {
            case .linked: Tag(pages.shop_isLinked, ink: Tint.greenInk, art: Icons.check)
            case .unfinished: Tag(pages.shop_enter)
            case .ended: Tag(pages.shop_enter, ink: Tint.redInk)
            default: Icon(art: Icons.chevronRight, ink: Tint.muted, size: 18)
            }
        }
        .accessibilityIdentifier("service:\(service.key)")
    }
}

/// A short line with its drawing, said under what it is about.
struct Aside: View {
    let art: Art
    let text: String

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Icon(art: art, ink: Tint.muted, size: 17)
            Note(text).frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
