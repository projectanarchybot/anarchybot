// Answers as the web shows them. The blocks are cut by the shared package and what is inside a line is read
// by the system; a link opens in the browser and nowhere else.
import AnarchyShared
import SwiftUI
import UIKit

private func line(_ text: String) -> AttributedString {
    let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
    var read = (try? AttributedString(markdown: text, options: options)) ?? AttributedString(text)
    for run in read.runs where run.link != nil {
        read[run.range].foregroundColor = Tint.blueInk
        read[run.range].underlineStyle = Text.LineStyle.single
    }
    return read
}

struct MarkdownView: View {
    let text: String

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(blocks(of: text).enumerated()), id: \.offset) { _, block in
                view(of: block)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        // Only addresses of the web are followed, whatever an answer says.
        .environment(
            \.openURL,
            OpenURLAction { url in
                url.scheme == "http" || url.scheme == "https" ? .systemAction : .discarded
            })
    }

    @ViewBuilder
    private func view(of block: Block) -> some View {
        switch block {
        case .paragraph(let text): said(text)
        case .heading(let text): said(text, .semibold).accessibilityAddTraits(.isHeader)
        case .item(let mark, let text):
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(mark).letters(Letters.s16).foregroundStyle(Tint.muted).frame(minWidth: 14, alignment: .leading)
                said(text)
            }
        case .quote(let text):
            Text(line(text)).letters(Letters.s16).foregroundStyle(Tint.muted).padding(.leading, 12)
        case .code(let text): CodeBlock(text: text)
        }
    }

    private func said(_ text: String, _ weight: Weight = .regular) -> some View {
        Text(line(text)).letters(Letters.s16, weight).textSelection(.enabled)
    }
}

private struct CodeBlock: View {
    @Environment(\.words) private var words
    let text: String

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            ScrollView(.horizontal) {
                Text(text).letters(Letters.s13, mono: true).textSelection(.enabled).padding(14)
            }
            IconButton(art: Icons.copy, label: words.copy, drawn: 16) { UIPasteboard.general.string = text }
        }
        .background(Tint.field, in: RoundedRectangle(cornerRadius: 14))
    }
}
