// The audio the car plays: what the bots made to be heard, a row for each kind, each playing its
// pieces in order. The server speaks them; nothing of the sound is kept on the phone. The system
// brings the buttons of the wheel and the search by voice.
@file:androidx.annotation.OptIn(UnstableApi::class)

package anarchy.app.car

import anarchy.app.Graph
import anarchy.app.graph
import anarchy.app.notify.Notices
import anarchy.shared.contract.HeardGroup
import anarchy.shared.contract.Listening
import anarchy.shared.contract.Piece
import anarchy.shared.generated.Art
import anarchy.shared.generated.DarkPalette
import anarchy.shared.generated.Icons
import anarchy.shared.link.Server
import anarchy.shared.look.iconPicture
import anarchy.shared.look.named
import android.graphics.Bitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.core.net.toUri
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaSession
import androidx.media3.session.SessionError
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.SettableFuture
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import okhttp3.Call
import java.io.ByteArrayOutputStream

private const val ROOT = "root"
private const val GROUP = "group:"
private const val NOTE = "note"
private const val PATIENCE_MS = 8_000L
private const val ART_PX = 256
private const val SKIP_MS = 10_000L

/** How a kind of audio is shown: its name, its drawing and its colour. */
private class Kind(
    val name: String,
    val art: Art,
    val color: String,
)

class Library : MediaLibraryService() {
    private var library: MediaLibrarySession? = null
    private var held: Listening? = null

