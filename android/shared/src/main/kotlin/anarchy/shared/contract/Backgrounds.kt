// The background a person chose for their menu, as web/src/lib/protocol.ts says it.
package anarchy.shared.contract

import anarchy.shared.generated.SceneStart
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.put

/** The name it is kept under, among what was read of the server. */
const val BACKGROUND = "background"

/** `way` is `top`, `menu` or `home`: where the scene shows. */
@Serializable
data class Background(
    val way: String = SceneStart.WAY,
    val scene: String = SceneStart.SCENE,
    /** Day and night by the clock of the device, instead of by the theme. */
    val hour: Boolean = SceneStart.HOUR,
    /** The next scene each day. */
    val daily: Boolean = SceneStart.DAILY,
    /** No background: the menu is plain. */
    val plain: Boolean = SceneStart.PLAIN,
    val photo: KeptPhoto? = null,
)

/** The colour of the menu over the photo, and when it was kept, which names it. */
@Serializable
data class KeptPhoto(
    val color: String,
    val taken: Long,
)

val BACKGROUND_COMMANDS = listOf("setBackground", "removeBackgroundPhoto")

object BackgroundCommands {
    fun set(choice: Background) =
        plain("setBackground") {
            put("way", choice.way)
            put("scene", choice.scene)
            put("hour", choice.hour)
            put("daily", choice.daily)
            put("plain", choice.plain)
        }

    fun removePhoto() = plain("removeBackgroundPhoto")
}
