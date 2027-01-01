// Coming in, which is through the account: the e-mail and the password, the wait for the person to say it is
// them, and the computers when there is more than one to open. Nothing of an address is asked.
import AnarchyShared
import SwiftUI

struct Entrance: View {
    @Environment(\.words) var words
    let graph: Graph
    /// The server no longer knows this device, so the account of before is let go of.
    let expired: Bool

    var body: some View {
        let signing = graph.signingIn
        // One view whatever the step, so that what follows is done once, as the screen comes.
        ZStack {
            switch signing.step {
            case .form(let email, let problem, let busy):
                SignIn(graph: graph, expired: expired, email: email, problem: problem, busy: busy)
            case .looking:
                Sheeted {}
            case .choose(let computers, let opening, let problem):
                Servers(computers: computers, opening: opening, problem: problem) { signing.choose($0) }
            case .waiting(let computer, let email, let byMail):
                Waiting(computer: computer, email: email, byMail: byMail) { signing.cancel() }
            }
        }
        .task {
            if expired { signing.expired() } else { signing.resume() }
        }
    }
}

/// The mark and the name on top, as every screen of the account.
private struct Sheeted<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                HStack(spacing: 10) {
                    Mark(size: 36)
                    Text("anarchy").letters(Letters.s18, .semibold)
                }
                .padding(.top, 20)
                .padding(.bottom, 10)
                content
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(20)
        }
        .scrollDismissesKeyboard(.interactively)
    }
}

/// Why it was not done, in the words of the screen.
@MainActor
private func said(_ problem: Problem?, _ words: any Words, _ pages: any PageWords) -> String {
    switch problem {
    case nil: ""
    case .refused: pages.door_refused_ask
    case .over: words.app_account_over
    case .failed(let why, let wait):
        switch why {
        case .wrong: words.app_account_wrong
        case .unverified: words.app_account_unverified
        case .tooMany: words.enter_tooMany(wait)
        case .signedOut: words.app_account_again
        case .away: words.app_account_away
        case .closed: words.app_account_closed
        case .offline: words.app_account_offline
        }
    }
}

private struct SignIn: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.openURL) var open
    let graph: Graph
    let expired: Bool
    let problem: Problem?
    let busy: Bool
    @State private var email: String
    @State private var password = ""

    init(graph: Graph, expired: Bool, email: String, problem: Problem?, busy: Bool) {
        self.graph = graph
        self.expired = expired
        self.problem = problem
        self.busy = busy
        _email = State(initialValue: email)
    }

    private var ready: Bool { !busy && !email.allSatisfy(\.isWhitespace) && !password.isEmpty }

    var body: some View {
        Sheeted {
            Title(words.app_account_title)
            Text(expired ? words.app_account_again : words.app_account_note).letters().foregroundStyle(Tint.muted)
            entry(words.app_account_email, $email, .emailAddress, "email")
            entry(words.app_account_password, $password, .password, "password")
            Failure(text: said(problem, words, pages))
            PillButton(text: words.app_account_signIn, fill: .strong, height: 52, wide: true, action: go)
                .disabled(!ready)
                .accessibilityIdentifier("enter")
            PillButton(text: words.app_account_create, height: 52, wide: true) { site("sign-up") }
            PillButton(text: words.app_account_forgot, fill: .quiet, wide: true) { site("forgot") }
        }
    }

    /// A field with its name above, which says its kind to whoever keeps passwords on the telephone.
    private func entry(_ label: String, _ text: Binding<String>, _ kind: UITextContentType, _ id: String)
        -> some View
    {
        VStack(alignment: .leading, spacing: 8) {
            Text(label).letters(Letters.s13).accessibilityHidden(true)
            PillField(
                hint: "", asks: label, text: text, keyboard: kind == .emailAddress ? .emailAddress : .default,
                secret: kind == .password
            )
            .textContentType(kind == .emailAddress ? .username : .password)
            .submitLabel(.go)
            .onSubmit(go)
            .accessibilityIdentifier(id)
        }
    }

    private func go() {
        if ready { graph.signingIn.signIn(email, password) }
    }

    private func site(_ page: String) {
        Task {
            if let url = URL(string: "\(await graph.account.at)/#\(page)") { open(url) }
        }
    }
}

private struct Waiting: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let computer: String
    let email: String
    let byMail: Bool
    let cancel: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            Sheeted {
                VStack(spacing: 14) {
                    Icon(art: Icons.mail, ink: Tint.blue, size: 64, lit: true)
                        .padding(.bottom, 6)
                    Title(byMail ? words.app_account_mailTitle : pages.door_title, size: Letters.s22)
                    Text(
                        byMail
                            ? words.app_account_mailText(email)
                            : "\(pages.door_ask(computer)) \(words.app_account_entersAlone)"
                    )
                    .letters()
                    .foregroundStyle(Tint.muted)
                }
                .multilineTextAlignment(.center)
                .frame(maxWidth: .infinity)
                .padding(.top, 80)
            }
            PillButton(text: words.cancel, height: 52, wide: true, action: cancel).padding(20)
        }
    }
}

private struct Servers: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let computers: [Computer]
    let opening: Int64?
    let problem: Problem?
    let choose: (Computer) -> Void

    var body: some View {
        Sheeted {
            Title(words.app_account_servers)
            Failure(text: said(problem, words, pages))
            if computers.isEmpty && problem == nil {
                Text(words.app_account_none).letters().foregroundStyle(Tint.muted)
            }
            ForEach(computers, id: \.id) { computer in
                Button {
                    choose(computer)
                } label: {
                    row(computer)
                }
                .buttonStyle(.plain)
                .disabled(!computer.online || opening != nil)
                .accessibilityIdentifier("computer")
            }
        }
    }

    /// The block of the drawing, flat and of the colour of a field, not a card that stands out.
    private func row(_ computer: Computer) -> some View {
        HStack(spacing: 12) {
            Icon(art: Icons.monitor, ink: Tint.green, size: 36, lit: true)
            VStack(alignment: .leading, spacing: 0) {
                Text(computer.label).letters(Letters.s15, .semibold)
                Text(standing(computer)).letters(Letters.s13).foregroundStyle(Tint.muted)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if !computer.online {
                Tag(words.app_account_off)
            } else if opening != computer.id {
                Icon(art: Icons.chevronRight, ink: Tint.muted, size: 18)
            }
        }
        .padding(14)
        .background(Tint.field, in: RoundedRectangle(cornerRadius: 18))
        .contentShape(RoundedRectangle(cornerRadius: 18))
    }

    /// "Ligado agora", or since when it is off.
    private func standing(_ computer: Computer) -> String {
        if computer.online { return words.app_account_on }
        guard let seen = computer.seenAt else { return words.app_account_off }
        return words.app_account_offSince(words.since(seen))
    }
}
