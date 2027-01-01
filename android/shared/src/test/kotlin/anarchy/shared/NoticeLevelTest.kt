// One level of notices for every channel, as web/src/settings/noticeLevel.ts reads it.
package anarchy.shared

import anarchy.shared.contract.ChatTied
import anarchy.shared.contract.NoticeKinds
import anarchy.shared.contract.Notices
import anarchy.shared.things.NoticeLevel
import anarchy.shared.things.levelOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

private val ALL = NoticeLevel.ALL.kinds
private val MINE = NoticeLevel.MINE.kinds
private val BOT = ChatTied(tied = true)

private fun notices(
    push: NoticeKinds = ALL,
    telegram: NoticeKinds = ALL,
    bot: ChatTied? = null,
) = Notices(push = push, telegram = telegram, whatsapp = ALL, slack = ALL, discord = ALL, bot = bot)

class NoticeLevelTest {
    // Catches a level said for choices that are not it, which choosing it would then lose.
    @Test
    fun `the level is read from what every channel the person has is told`() {
        assertEquals(NoticeLevel.ALL, levelOf(notices()))
        assertEquals(NoticeLevel.MINE, levelOf(notices(MINE, MINE, BOT)))
        assertEquals(NoticeLevel.NONE, levelOf(notices(NoticeLevel.NONE.kinds)))
        assertNull(levelOf(notices(telegram = MINE, bot = BOT)))
        assertNull(levelOf(notices(ALL.copy(routines = false))))
    }

    // Catches a channel that is not connected making who never chose anything "custom".
    @Test
    fun `a channel that is not there does not count`() {
        assertEquals(NoticeLevel.ALL, levelOf(notices(telegram = MINE)))
    }
}
