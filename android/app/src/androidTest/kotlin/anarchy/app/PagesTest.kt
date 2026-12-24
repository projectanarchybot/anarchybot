// The pages of the apps on an emulator, against a server of their own: one walk in order, which comes
// in and leaves by itself so that it does not matter which walk runs first.
package anarchy.app

import anarchy.shared.look.pageWordsOf
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PagesTest : Walking("pages") {
    private val pages get() = pageWordsOf(graph.language())

    @Test
    fun aWalkThroughThePages() {
        graph.guarded = false
        graph.choices.language("pt")
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            comingIn()
            arrangingTheMenu()
            keepingLists()
            leaving()
        }
    }

    private fun comingIn() {
        await(hasText(words.enter_title))
        enter()
        await(hasText(words.noBot_title))
        tap(hasText(words.createBot))
        makeBot()
        reach(tag("createBot"))
        await(tag("ask"))
        tap(hasText(words.apps["apps"]!!))
        await(hasText(words.appsPage_work))
    }

    private fun arrangingTheMenu() {
        picture("apps-todos")
        everythingIsNamed()
        val lists = words.apps["listas"]!!
        press(tag("arrangeApps"))
        picture("apps-arrumar")
        everythingIsNamed()
        press(hasContentDescription(pages.appsPage_putNamed(lists)))
        await(hasContentDescription(pages.appsPage_takeOutNamed(lists)))
        press(tag("arrangeApps"))
        node(tag("searchApps")).performTextInput("lis")
        await(hasText(lists))
        awaitGone(hasText(words.apps["agenda"]!!))
    }

    private fun keepingLists() {
        tap(hasText(words.apps["listas"]!!))
        await(hasText(pages.things_readyLists))
        picture("listas")
        everythingIsNamed()
        tap(tag("createList"))
        node(tag("nameText")).performTextInput("Mercado")
        press(tag("nameSave"))
        await(hasText(pages.things_emptyList))
        node(tag("listText")).performTextInput("2 pacotes de café, ovos")
        press(tag("listAdd"))
        await(hasText("Café"))
        await(hasText("Ovos"))
        tap(hasContentDescription(pages.things_mark("Ovos")))
        await(hasText(pages.things_inCart))
        picture("lista")
        everythingIsNamed()
        largeAndBack("lista")

        // Written without network: on screen at once, and kept once when it is back.
        wall.shut()
        await(tag("offline"))
        node(tag("listText")).performTextInput("Pão")
        press(tag("listAdd"))
        await(hasText("Pão"))
        wall.open()
        awaitGone(tag("offline"))
        await(hasText("Pão"))
        assertTrue(compose.onAllNodes(hasText("Pão")).fetchSemanticsNodes().size == 1)

        goBack()
        tap(tag("note"))
        node(tag("noteText")).performTextInput("leite na lista Mercado")
        picture("anotar")
        everythingIsNamed()
        press(tag("saveNote"))
        tap(hasText("Mercado"))
        await(hasText("Leite"))
        goBack()
    }

    private fun leaving() {
        goBack()
        tap(hasContentDescription(words.settings))
        node(tag("leave")).performScrollTo()
        press(tag("leave"))
        node(tag("leaveNow")).performScrollTo()
        press(tag("leaveNow"))
        await(hasText(words.enter_title))
    }
}
