// One level of notices for every channel at once, read from what each channel is told
// (web/src/settings/noticeLevel.ts).
package anarchy.shared.things

import anarchy.shared.contract.NoticeKinds
import anarchy.shared.contract.Notices

enum class NoticeLevel(
    val key: String,
    val kinds: NoticeKinds,
) {
    ALL("all", NoticeKinds(requests = true, answers = true, routines = true, limit = true, reminders = true)),
    MINE("mine", NoticeKinds(requests = true, reminders = true)),
    NONE("none", NoticeKinds()),
}

/** Every channel there is: a level is kept for each, so that one connected later follows it too. */
val NOTICE_WAYS = listOf("push", "telegram", "whatsapp", "slack", "discord")

/** Null where the channels differ, or are told something none of the levels is. */
fun levelOf(notices: Notices): NoticeLevel? {
    val told =
        listOfNotNull(
            notices.push,
            notices.telegram.takeIf { notices.bot != null },
            notices.whatsapp.takeIf { notices.number != null },
            notices.slack.takeIf { notices.slackBot != null },
            notices.discord.takeIf { notices.discordBot != null },
        )
    return NoticeLevel.entries.find { level -> told.all { it == level.kinds } }
}
