// Phone and watch of versions apart: who has to be updated, told by each to the other.
package anarchy.shared

import anarchy.shared.link.Behind
import anarchy.shared.link.Invitation
import anarchy.shared.link.behind
import anarchy.shared.link.told
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PairedTest {
    private fun phone(
        speaks: Int,
        least: Int,
    ) = Invitation(paired = speaks, pairedLeast = least)

    @Test
    fun oneVersionApartIsUnderstoodEitherWay() {
        assertNull(phone(speaks = 1, least = 1).behind(speaks = 2, least = 1))
        assertNull(phone(speaks = 2, least = 1).behind(speaks = 1, least = 1))
    }

    @Test
    fun furtherApartTheOlderOfTheTwoIsNamed() {
        assertEquals(Behind.Phone, phone(speaks = 1, least = 1).behind(speaks = 3, least = 2))
        assertEquals(Behind.Watch, phone(speaks = 3, least = 2).behind(speaks = 1, least = 1))
    }

    @Test
    fun aPhoneFromBeforeThereWereNumbersSaysTheFirst() {
        val old = """{"origin":"https://exemplo.com","code":"123456"}""".encodeToByteArray()
        val invitation = requireNotNull(told(Invitation.serializer(), old))
        assertNull(invitation.behind(speaks = 1, least = 1))
    }

    @Test
    fun whatCannotBeReadIsNothing() {
        assertNull(told(Invitation.serializer(), "not json".encodeToByteArray()))
    }
}
