// What one bot may pay by itself: only as much as the screens of a telephone say of it.
package anarchy.shared.contract

import kotlinx.serialization.Serializable

@Serializable
data class PayAlone(
    /** Nothing: paying is always with the person. */
    val choice: PayChoice? = null,
)

@Serializable
data class PayChoice(
    val currency: String,
    val eachLimit: Long,
    val dayLimit: Long,
)
