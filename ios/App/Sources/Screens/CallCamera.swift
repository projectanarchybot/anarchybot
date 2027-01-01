// What is being shown to the bot, small, with the button that stops it. The camera is on only while this is
// on the screen.
import AnarchyShared
import SwiftUI

struct ShowingCard: View {
    @Environment(\.words) var words
    @Environment(\.scenePhase) var phase
    let call: LiveCall
    let name: String
    @State var lens: Lens?

    var body: some View {
        Card(radius: 20) {
            HStack(spacing: 12) {
                Group {
                    if let lens { LensView(lens: lens) } else { Tint.field }
                }
                .frame(width: 112, height: 80)
                .clipShape(RoundedRectangle(cornerRadius: 12))
                .accessibilityElement()
                .accessibilityLabel(words.call_showingPreview)
                VStack(alignment: .leading, spacing: 0) {
                    Text(words.call_showingCamera).letters(Letters.s15, .semibold)
                    Note(words.call_seeing(name))
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                PillButton(text: words.call_stopShowing, fill: .strong, height: 44) { call.show(false) }
                    .accessibilityIdentifier("stopShowing")
            }
        }
        .onAppear {
            let call = call
            let made = Lens { jpeg in Task { @MainActor in call.picture(jpeg) } }
            // A telephone without a camera at the back, or one that cannot be used.
            made.start { call.show(false) }
            lens = made
        }
        .onDisappear {
            lens?.stop()
            call.show(false)
        }
        // Out of sight, it is off, and its button says so.
        .onChange(of: phase) { if phase == .background { call.show(false) } }
        .onChange(of: call.returned) { lens?.forget() }
    }
}
