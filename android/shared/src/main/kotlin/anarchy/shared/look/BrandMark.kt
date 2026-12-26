// The marks of companies, shown by the rules of web/src/ui/brands.ts and web/src/ui/BrandMark.svelte.
package anarchy.shared.look

import anarchy.shared.contract.AccountLimit
import anarchy.shared.generated.BrandAliases
import anarchy.shared.generated.BrandHosts
import anarchy.shared.generated.BrandPictures
import androidx.compose.foundation.Image
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

private const val ROUNDED_PERCENT = 24

/** The mark of a program, of a tool or of a service the program knows, by the name of its file. */
fun brandOf(known: String): String? = (BrandAliases[known] ?: known).takeIf { it in BrandPictures }

/** The mark of who answers at an address. The name the person gave it proves nothing. */
fun brandAt(address: String): String? {
    val host = address.toHttpUrlOrNull()?.host ?: return null
    val end = BrandHosts.keys.find { host == it || host.endsWith(".$it") } ?: return null
    return brandOf(BrandHosts.getValue(end))
}

/** Whose an account is: of its program, or of the service that answers for it. */
fun AccountLimit.brand(): String? = engine?.let(::brandOf) ?: address?.let(::brandAt)

/**
 * The mark of a company as it published it or, where there is none, `other`: the drawing of what the thing is.
 * The name is always written next to it, so TalkBack says nothing of it.
 */
@Composable
fun BrandMark(
    brand: String?,
    size: Dp = 36.dp,
    /** The hairline around it, where the theme of the screen is not the one provided, as on the watch. */
    edge: Color = LocalColors.current.line,
    other: (@Composable () -> Unit)? = null,
) {
    val picture = BrandPictures[brand]
    if (picture == null) {
        other?.invoke()
        return
    }
    val shape = RoundedCornerShape(ROUNDED_PERCENT)
    Image(
        painterResource(picture),
        contentDescription = null,
        Modifier.size(size).clip(shape).border(1.dp, edge, shape),
    )
}