    override fun onCreate() {
        super.onCreate()
        running = this
        val player =
            ExoPlayer
                .Builder(this)
                .setMediaSourceFactory(DefaultMediaSourceFactory(OkHttpDataSource.Factory(proven(graph))))
                .setAudioAttributes(
                    AudioAttributes
                        .Builder()
                        .setUsage(C.USAGE_MEDIA)
                        .setContentType(C.AUDIO_CONTENT_TYPE_SPEECH)
                        .build(),
                    true,
                ).setHandleAudioBecomingNoisy(true)
                .setSeekBackIncrementMs(SKIP_MS)
                .build()
        library =
            MediaLibrarySession
                .Builder(this, player, Asked())
                .setSessionActivity(Notices.open(this, "#/"))
                .build()
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = library

    override fun onDestroy() {
        library?.run {
            player.release()
            release()
        }
        library = null
        running = null
        super.onDestroy()
    }

    /** Fetches with what proves the app to its server, and only from that server. */
    private fun proven(graph: Graph): Call.Factory {
        var door = graph.door()
        var of: Server? = null
        return Call.Factory { request ->
            val server = graph.session?.server
            if (server != of) {
                of = server
                door = server?.let { graph.door(it) } ?: graph.door()
            }
            val asked = request.newBuilder()
            if (server != null && request.url.toString().startsWith("${server.origin}/")) {
                door.proof(server).forEach { (name, value) -> asked.header(name, value) }
            }
            door.client.newCall(asked.build())
        }
    }

    /** What the server lists now; the last answer when it does not answer. */
    private fun <T> listed(made: (Listening?) -> T): ListenableFuture<T> {
        val future = SettableFuture.create<T>()
        val graph = graph
        val session = graph.session
        if (session == null) {
            future.set(made(null))
            return future
        }
        val letGo = graph.hold()
        graph.scope.launch {
            val answer = CompletableDeferred<Listening?>()
            session.listening(graph.spoken(), answer::complete)
            held = withTimeoutOrNull(PATIENCE_MS) { answer.await() } ?: held
            letGo()
            future.set(made(held))
        }
        return future
    }

    private fun kind(group: HeardGroup): Kind {
        val w = graph.words()
        return when (group.kind) {
            "summary" -> Kind(w.app_heardSummary, Icons.zap, "orange")
            "news" -> Kind(w.app_heardNews, Icons.globe, "blue")
            "minutes" -> Kind(w.app_heardMinutes, Icons.listChecks, "blue")
            "words" -> Kind(w.app_heardWords, Icons.bookOpen, "violet")
            else -> Kind(w.app_heardLater, Icons.bookmark, "yellow")
        }
    }

    private fun picture(kind: Kind): ByteArray {
        val bytes = ByteArrayOutputStream()
        iconPicture(kind.art, DarkPalette.named(kind.color), ART_PX).asAndroidBitmap().compress(Bitmap.CompressFormat.PNG, 100, bytes)
        return bytes.toByteArray()
    }

    private fun entry(
        id: String,
        title: String,
        subtitle: String? = null,
        artwork: ByteArray? = null,
        browsable: Boolean = false,
        playable: Boolean = false,
    ): MediaItem {
        val metadata =
            MediaMetadata
                .Builder()
                .setTitle(title)
                .setSubtitle(subtitle)
                .setIsBrowsable(browsable)
                .setIsPlayable(playable)
        artwork?.let { metadata.setArtworkData(it, MediaMetadata.PICTURE_TYPE_FRONT_COVER) }
        return MediaItem
            .Builder()
            .setMediaId(id)
            .setMediaMetadata(metadata.build())
            .build()
    }

    private fun row(group: HeardGroup): MediaItem {
        val kind = kind(group)
        val count = graph.words().app_heardCount(group.pieces.size)
        return entry("$GROUP${group.kind}", kind.name, count, picture(kind), playable = true)
    }

    /** The rows of the first screen, or the one that says why there is none. */
    private fun rows(listening: Listening?): List<MediaItem> {
        val w = graph.words()
        return when {
            graph.session == null -> listOf(entry(NOTE, w.enter_title))
            listening == null -> listOf(entry(NOTE, w.unreachable))
            !listening.voice -> listOf(entry(NOTE, w.app_voiceOff, w.app_voiceOffNote))
            listening.groups.isEmpty() -> listOf(entry(NOTE, w.app_nothingToHear))
            else -> listening.groups.map(::row)
        }
    }

    private fun sound(
        group: HeardGroup,
        piece: Piece,
    ): MediaItem {
        val graph = graph
        val session = graph.session
        val kind = kind(group)
        val name =
            piece.agentId
                ?.let {
                    session
                        ?.state
                        ?.value
                        ?.agent(it)
                        ?.name
                }.orEmpty()
        val place = graph.words().app_heardPlace(name, group.pieces.indexOf(piece) + 1, group.pieces.size)
        return MediaItem
            .Builder()
            .setMediaId(piece.id)
            .setUri("${session?.server?.origin}/listen/${piece.id}?language=${graph.spoken()}".toUri())
            .setMediaMetadata(
                MediaMetadata
                    .Builder()
                    .setTitle(piece.title.ifEmpty { kind.name })
                    .setArtist(place)
                    .setArtworkData(picture(kind), MediaMetadata.PICTURE_TYPE_FRONT_COVER)
                    .setIsBrowsable(false)
                    .setIsPlayable(true)
                    .build(),
            ).build()
    }

    /** The groups whose name or a piece answers to what was asked; all of them when none does. */
    private fun found(
        listening: Listening?,
        query: String,
    ): List<HeardGroup> {
        val groups = listening?.groups.orEmpty()
        val wanted =
            groups.filter { group ->
                kind(group).name.contains(query, ignoreCase = true) || group.pieces.any { it.title.contains(query, ignoreCase = true) }
            }
        return wanted.ifEmpty { groups }
    }

    /** What is played for each thing asked: a row brings its pieces in order. */
    private fun played(
        listening: Listening?,
        asked: List<MediaItem>,
    ): List<MediaItem> {
        val groups = listening?.groups.orEmpty()
        return asked.flatMap { item ->
            val query = item.requestMetadata.searchQuery
            val wanted =
                if (query != null) {
                    found(listening, query).take(1)
                } else {
                    groups.filter { "$GROUP${it.kind}" == item.mediaId }
                }
            if (wanted.isNotEmpty()) {
                wanted.flatMap { group -> group.pieces.map { sound(group, it) } }
            } else {
                groups.flatMap { group -> group.pieces.filter { it.id == item.mediaId }.map { sound(group, it) } }
            }
        }
    }

    companion object {
        private var running: Library? = null

        /** Stops and lets go of what was being heard, when the person leaves the account. */
        fun quiet() {
            running?.library?.player?.run {
                stop()
                clearMediaItems()
            }
            running?.held = null
        }
    }

    private inner class Asked : MediaLibrarySession.Callback {
        /** The audio is the person's: only the app, the system and the car of Google are let in. */
        override fun onConnect(
            session: MediaSession,
            controller: MediaSession.ControllerInfo,
        ): MediaSession.ConnectionResult {
            val known =
                controller.packageName == packageName ||
                    controller.isTrusted ||
                    session.isAutoCompanionController(controller) ||
                    session.isAutomotiveController(controller)
            return if (known) super.onConnect(session, controller) else MediaSession.ConnectionResult.reject()
        }

        override fun onGetLibraryRoot(
            session: MediaLibrarySession,
            browser: MediaSession.ControllerInfo,
            params: LibraryParams?,
        ): ListenableFuture<LibraryResult<MediaItem>> {
            val root = entry(ROOT, graph.words().app_toHear, browsable = true)
            return SettableFuture.create<LibraryResult<MediaItem>>().apply { set(LibraryResult.ofItem(root, params)) }
        }

        override fun onGetChildren(
            session: MediaLibrarySession,
            browser: MediaSession.ControllerInfo,
            parentId: String,
            page: Int,
            pageSize: Int,
            params: LibraryParams?,
        ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> =
            listed {
                val children = if (parentId == ROOT && page == 0) rows(it) else emptyList()
                LibraryResult.ofItemList(ImmutableList.copyOf(children), params)
            }

        override fun onGetItem(
            session: MediaLibrarySession,
            browser: MediaSession.ControllerInfo,
            mediaId: String,
        ): ListenableFuture<LibraryResult<MediaItem>> =
            listed { listening ->
                val item = rows(listening).find { it.mediaId == mediaId }
                if (item == null) LibraryResult.ofError(SessionError.ERROR_BAD_VALUE) else LibraryResult.ofItem(item, null)
            }

        override fun onSearch(
            session: MediaLibrarySession,
            browser: MediaSession.ControllerInfo,
            query: String,
            params: LibraryParams?,
        ): ListenableFuture<LibraryResult<Void>> =
            listed {
                session.notifySearchResultChanged(browser, query, found(it, query).size, params)
                LibraryResult.ofVoid()
            }

        override fun onGetSearchResult(
            session: MediaLibrarySession,
            browser: MediaSession.ControllerInfo,
            query: String,
            page: Int,
            pageSize: Int,
            params: LibraryParams?,
        ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> =
            listed {
                val rows = if (page == 0) found(it, query).map(::row) else emptyList()
                LibraryResult.ofItemList(ImmutableList.copyOf(rows), params)
            }

        override fun onAddMediaItems(
            mediaSession: MediaSession,
            controller: MediaSession.ControllerInfo,
            mediaItems: List<MediaItem>,
        ): ListenableFuture<List<MediaItem>> = listed { played(it, mediaItems) }
    }
}
