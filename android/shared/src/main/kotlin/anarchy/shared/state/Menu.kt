// Which apps the menu holds, as `inBar` and `menuOf` of web/src/lib/apps.ts: chosen on the page of
// apps and kept by the server for the person.
package anarchy.shared.state

import anarchy.shared.generated.AppLooks

/** What stays in the menu whatever is chosen. */
private const val HOME = "inicio"
private const val APPS = "apps"

/** The apps there are with the mode on screen, in the order of the web. */
fun appsFor(advanced: Boolean): List<String> = AppLooks.filterValues { advanced || !it.advanced }.keys.toList()

/** The menu. `chosen` is empty before the person chose; with `conversas` in it, it keeps their order. */
fun inBar(
    advanced: Boolean,
    chosen: List<String>,
): List<String> {
    val held =
        appsFor(advanced).filter { key ->
            val look = AppLooks.getValue(key)
            look.group == "fixed" || if (chosen.isEmpty()) look.starts else key in chosen
        }
    if ("conversas" !in chosen) return held
    return held.sortedBy { key ->
        when (key) {
            HOME -> -1
            APPS -> chosen.size
            else -> chosen.indexOf(key)
        }
    }
}

/** The apps of the menu that can be moved, whether or not they are in view now. */
fun menuOf(chosen: List<String>): List<String> = inBar(true, chosen).filterNot { it == HOME || it == APPS }

/** Where an app taken into the menu goes: before the first one the list of all has after it. */
fun placeInMenu(
    key: String,
    chosen: List<String>,
): String? {
    val table = AppLooks.keys.toList()
    return menuOf(chosen).find { table.indexOf(it) > table.indexOf(key) }
}
