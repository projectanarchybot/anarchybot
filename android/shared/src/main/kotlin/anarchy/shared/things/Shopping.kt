// Which of the lists is the one of shopping.
package anarchy.shared.things

import anarchy.shared.contract.Item
import anarchy.shared.generated.Words
import java.util.Locale

/** One named as such, or else the one with most in it. */
fun shoppingList(
    entries: List<Item>,
    words: Words,
): String {
    val names = entries.map { it.list }.distinct()
    val locale = Locale.forLanguageTag(words.language)
    return names.firstOrNull { it.lowercase(locale) in words.things_shopping }
        ?: names.maxByOrNull { name -> entries.count { it.list == name } }
        ?: words.things_shoppingList
}
