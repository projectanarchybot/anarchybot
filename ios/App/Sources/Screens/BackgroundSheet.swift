// The background of the menu in the settings: its line, and the window where it is chosen, as
// web/src/scene/Chooser.svelte.
import AnarchyShared
import PhotosUI
import SwiftUI

private let tileHeight = 92.0
private let tileLeast = 140.0
private let tileGap = 12.0

/// What is chosen and the way to change it. Nothing until the server has said it.
struct BackgroundLine: View {
    @Environment(\.pages) var pages
    let graph: Graph
    @State var choosing = false

    var body: some View {
        if let background = graph.team.background {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Named(pages.settingsPage_groups["fundo"] ?? "")
                    Note(chosen(background))
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityElement(children: .combine)
                PillButton(text: pages.settingsPage_change, height: 44) { choosing = true }
                    .accessibilityLabel(pages.background_changeNamed)
                    .accessibilityIdentifier("fundo")
            }
            .sheet(isPresented: $choosing) {
                BackgroundSheet(graph: graph, choice: background)
            }
        }
    }

    private func chosen(_ background: Background) -> String {
        guard !background.plain else { return pages.background_none }
        let scene =
            background.daily ? pages.background_daily : pages.background_scenes[background.scene] ?? ""
        return "\(scene) · \(pages.background_ways[background.way] ?? "")"
    }
}

private struct BackgroundSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var size
    let graph: Graph
    /// What will be kept; the photo in it is the one that will be shown.
    @State var choice: Background
    /// A photo chosen now, not yet sent.
    @State private var fresh: PreparedPhoto?
    @State private var kept: UIImage?
    @State private var picked: PhotosPickerItem?
    @State private var picking = false
    @State private var preparing = false
    @State private var saving = false
    @State private var failure = ""
    @State private var wide = 0.0

    var body: some View {
        SheetBox {
            HStack {
                Title(pages.background_title, size: Letters.s18)
                    .frame(maxWidth: .infinity, alignment: .leading)
                IconButton(art: Icons.x, label: words.close, size: 44) { dismiss() }
            }
            Offline(graph: graph, retry: false)
            Named(pages.background_where)
            Segmented(
                name: pages.background_where,
                options: pages.background_ways.pairs.map { (value: $0.key, text: $0.value) }, chosen: choice.way
            ) { choice.way = $0 }
            Named(pages.background_scene)
            tiles
            photoButtons
            SwitchLine(label: pages.background_hour, on: $choice.hour, help: pages.background_hourHelp)
            SwitchLine(
                label: pages.background_daily,
                on: Binding(
                    get: { choice.daily },
                    set: {
                        choice.daily = $0
                        if $0 { choice.plain = false }
                    }), help: pages.background_dailyHelp)
            SwitchLine(label: pages.background_none, on: $choice.plain, help: pages.background_noneHelp)
        } foot: {
            VStack(alignment: .leading, spacing: 8) {
                Failure(text: failure)
                HStack(spacing: 8) {
                    PillButton(text: words.cancel, fill: .quiet, height: 52, wide: true) { dismiss() }
                    Submit(text: words.form_save) { save() }
                        .disabled(saving || preparing || unfinished || graph.team.link != .online)
                }
            }
        }
        .photosPicker(isPresented: $picking, selection: $picked, matching: .images)
        .onChange(of: picked) {
            guard let picked else { return }
            take(picked)
        }
        .task { kept = await graph.backgroundPhoto(graph.team.background?.photo?.taken) }
        .onDisappear {
            // What is on its way is still being read.
            if !saving { forget() }
        }
    }

    /// The scene of the photo, with no photo to show there.
    private var unfinished: Bool {
        !choice.plain && !choice.daily && choice.scene == "photo" && choice.photo == nil
    }

    private var tiles: some View {
        let beside = size.isAccessibilitySize ? 1 : max(1, Int((wide + tileGap) / (tileLeast + tileGap)))
        let width = max(0, (wide - tileGap * Double(beside - 1)) / Double(beside))
        return LazyVGrid(
            columns: Array(repeating: GridItem(.flexible(), spacing: tileGap), count: beside), spacing: tileGap
        ) {
            ForEach(sceneLooks.pairs.map(\.key), id: \.self) { scene in
                SceneTile(graph: graph, choice: choice, scene: scene, width: width, photo: fresh?.image ?? kept) {
                    choice.scene = scene
                    choice.daily = false
                    choice.plain = false
                    if scene == "photo" && choice.photo == nil { picking = true }
                }
            }
        }
        .onGeometryChange(for: Double.self) {
            $0.size.width
        } action: {
            wide = $0
        }
    }

    @ViewBuilder
    private var photoButtons: some View {
        if preparing {
            Note(pages.background_preparing)
                .onAppear { AccessibilityNotification.Announcement(pages.background_preparing).post() }
        } else if choice.scene == "photo" || choice.photo != nil {
            Flow {
                PillButton(
                    text: choice.photo == nil ? pages.background_choosePhoto : pages.background_changePhoto,
                    height: 44
                ) { picking = true }
                if choice.photo != nil {
                    PillButton(text: pages.background_removePhoto, fill: .quiet, height: 44) {
                        forget()
                        fresh = nil
                        kept = nil
                        choice.photo = nil
                        if choice.scene == "photo" { choice.scene = SceneStart.scene }
                    }
                }
            }
        }
    }

    /// The file of a photo not sent lasts only as long as it may be.
    private func forget() {
        if let fresh { try? FileManager.default.removeItem(at: fresh.file) }
    }

    private func take(_ item: PhotosPickerItem) {
        preparing = true
        failure = ""
        Task {
            let data = try? await item.loadTransferable(type: Data.self)
            var made: PreparedPhoto?
            if let data { made = await PreparedPhoto.make(data) }
            picked = nil
            preparing = false
            guard let made else {
                failure = pages.background_photoFailed
                return
            }
            forget()
            fresh = made
            // A time of its own, below zero: not one the server gives, and its picture is drawn anew.
            choice.photo = KeptPhoto(color: made.color, taken: -now())
            choice.scene = "photo"
            choice.daily = false
            choice.plain = false
        }
    }

    private func save() {
        guard let session = graph.session else { return }
        let chosen = choice
        let sent = fresh
        let removes = chosen.photo == nil && graph.team.background?.photo != nil
        saving = true
        failure = ""
        Task {
            var done = true
            if let sent {
                done = await session.keepBackground(sent.file, color: sent.color)
            } else if removes {
                done = await session.removeBackgroundPhoto() == nil
            }
            if done { done = await session.setBackground(chosen) == nil }
            saving = false
            if done {
                dismiss()
            } else {
                failure = pages.background_saveFailed
            }
        }
    }
}

