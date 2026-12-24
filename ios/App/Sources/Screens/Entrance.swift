// Coming in: the address and the six digits, or the drawing of "Entrar em outro aparelho".
import AVFoundation
import AnarchyShared
import SwiftUI

private let digits = 6

struct Entrance: View {
    @Environment(\.words) private var words
    let graph: Graph
    let expired: Bool
    @State private var written = ""
    @State private var code = ""
    @State private var wrong = ""
    @State private var busy = false
    @State private var scanning = false
    /// An address whose certificate the person has yet to compare, and its print.
    @State private var unknown: (place: Place, pairing: Bool, print: String)?
    @State private var trusted: String?

    var body: some View {
        if scanning {
            Scan { read in
                scanning = false
                guard let read else { return }
                written = read.components(separatedBy: "/enter?")[0]
                go(read)
            }
        } else {
            GeometryReader { room in
                ScrollView {
                    card
                        .padding(20)
                        .frame(maxWidth: .infinity, minHeight: room.size.height)
                }
                .scrollDismissesKeyboard(.interactively)
            }
            .onAppear {
                if written.isEmpty { written = graph.session?.server.origin ?? "" }
            }
        }
    }

    private var card: some View {
        VStack(alignment: .leading, spacing: 16) {
            Mark()
            if let asked = unknown {
                Title(words.app_printTitle)
                Text(words.app_printText).letters().foregroundStyle(Tint.muted)
                Text(asked.print).letters(Letters.s16, mono: true)
                PillButton(text: words.app_printSame, fill: .strong, height: 52, wide: true) {
                    trusted = asked.print
                    unknown = nil
                    knock(asked.place, pairing: asked.pairing)
                }
                PillButton(text: words.cancel, height: 52, wide: true) { unknown = nil }
            } else {
                form
            }
        }
        .padding(24)
        .background(Tint.panel, in: RoundedRectangle(cornerRadius: 32))
        .shadow(color: .black.opacity(0.08), radius: 2, y: 1)
    }

    @ViewBuilder
    private var form: some View {
        Title(words.enter_title)
        Text(expired ? words.enter_again : words.enter_ask).letters().foregroundStyle(Tint.muted)
        Text(words.app_address).letters(Letters.s13).foregroundStyle(Tint.muted)
        PillField(hint: words.app_addressHint, text: $written)
            .keyboardType(.URL)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .accessibilityIdentifier("address")
        CodeBoxes(code: $code)
        Failure(text: wrong)
        PillButton(text: words.enter_button, fill: .strong, height: 52, wide: true) { go(written) }
            .disabled(busy || written.allSatisfy(\.isWhitespace) || code.count != digits)
            .accessibilityIdentifier("enter")
        if AVCaptureDevice.default(for: .video) != nil {
            PillButton(text: words.app_scan, height: 52, wide: true) { scan() }.disabled(busy)
        }
    }

    private func go(_ text: String) {
        switch address(of: text) {
        case .bad: wrong = words.app_badAddress
        case .open: wrong = words.app_openAddress
        case .good(let place): knock(place, pairing: isPairing(place.path))
        }
    }

    private func knock(_ place: Place, pairing: Bool) {
        busy = true
        wrong = ""
        let door = Door(device: Graph.device, print: trusted)
        let code = code
        Task {
            let entry = if pairing { await door.follow(place) } else { await door.enter(place, code: code) }
            switch entry {
            case .entered(let server): await graph.enter(server)
            case .wrong:
                wrong = words.enter_wrong
                self.code = ""
            case .locked(let seconds): wrong = words.enter_tooMany(seconds)
            case .unreachable: wrong = words.enter_unreachable
            case .unknown(let print): unknown = (place, pairing, print)
            }
            busy = false
        }
    }

    private func scan() {
        Task {
            if await AVCaptureDevice.requestAccess(for: .video) {
                scanning = true
            } else {
                wrong = words.app_noCamera
            }
        }
    }
}

/// One field drawn as six boxes, so that the keyboard and VoiceOver see one thing.
private struct CodeBoxes: View {
    @Environment(\.words) private var words
    @Binding var code: String
    @FocusState private var writing: Bool

    var body: some View {
        let typed = Array(code)
        ZStack {
            HStack(spacing: 6) {
                ForEach(0..<digits, id: \.self) { at in
                    Text(at < typed.count ? String(typed[at]) : "")
                        .letters(Letters.s22, .semibold)
                        .frame(maxWidth: .infinity, minHeight: 60)
                        .boxed(
                            radius: 16, fill: Tint.field, edge: at == typed.count && writing ? Tint.blue : Tint.outline)
                }
            }
            .accessibilityHidden(true)
            // What is typed goes to a field nobody sees, over the boxes.
            TextField("", text: $code)
                .keyboardType(.numberPad)
                .textContentType(.oneTimeCode)
                .focused($writing)
                .foregroundStyle(.clear)
                .tint(.clear)
                .frame(minHeight: 60)
                .accessibilityLabel(words.enter_code)
                .accessibilityIdentifier("code")
        }
        .onChange(of: code) {
            let kept = String(code.filter(\.isNumber).prefix(digits))
            if kept != code { code = kept }
        }
    }
}
