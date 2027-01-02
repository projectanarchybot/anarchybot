// What a person writes about themselves: photo or colour, name, and what the bots call them
// (web/src/settings/YouDialog.svelte). The photo is cut to its middle square here, and small.
import AnarchyShared
import PhotosUI
import SwiftUI

/// The side and the weight of the photo of a person, as the server takes it.
private let faceSide = 256.0
private let faceMost = 64 * 1024
private let faceQualities: [CGFloat] = [0.85, 0.7, 0.5, 0.3]
private let faceColors = ["pink", "blue", "violet", "green", "orange", "red"]
private let nameMost = 40

/// The middle square of a photo, drawn again so that nothing of where it was taken goes along.
private func faceOf(_ data: Data) -> Data? {
    guard let image = UIImage(data: data), image.size.width > 0, image.size.height > 0 else { return nil }
    let format = UIGraphicsImageRendererFormat()
    format.scale = 1
    format.opaque = true
    let renderer = UIGraphicsImageRenderer(size: CGSize(width: faceSide, height: faceSide), format: format)
    let scale = faceSide / min(image.size.width, image.size.height)
    let size = CGSize(width: image.size.width * scale, height: image.size.height * scale)
    let square = renderer.image { _ in
        image.draw(
            in: CGRect(
                x: (faceSide - size.width) / 2, y: (faceSide - size.height) / 2, width: size.width,
                height: size.height))
    }
    for quality in faceQualities {
        if let small = square.jpegData(compressionQuality: quality), small.count <= faceMost { return small }
    }
    return nil
}

struct YouSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    @State var name = ""
    @State var callsMe = ""
    @State var color: String?
    @State var tellsReading = true
    @State var photo: Data?
    @State var dropped = false
    @State var picking = false
    @State var picked: PhotosPickerItem?
    @State var unreadable = false

    private var face: PersonFace? { graph.team.workspace?.faces.first { $0.id == graph.team.me } }
    private var named: String { name.trimmingCharacters(in: .whitespaces) }
    /// Who has a name keeps one.
    private var nameless: Bool { named.isEmpty && face?.name.isEmpty == false }

    var body: some View {
        AskingForm(
            graph: graph, title: pages.youCard_title, submit: words.form_save, ready: !nameless, kept: keptNothing,
            commands: asked
        ) { _ in
            preview
            let had = face?.photo != nil && !dropped || photo != nil
            PillButton(text: had ? pages.youCard_changePhoto : pages.youCard_putPhoto, wide: true) { picking = true }
                .accessibilityIdentifier("putPhoto")
            if unreadable { Failure(text: pages.youCard_photoFailed) }
            if had {
                PillButton(text: pages.youCard_dropPhoto, fill: .quiet, wide: true) {
                    dropped = face?.photo != nil
                    photo = nil
                }
            } else {
                FieldLabel(pages.youCard_color)
                colors
            }
            FieldLabel(pages.youCard_name)
            PillField(hint: pages.youCard_name, text: $name).accessibilityIdentifier("yourName")
            if nameless { Failure(text: pages.youCard_nameNeeded) }
            FieldLabel(pages.youCard_callsMe)
            PillField(hint: pages.youCard_callsMe, text: $callsMe).accessibilityIdentifier("callsMe")
            Note(pages.youCard_callsMeHelp)
            SwitchLine(label: pages.youCard_tellReading, on: $tellsReading, help: pages.youCard_tellReadingHelp)
        }
        .photosPicker(isPresented: $picking, selection: $picked, matching: .images)
        .task(id: picked) { await take() }
        .onAppear {
            name = face?.name ?? ""
            color = face?.color
            let mode = graph.team.workspace?.modes.first { $0.personId == graph.team.me }
            callsMe = mode?.callsMe ?? ""
            tellsReading = mode?.hidesReading != true
        }
    }

    /// The workspace says it by itself.
    private func keptNothing() {}

    private var preview: some View {
        Group {
            if let photo, let image = UIImage(data: photo) {
                Image(uiImage: image).resizable().frame(width: 104, height: 104).clipShape(Circle())
            } else {
                Initial(name: named.isEmpty ? face?.name ?? "" : named, size: 104, fill: tone(color ?? "pink"))
            }
        }
        .frame(maxWidth: .infinity)
        .accessibilityHidden(true)
    }

    private var colors: some View {
        Flow(spacing: 4) {
            ForEach(faceColors, id: \.self) { one in
                let on = (color ?? "pink") == one
                Button {
                    color = one
                } label: {
                    Circle().fill(tone(one)).frame(width: 32, height: 32)
                        .overlay { if on { Icon(art: Icons.check, ink: .white, size: 16) } }
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(pages.youCard_colors[one] ?? one)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
    }

    private func take() async {
        guard let picked else { return }
        let data = try? await picked.loadTransferable(type: Data.self)
        let made = data.flatMap(faceOf)
        unreadable = made == nil
        if let made {
            photo = made
            dropped = false
        }
    }

    private func asked() -> [Command] {
        [
            .setMe(
                NewMe(
                    name: String(named.prefix(nameMost)),
                    callsMe: String(callsMe.trimmingCharacters(in: .whitespaces).prefix(nameMost)), color: color,
                    photo: photo, dropPhoto: dropped, hidesReading: !tellsReading))
        ]
    }
}
