// The app that did not come from the store: its newer version is downloaded from the person's own
// server, held against what the server told of it and against who signed this one, and only then
// given to Android, which asks the person.
package anarchy.app.update

import anarchy.shared.state.Session
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.os.Build
import android.os.UserManager
import android.os.storage.StorageManager
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.core.net.toUri
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.Call
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import kotlin.coroutines.coroutineContext

private const val PIECE = 64 * 1024

/** The download and Android's own copy, and what it makes of them. */
private const val ROOM_TIMES = 3

internal class Getter(
    private val context: Context,
    private val updating: Updating,
    private val scope: CoroutineScope,
) : Getting {
    private var job: Job? = null
    private var call: Call? = null
    private var installation: Int? = null

    override suspend fun ready(offer: Offer?): Boolean = newer(offer)

    private fun newer(offer: Offer?) = offer != null && isNewer(offer.version, updating.mine)

    override fun get(
        activity: ComponentActivity,
        session: Session,
        offer: Offer?,
        agreed: Boolean,
    ) {
        if (job?.isActive == true) return
        if (offer == null || !newer(offer)) {
            updating.stage = Stage.Failed(Trouble.NoOffer)
            return
        }
        val folder = File(context.cacheDir, "update")
        updating.stage =
            when {
                forbidden() -> Stage.Failed(Trouble.Forbidden)
                !context.packageManager.canRequestPackageInstalls() -> Stage.Permission
                !agreed && metered() -> Stage.Metered(offer.bytes)
                room() < offer.bytes * ROOM_TIMES -> Stage.Failed(Trouble.NoRoom, offer.bytes * ROOM_TIMES)
                else -> Stage.Downloading(0, offer.bytes)
            }
        if (updating.stage !is Stage.Downloading) return
        job =
            scope.launch {
                updating.stage = withContext(Dispatchers.IO) { fetched(session, offer, folder) }
            }
    }

    /** Downloads, checks and hands to Android: what stands after it. */
    private suspend fun fetched(
        session: Session,
        offer: Offer,
        folder: File,
    ): Stage {
        folder.deleteRecursively()
        folder.mkdirs()
        val file = File(folder, "app.apk")
        val sum = MessageDigest.getInstance("SHA-256")
        try {
            val asked = session.appFile().also { call = it }
            asked.execute().use { answer ->
                if (!answer.isSuccessful) return Stage.Failed(Trouble.Network)
                file.outputStream().use { out ->
                    val source = answer.body.byteStream()
                    val piece = ByteArray(PIECE)
                    var done = 0L
                    var shown = 0L
                    while (true) {
                        coroutineContext.ensureActive()
                        val read = source.read(piece)
                        if (read < 0) break
                        out.write(piece, 0, read)
                        sum.update(piece, 0, read)
                        done += read
                        // Each hundredth of it, and not each piece, is a new picture of the screen.
                        if (done * 100 / offer.bytes != shown) {
                            shown = done * 100 / offer.bytes
                            updating.stage = Stage.Downloading(done, offer.bytes)
                        }
                    }
                }
            }
        } catch (_: IOException) {
            return Stage.Failed(Trouble.Network)
        }
        val written = sum.digest().joinToString("") { "%02x".format(it) }
        if (file.length() != offer.bytes || written != offer.sha256 || !signedAsThis(file)) {
            file.delete()
            return Stage.Failed(Trouble.BadFile)
        }
        return try {
            install(file)
            Stage.Installing
        } catch (_: IOException) {
            Stage.Failed(Trouble.NoRoom, offer.bytes * ROOM_TIMES)
        } finally {
            file.delete()
        }
    }

    /** Whether it is this very app, signed by who signed the one that runs. */
    private fun signedAsThis(file: File): Boolean {
        val packages = context.packageManager

        // Android 9 reads the certificates of a file only when also asked the old way.
        @Suppress("DEPRECATION")
        val wanted = PackageManager.GET_SIGNING_CERTIFICATES or PackageManager.GET_SIGNATURES
        val theirs = packages.getPackageArchiveInfo(file.path, wanted) ?: return false
        val ours = packages.getPackageInfo(context.packageName, PackageManager.GET_SIGNING_CERTIFICATES)
        val signers = theirs.signingInfo?.apkContentsSigners?.toSet()
        return theirs.packageName == context.packageName &&
            !signers.isNullOrEmpty() &&
            signers == ours.signingInfo?.apkContentsSigners?.toSet()
    }

    private fun install(file: File) {
        val installer = context.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(context.packageName)
        params.setSize(file.length())
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED)
        }
        val id = installer.createSession(params)
        installation = id
        installer.openSession(id).use { session ->
            session.openWrite("app.apk", 0, file.length()).use { out ->
                file.inputStream().use { it.copyTo(out) }
                session.fsync(out)
            }
            // Mutable, since Android writes what happened into it; it names our own receiver alone.
            val mutable = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
            val heard =
                PendingIntent.getBroadcast(
                    context,
                    id,
                    Intent(context, InstallReceiver::class.java),
                    PendingIntent.FLAG_UPDATE_CURRENT or mutable,
                )
            session.commit(heard.intentSender)
        }
    }

    private fun forbidden(): Boolean {
        val users = context.getSystemService(UserManager::class.java)
        val restrictions =
            listOfNotNull(
                UserManager.DISALLOW_INSTALL_APPS,
                UserManager.DISALLOW_INSTALL_UNKNOWN_SOURCES,
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) UserManager.DISALLOW_INSTALL_UNKNOWN_SOURCES_GLOBALLY else null,
            )
        return restrictions.any(users::hasUserRestriction)
    }

    /** What may be written here, counting what the system clears to make room. */
    private fun room(): Long {
        val storage = context.getSystemService(StorageManager::class.java)
        return try {
            storage.getAllocatableBytes(storage.getUuidForPath(context.cacheDir))
        } catch (_: IOException) {
            // What cannot be told is not held against the download, which says so if it does not fit.
            Long.MAX_VALUE
        }
    }

    private fun metered() = context.getSystemService(ConnectivityManager::class.java).isActiveNetworkMetered

    override fun stop() {
        call?.cancel()
        job?.cancel()
        try {
            installation?.let(context.packageManager.packageInstaller::abandonSession)
        } catch (_: SecurityException) {
            // Android already finished with it: there is nothing left to give up.
        }
        installation = null
    }

    /** The permission was asked for on a page of the system: once given, the getting goes on. */
    override fun resumed(activity: ComponentActivity) {
        if (updating.stage == Stage.Permission && context.packageManager.canRequestPackageInstalls()) updating.get(activity)
    }

    override fun allow(activity: ComponentActivity) {
        activity.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, "package:${context.packageName}".toUri()))
    }

    override fun outcome(status: Int): Stage =
        when (status) {
            PackageInstaller.STATUS_SUCCESS -> Stage.Idle
            PackageInstaller.STATUS_FAILURE_ABORTED -> Stage.Failed(Trouble.Refused)
            PackageInstaller.STATUS_FAILURE_BLOCKED -> Stage.Failed(Trouble.Forbidden)
            PackageInstaller.STATUS_FAILURE_STORAGE -> Stage.Failed(Trouble.NoRoom, (updating.offer?.bytes ?: 0) * ROOM_TIMES)
            else -> Stage.Failed(Trouble.NotInstalled)
        }
}
