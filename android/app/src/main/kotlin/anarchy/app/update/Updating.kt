// The newer version of this app: whether there is one and how far getting it has come. How it is
// got is of each build (`Getter`): the one outside the store downloads it from the person's server,
// the one of the store asks Google's.
package anarchy.app.update

import anarchy.app.graph
import anarchy.app.notify.Notices
import anarchy.shared.state.Session
import android.content.Context
import androidx.activity.ComponentActivity
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** Why the newer version did not get in. Each says what to do about it. */
enum class Trouble { Network, NoRoom, Refused, Forbidden, BadFile, NotInstalled, NoOffer }

/** How far getting the newer version has come. */
sealed interface Stage {
    data object Idle : Stage

    data class Downloading(
        val done: Long,
        val total: Long,
    ) : Stage

    /** Android has it, and asks the person. */
    data object Installing : Stage

    /** On a network paid by what is used, nothing is downloaded unasked. */
    data class Metered(
        val bytes: Long,
    ) : Stage

    /** Android has yet to be told that this app may install. */
    data object Permission : Stage

    data class Failed(
        val why: Trouble,
        /** What has to be free, when there was no room. */
        val bytes: Long = 0,
    ) : Stage
}

/** What each build does to get the newer app. */
internal interface Getting {
    /** Whether a newer version can be got now. */
    suspend fun ready(offer: Offer?): Boolean

    fun get(
        activity: ComponentActivity,
        session: Session,
        offer: Offer?,
        agreed: Boolean,
    )

    fun stop()

    /** Back on screen: what waited for the person may go on. */
    fun resumed(activity: ComponentActivity)

    /** Takes the person to where Android is told that this app may install. */
    fun allow(activity: ComponentActivity)

    /** What Android said of an installation it was given. */
    fun outcome(status: Int): Stage
}

class Updating(
    private val context: Context,
    private val scope: CoroutineScope,
) {
    val mine: String =
        context.packageManager
            .getPackageInfo(context.packageName, 0)
            .versionName
            .orEmpty()

    /** What the server keeps, once it told. */
    var offer by mutableStateOf<Offer?>(null)
        private set

    /** Whether a newer version can be got now. */
    var ready by mutableStateOf(false)
        private set
    var stage by mutableStateOf<Stage>(Stage.Idle)

    /** Whether the server is still being asked: until then there is nothing to get. */
    var looking by mutableStateOf(false)
        private set

    private val getter: Getting = Getter(context, this, scope)
    private val told = context.getSharedPreferences("versions", Context.MODE_PRIVATE)

    /** Asks the server what it keeps, and tells of a newer version once. */
    fun look(session: Session) {
        looking = true
        scope.launch {
            offer = session.appOffer()?.let(::offerOf)
            ready = getter.ready(offer)
            looking = false
            val version = offer?.version?.takeIf { ready && isNewer(it, mine) } ?: return@launch
            if (told.getString("told", null) == version) return@launch
            told.edit { putString("told", version) }
            Notices.newVersion(context, context.graph.words(), version)
        }
    }

    /** The button. `agreed` once the person said yes to downloading on a paid network. */
    fun get(
        activity: ComponentActivity,
        agreed: Boolean = false,
    ) {
        val session = activity.graph.session ?: return
        getter.get(activity, session, offer, agreed)
    }

    fun stop() {
        getter.stop()
        stage = Stage.Idle
    }

    fun resumed(activity: ComponentActivity) = getter.resumed(activity)

    fun allow(activity: ComponentActivity) = getter.allow(activity)

    fun installed(status: Int) {
        stage = getter.outcome(status)
    }
}