/// A scene as it will look, to be chosen.
private struct SceneTile: View {
    @Environment(\.pages) private var pages
    @Environment(\.colorScheme) private var scheme
    let graph: Graph
    let choice: Background
    let scene: String
    let width: Double
    let photo: UIImage?
    let pick: () -> Void

    var body: some View {
        let on = !choice.plain && !choice.daily && choice.scene == scene
        var shown = choice
        shown.scene = scene
        shown.daily = false
        shown.plain = false
        let backdrop = Backdrop(shown, dark: scheme == .dark)
        let name = pages.background_scenes[scene] ?? ""
        let corners = RoundedRectangle(cornerRadius: 18)
        return Button(action: pick) {
            VStack(alignment: .leading, spacing: 6) {
                Group {
                    if let backdrop {
                        SceneView(
                            backdrop: backdrop, frame: "tile", width: width, height: tileHeight, team: graph.team,
                            photo: scene == "photo" ? photo : nil)
                    } else {
                        Tint.field.frame(height: tileHeight)
                    }
                }
                .clipShape(corners)
                .overlay { if on { corners.strokeBorder(Tint.blue, lineWidth: 3) } }
                .overlay(alignment: .topTrailing) {
                    if on {
                        Icon(art: Icons.check, ink: .white, size: 14)
                            .frame(width: 24, height: 24)
                            .background(Tint.blue, in: Circle())
                            .padding(8)
                    }
                }
                Text(name).letters(Letters.s13, on ? .semibold : .regular)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}
