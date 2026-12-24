// What the pages opened from the apps read of the server (web/src/lib/protocol.ts).
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray

@Serializable
data class KindCount(
    val kind: String,
    val list: String = "",
    val open: Int = 0,
    val total: Int = 0,
    val everybody: Boolean = false,
)

/** One change of a list, told by what it did. Only the latest of a thing can be undone. */
@Serializable
data class ListChange(
    val id: String,
    val title: String = "",
    /** `added`, `done`, `undone`, `removed` or `changed`. */
    val what: String,
    val at: Long = 0,
    val by: String = "",
    val latest: Boolean = false,
)

/** What a month spent in one currency. */
@Serializable
data class MoneyMonth(
    val currency: String,
    /** In cents, as every amount here. */
    val total: Long = 0,
    val before: Long = 0,
    /** `[category, amount]`, the largest first; `""` is the ones without. */
    val categories: List<JsonArray> = emptyList(),
)

@Serializable
data class Subscriptions(
    val currency: String,
    val monthly: Long = 0,
)

@Serializable
data class MoneyOfMonth(
    val months: List<MoneyMonth> = emptyList(),
    val last: List<Item> = emptyList(),
    val subscriptions: List<Subscriptions> = emptyList(),
)
