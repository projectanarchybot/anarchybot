// The bot of the week over a garden of bots, as the Android app draws it: one for each week, the same for
// everybody.
import AnarchyShared
import SwiftUI

private let tall = 168.0
private let pictureHeight = 196.0
private let steps = 70

/// A hill of the garden: a wave across a picture 196 tall.
private struct Hill {
    let base: Double
    let height: Double
    let turns: Double
    let phase: Double
    let fill: UInt32

    func path(_ size: CGSize) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: 0, y: size.height))
        for step in 0...steps {
            let wave = base + sin(Double(step) / Double(steps) * .pi * 2 * turns + phase) * height
            path.addLine(
                to: CGPoint(x: Double(step) * size.width / Double(steps), y: wave * size.height / pictureHeight))
        }
        path.addLine(to: CGPoint(x: size.width, y: size.height))
        path.closeSubpath()
        return path
    }
}

private let back = [
    Hill(base: 129.3, height: 10.35, turns: 1.1, phase: 0.6, fill: 0x5db783),
    Hill(base: 150, height: 8.05, turns: 1.4, phase: 2.4, fill: 0x238a5b),
]
private let front = Hill(base: 173, height: 4.6, turns: 2, phase: 1, fill: 0x2a1e46)

/// The flowers are bots on stems: where each stands, how tall its stem is and how big it is.
private struct Flower: Identifiable {
    let shape: String
    let color: String
    let at: Double
    let foot: Double
    let stem: Double
    let size: Double

    var id: String { shape }
}

private let flowers = [
    Flower(shape: "arch", color: "orange", at: 0.12, foot: 27.6, stem: 39, size: 34.5),
    Flower(shape: "shield", color: "pink", at: 0.33, foot: 25.3, stem: 27.6, size: 28.75),
    Flower(shape: "burst", color: "yellow", at: 0.55, foot: 25.3, stem: 46, size: 38),
    Flower(shape: "clover", color: "blue", at: 0.76, foot: 25.3, stem: 27.6, size: 31),
    Flower(shape: "petals", color: "violet", at: 0.93, foot: 27.6, stem: 41.4, size: 33.4),
]

struct Highlight: View {
    @Environment(\.pages) var pages
    @Environment(\.colorScheme) var scheme
    let bot: ReadyBot
    let owned: Bool
    let participates: Bool
    let see: () -> Void

    var body: some View {
        let title = pages.ready_cards_title[bot.key] ?? ""
        VStack(alignment: .leading, spacing: 4) {
            Text(title).letters(Letters.s20, .semibold)
            Text(pages.ready_cards_detail[bot.key] ?? "").letters()
            if owned {
                Tag(pages.ready_owned, ink: Tint.greenInk)
            } else if participates {
                PillButton(text: pages.shop_see, fill: .light, height: 44, action: see)
                    .accessibilityLabel("\(pages.shop_see): \(title)")
            }
        }
        .foregroundStyle(.white)
        .padding(.horizontal, 20)
        .padding(.vertical, 16)
        .frame(maxWidth: 260, minHeight: tall, alignment: .leading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(garden)
        .clipShape(RoundedRectangle(cornerRadius: 24))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(pages.shop_highlight)
    }

    private var garden: some View {
        GeometryReader { area in
            let dark = scheme == .dark
            let sky =
                dark ? [Color(hex: 0x16233f), Color(hex: 0x2c4a55)] : [Color(hex: 0xcfe8ff), Color(hex: 0xfdf3dc)]
            ZStack(alignment: .bottomLeading) {
                LinearGradient(colors: sky, startPoint: .top, endPoint: .bottom)
                Canvas { context, size in
                    let sun = CGRect(x: size.width * 0.78 - 24, y: 52, width: 48, height: 48)
                    context.fill(Path(ellipseIn: sun), with: .color(Color(hex: dark ? 0xf3f0e2 : 0xffc94d)))
                    for hill in back { context.fill(hill.path(size), with: .color(Color(hex: hill.fill))) }
                }
                ForEach(flowers) { flower in
                    VStack(spacing: -flower.size * 0.45) {
                        BotFace(shape: flower.shape, tone: tone(flower.color), size: flower.size, state: .resting)
                            .zIndex(1)
                        RoundedRectangle(cornerRadius: 2)
                            .fill(Color(hex: 0x0e5a3a))
                            .frame(width: flower.size * 0.08, height: flower.stem)
                    }
                    .offset(x: area.size.width * flower.at - flower.size / 2, y: -flower.foot)
                }
                Canvas { context, size in
                    context.fill(front.path(size), with: .color(Color(hex: front.fill)))
                }
                // The words are read over the dark side of the picture.
                shade
            }
        }
        .accessibilityHidden(true)
    }

    private var shade: some View {
        let ink = Color(hex: 0x0e2a22)
        let stops = [(0.0, 0.95), (0.3, 0.88), (0.5, 0.6), (0.66, 0.25), (0.82, 0.0)]
        return LinearGradient(
            stops: stops.map { Gradient.Stop(color: ink.opacity($0.1), location: $0.0) }, startPoint: .leading,
            endPoint: .trailing)
    }
}
