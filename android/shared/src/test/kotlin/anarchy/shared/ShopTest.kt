// What the store decides about its services. It catches a service shown as linked when it waits for the
// person, the house's account used in place of their own, a level sent that nobody changed and a way back
// into the app taken from an address that is not one.
package anarchy.shared

import anarchy.shared.contract.BotLevel
import anarchy.shared.contract.Connector
import anarchy.shared.contract.EntryOffered
import anarchy.shared.contract.ListedService
import anarchy.shared.contract.Registration
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.StoreList
import anarchy.shared.things.Door
import anarchy.shared.things.Standing
import anarchy.shared.things.changedLevels
import anarchy.shared.things.doorOf
import anarchy.shared.things.linkOf
import anarchy.shared.things.offeredTo
import anarchy.shared.things.ownOf
import anarchy.shared.things.plain
import anarchy.shared.things.signInAddress
import anarchy.shared.things.standingIn
import anarchy.shared.things.standingOf
import anarchy.shared.things.withList
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ShopTest {
    private val todoist = ListedService("todoist", "Todoist", "https://ai.todoist.net/mcp")
    private val obsidian = ListedService("obsidian", "Obsidian", "http://127.0.0.1:27123/mcp/", enters = "local")
    private val services = listOf(todoist, obsidian)

    @Test
    fun aListChangesWhatItNamesAndAddsWhatIsNew() {
        val moved = todoist.copy(address = "https://new.example.com/mcp")
        val added = ListedService("new", "New", "https://new.example.com")
        assertEquals(listOf(moved, obsidian, added), services.withList(StoreList(listOf(moved, added))))
        assertEquals(services, services.withList(null))
    }

    @Test
    fun theOwnAccountComesBeforeTheHouses() {
        val house = Connector("h", service = "todoist")
        val mine = Connector("m", service = "todoist", mine = true)
        assertEquals(mine, linkOf(todoist, listOf(house, mine)))
        assertEquals(house, linkOf(todoist, listOf(house)))
        // Added by hand at the same address, with no key of the store.
        assertEquals("a", linkOf(todoist, listOf(Connector("a", address = todoist.address)))?.id)
        assertNull(linkOf(todoist, listOf(Connector("k", address = todoist.address, service = "other"))))
    }

    @Test
    fun whatWaitsForThePersonIsNotShownAsLinked() {
        assertEquals(Standing.Off, standingOf(null))
        assertEquals(Standing.Unfinished, standingOf(Connector("a", error = "signIn")))
        assertEquals(Standing.Ended, standingOf(Connector("a", error = "signInAgain")))
        assertEquals(Standing.Wrong, standingOf(Connector("a", error = "offline")))
        assertEquals(Standing.Linked, standingOf(Connector("a")))
        val settings = ServerSettings(connectors = listOf(Connector("a", service = "todoist", error = "signIn")))
        assertEquals(Standing.Unfinished, standingIn(todoist, services, settings))
        assertEquals(Standing.Off, standingIn(todoist, services, null))
    }

    @Test
    fun whatIsForThisComputerShowsOnlyToItsOwner() {
        assertEquals(listOf(todoist), services.offeredTo(ServerSettings(), advanced = true, owns = false))
        assertEquals(services, services.offeredTo(ServerSettings(), advanced = true, owns = true))
        val gone = ServerSettings(store = StoreList(gone = listOf("todoist")))
        assertEquals(emptyList<ListedService>(), listOf(todoist).offeredTo(gone, advanced = true, owns = true))
    }

    @Test
    fun whatWasAddedByHandIsNotOfTheStore() {
        val own = Connector("a", address = "https://own.example.com")
        val local = Connector("l", address = obsidian.address)
        assertEquals(listOf(own), ownOf(services, listOf(own, local, Connector("s", service = "todoist"))))
    }

    @Test
    fun onlyWhatThePersonChangedIsSent() {
        val saved = listOf(BotLevel("a", "reads"), BotLevel("b", "asks"))
        val chosen = mapOf("a" to "reads", "b" to "none", "c" to "does")
        assertEquals(listOf(BotLevel("b"), BotLevel("c", "does")), changedLevels(saved, chosen))
    }

    // A button that leads nowhere, the web asked of who has nothing to fill there, or a house's own
    // registration that stops linking.
    @Test
    fun whatOnlyOurRegistrationOpensWaitsForIt() {
        val github = ListedService("github", "GitHub", registration = "github")
        val nothing = ServerSettings()
        assertEquals(Door.Soon, doorOf(github, nothing))
        assertEquals(Door.Here, doorOf(github, ServerSettings(entry = EntryOffered(listOf("github")))))
        assertEquals(Door.Here, doorOf(github, ServerSettings(registrations = listOf(Registration("github")))))
        assertNull(doorOf(github, null))
        assertEquals(Door.Web, doorOf(ListedService("discord", "Discord", enters = "chat", registration = "discord"), nothing))
        assertEquals(Door.Web, doorOf(obsidian, nothing))
        assertEquals(Door.Here, doorOf(todoist, null))
    }

    @Test
    fun searchForgetsAccents() {
        assertEquals("reunioes e agenda", plain("Reuniões e Agenda"))
    }

    @Test
    fun onlyTheWayBackOfASignInIsFollowed() {
        val back = "anarchybot://signin/return?code=1&state=2"
        assertEquals("https://casa.example.com/oauth/return?code=1&state=2", signInAddress("https://casa.example.com", back))
        assertNull(signInAddress("https://casa.example.com", "anarchybot://open/conversa/a"))
        assertNull(signInAddress("https://casa.example.com", "anarchybot://signin/return"))
    }
}
