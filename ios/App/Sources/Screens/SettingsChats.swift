// One chat notices may go to, connected and tied by one touch, with nothing typed (web/src/settings/
// TelegramDialog.svelte, WhatsappDialog.svelte and ChatBotDialog.svelte). The keys of a number or of an app, which
// are typed, are given on the web.
import AnarchyShared
import SwiftUI

/// How often the server is asked again while something done in a chat is awaited.
private let askAgain = Duration.seconds(2)
/// Where Telegram deletes a bot: there is no other way to do it.
private let deleteThere = "https://t.me/BotFather?start=deletebot"

struct ChatSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.openURL) private var open
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let way: String
    @State var notices: ServerNotices?
    @State var failed = ""
    @State var sending = false
    /// The bot that was just disconnected here, which Telegram still has.
    @State var removed = ""
    @State var disconnecting = false
    @State var untying = false
    /// Grows with what was done, which may be awaited again.
    @State var round = 0

    private var chat: Tied? { notices?.chat(of: way) }
    private var name: String { channelName(way) }

    var body: some View {
        SheetBox(title: name) {
            Failure(text: failed)
            if notices == nil && failed.isEmpty {
                ProgressView().frame(maxWidth: .infinity, minHeight: 48)
            } else if let chat {
                connected(chat)
            } else if way == "telegram" {
                linking
            }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
        .task(id: round) { await follow() }
        .onDisappear {
            if way == "slack" || way == "discord" { Task { _ = await graph.refused(.endChatWait(way)) } }
        }
        .sheet(isPresented: $disconnecting) {
            Confirm(
                title: way == "telegram" ? pages.notices_disconnectTitle : pages.notices_disconnectNumberTitle,
                text: way == "telegram" ? pages.notices_disconnectText : pages.notices_disconnectNumberText,
                confirm: pages.notices_disconnect
            ) { disconnect() }
        }
        .sheet(isPresented: $untying) {
            Confirm(
                title: pages.notices_untieTitle, text: pages.notices_untieText, confirm: pages.notices_untie
            ) { send(.untieChat(way)) }
        }
    }

    /// While there is no bot of Telegram: the server prepares a link, and one touch opens it.
    @ViewBuilder
    private var linking: some View {
        if !removed.isEmpty {
            Text(pages.notices_deleteBot(removed)).letters()
            PillButton(text: pages.notices_deleteThere, wide: true) { go(deleteThere) }
        }
        if let link = notices?.link {
            if let why = link.failed { Failure(text: pages.notices_linkFailed[why] ?? why) }
            if let phone = link.phone {
                PillButton(text: pages.notices_linkTelegram, fill: .strong, height: 52, wide: true) { go(phone.open) }
                    .accessibilityIdentifier("openChat")
                Text(pages.notices_linkSteps).letters()
            } else {
                Submit(text: link.failed == nil ? pages.notices_linkTelegram : pages.notices_linkAgain) { prepare() }
                    .disabled(sending)
            }
            Note(pages.notices_linkTrust)
        } else {
            Text(pages.notices_linkNotYet).letters()
        }
    }

    @ViewBuilder
    private func connected(_ chat: Tied) -> some View {
        if let error = chat.error { Failure(text: wrong(error)) }
        if chat.tied {
            Text(way == "whatsapp" ? pages.notices_chatWithNumber(chat.number) : pages.notices_chatWith(chat.name))
                .letters()
            // The owner disconnects everything instead.
            if !graph.team.owns {
                PillButton(text: pages.notices_untie, fill: .danger, wide: true) { untying = true }
            }
        } else if way == "telegram" || way == "whatsapp" {
            tying(chat)
        } else {
            waiting(chat)
        }
        if way == "whatsapp" { setup(chat.setup) }
        Note(said)
        if graph.team.owns && (way == "telegram" || way == "whatsapp") {
            PillButton(text: pages.notices_disconnect, fill: .danger, wide: true) { disconnecting = true }
        }
    }

    private var said: String {
        switch way {
        case "telegram": pages.notices_shown
        case "whatsapp": pages.notices_shownWhatsapp
        default: pages.notices_appShown(name)
        }
    }

    private func wrong(_ error: String) -> String {
        switch way {
        case "telegram": pages.notices_errors[error] ?? error
        case "whatsapp": pages.notices_numberErrors[error] ?? error
        default: error == "offline" ? pages.notices_appErrors_offline(name) : pages.notices_appErrors_refused(name)
        }
    }

    /// A chat of Telegram or of WhatsApp is tied by a link that carries the code: nobody copies it.
    @ViewBuilder
    private func tying(_ chat: Tied) -> some View {
        if let code = chat.code {
            let link = way == "telegram" ? chat.phone?.open : whatsappOpens(number: chat.number, code: code)
            if let link {
                PillButton(
                    text: way == "telegram" ? pages.chatPicture_open : pages.notices_openWhatsapp, fill: .strong,
                    height: 52, wide: true
                ) { go(link) }
                .accessibilityIdentifier("openChat")
            }
            Text(pages.notices_readyThere).letters()
        } else {
            Text(pages.notices_codeGone).letters()
        }
        PillButton(text: pages.notices_newCode, wide: true) { send(.newChatCode(way)) }
            .disabled(sending)
    }

    /// A chat of Slack or of Discord: the person writes to the bot and taps the number it sent.
    @ViewBuilder
    private func waiting(_ chat: Tied) -> some View {
        let why = chat.wait?.failed
        let numbers = chat.wait?.numbers ?? []
        if let why { Failure(text: pages.notices_tieFailed[why] ?? why) }
        if why == "expired" || why == "crowded" {
            // The wait is over, and another only begins when asked.
            PillButton(text: words.app_version_again, wide: true) { send(.awaitChat(way)) }
        } else if why != "often" {
            if let link = chat.open {
                PillButton(text: pages.notices_openApp(name), fill: .strong, height: 52, wide: true) { go(link) }
                    .accessibilityIdentifier("openChat")
            }
            if numbers.isEmpty {
                HStack(spacing: 10) {
                    ProgressView()
                    let byName = chat.open == nil
                    Text(byName ? pages.notices_findBot(chat.name, name) : pages.notices_writeThere(chat.name))
                        .letters()
                }
            } else {
                Text(pages.notices_tapNumber).letters()
                HStack(spacing: 8) {
                    ForEach(numbers, id: \.self) { number in
                        PillButton(text: String(number), height: 48, wide: true) {
                            send(.pickChatNumber(way, number))
                        }
                        .disabled(sending)
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func setup(_ setup: NumberSetup?) -> some View {
        if let setup {
            if setup.state == "failed" {
                let problem = setup.problem ?? ""
                Failure(
                    text: problem == "permission"
                        ? pages.notices_setup_permission(setup.permission ?? "")
                        : pages.notices_setup_problems[problem] ?? problem)
                PillButton(text: words.app_version_again, wide: true) { send(.retryWhatsapp()) }
            } else {
                Note(setup.state == "ready" ? pages.notices_setup_ready : pages.notices_setup_configuring)
            }
        }
    }

    /// Whether the server is still to be asked how it goes.
    private var awaited: Bool {
        guard let chat else { return way == "telegram" && notices?.link?.phone != nil }
        return !chat.tied || chat.setup?.state == "configuring"
    }

    /// Asks how things stand, prepares what is asked for at once, and asks again while it is awaited.
    private func follow() async {
        await refresh()
        // Asked for at once only as the sheet opens: what the server does not give is not asked for again and again.
        guard round == 0 else { return await watch() }
        if let chat {
            if !chat.tied && (way == "slack" || way == "discord") && chat.wait == nil { send(.awaitChat(way)) }
            // Whoever did not connect it has no code yet.
            if !chat.tied && !graph.team.owns && chat.code == nil && (way == "telegram" || way == "whatsapp") {
                send(.newChatCode(way))
            }
        } else if let link = notices?.link, link.phone == nil, removed.isEmpty, way == "telegram" {
            // The link is asked for at once, so that one touch opens Telegram.
            prepare()
        }
        await watch()
    }

    private func watch() async {
        while awaited && !Task.isCancelled {
            guard (try? await Task.sleep(for: askAgain)) != nil else { return }
            await refresh()
        }
    }

    private func refresh() async {
        let (found, reason): (ServerSettings?, String) = await graph.answered(.settings(), "settings")
        if let found = found?.notices {
            notices = found
        } else if notices == nil {
            failed = reason
        }
    }

    private func prepare() { send(.linkTelegram(language: graph.choices.language)) }

    private func disconnect() {
        removed = way == "telegram" ? chat?.name ?? "" : ""
        send(way == "telegram" ? .disconnectTelegram() : .disconnectWhatsapp())
    }

    private func send(_ command: Command) {
        guard !sending else { return }
        sending = true
        failed = ""
        Task {
            let (_, reason): (ServerSettings?, String) = await graph.answered(command, "settings")
            failed = reason
            sending = false
            await refresh()
            if reason.isEmpty { round += 1 }
        }
    }

    private func go(_ link: String) {
        if let url = URL(string: link) { open(url) }
    }
}
