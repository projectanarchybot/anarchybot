// The browser of a bot, which is the screen the web has for it, served by the person's own server
// and shown here with the proof of entry of the app. Only that screen: what leads out of it leaves.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.shared.link.LinkState
import anarchy.shared.link.Server
import anarchy.shared.link.printOf
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.state.TeamState
import android.annotation.SuppressLint
import android.content.Context
import android.net.http.SslCertificate
import android.net.http.SslError
import android.os.Build
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import java.io.ByteArrayInputStream
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate

/** Where the web keeps the browser of a conversation. */
private const val PAGE = "/#/navegador/"

@Composable
fun BotBrowser(
    activity: MainActivity,
    state: TeamState,
    conversationId: String,
    leave: () -> Unit,
) {
    val server = activity.graph.session?.server ?: return
    val words = LocalWords.current
    val ground = LocalColors.current.window
    var failed by remember { mutableStateOf(false) }
    var shown by remember { mutableStateOf<WebView?>(null) }
    val out by rememberUpdatedState(leave)
    Box(Modifier.fillMaxSize()) {
        AndroidView(
            factory = { context ->
                browserOf(context, Client(activity, server, { failed = true }, { out() })).also {
                    it.setBackgroundColor(ground.toArgb())
                    shown = it
                }
            },
            // The same view goes from one conversation to another, when a second call is touched.
            update = {
                if (it.tag != conversationId) {
                    it.tag = conversationId
                    load(it, server, conversationId)
                }
            },
            modifier = Modifier.fillMaxSize().testTag("botBrowser"),
            onRelease = ::forget,
        )
        if (failed) {
            Column(
                Modifier.fillMaxSize().background(ground).padding(32.dp),
                Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
                Alignment.CenterHorizontally,
            ) {
                Failure(words.unreachable)
                Button(words.back, leave)
            }
        }
    }
    // Once the server is reached again, what did not load is asked for once more.
    val online = state.link == LinkState.Online
    LaunchedEffect(online) {
        if (online && failed) {
            failed = false
            shown?.reload()
        }
    }
}

// The page is the server's own program, which nothing else can be loaded in place of.
@SuppressLint("SetJavaScriptEnabled")
private fun browserOf(
    context: Context,
    client: WebViewClient,
) = WebView(context).apply {
    // Told its size: left to wrap what it holds, the web's own heights are all of nothing, and the
    // room of the bot's page with them.
    layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
    settings.javaScriptEnabled = true
    settings.domStorageEnabled = true
    settings.allowFileAccess = false
    settings.allowContentAccess = false
    webViewClient = client
}

private fun load(
    view: WebView,
    server: Server,
    conversationId: String,
) {
    val secure = if (server.origin.startsWith("https:")) "; Secure" else ""
    val cookie = "${server.cookie}; Path=/; HttpOnly; SameSite=Strict$secure"
    CookieManager.getInstance().setCookie(server.origin, cookie) {
        // The web plays its logo once in a tab: told it already did, it goes straight to the page.
        val start = "<script>sessionStorage.setItem('opened','1');location.replace('$PAGE$conversationId')</script>"
        // From an address of its own: from the page's, the change would be of the fragment alone, and nothing
        // of the web would be loaded.
        view.loadDataWithBaseURL("${server.origin}/abrir", start, "text/html", "utf-8", null)
    }
}

/** Nothing of the server stays on the device once its page is left. */
private fun forget(view: WebView) {
    view.destroy()
    CookieManager.getInstance().removeAllCookies(null)
    WebStorage.getInstance().deleteAllData()
}

private class Client(
    private val activity: MainActivity,
    private val server: Server,
    private val failed: () -> Unit,
    private val leave: () -> Unit,
) : WebViewClient() {
    override fun shouldOverrideUrlLoading(
        view: WebView,
        request: WebResourceRequest,
    ): Boolean {
        val address = request.url.toString()
        if (address.startsWith("${server.origin}/")) return false
        // A link out of the server is for the browser of the phone.
        if (request.isForMainFrame && address.startsWith("http")) open(activity, address)
        return true
    }

    /** The web moved on to another of its screens, as its "back to the conversation" does. */
    override fun doUpdateVisitedHistory(
        view: WebView,
        url: String,
        isReload: Boolean,
    ) {
        if (url.startsWith("${server.origin}/#/") && !url.startsWith("${server.origin}$PAGE")) leave()
    }

    override fun onReceivedError(
        view: WebView,
        request: WebResourceRequest,
        error: WebResourceError,
    ) = lost(request)

    override fun onReceivedHttpError(
        view: WebView,
        request: WebResourceRequest,
        errorResponse: WebResourceResponse,
    ) = lost(request)

    /** Without the page or a part of its program there is nothing to see. */
    private fun lost(request: WebResourceRequest) {
        if (request.isForMainFrame || request.url.path?.startsWith("/assets/") == true) failed()
    }

    /** A certificate of one's own is taken only when it is the one the person compared. */
    @SuppressLint("WebViewClientOnReceivedSslError")
    override fun onReceivedSslError(
        view: WebView,
        handler: SslErrorHandler,
        error: SslError,
    ) {
        val shown = x509(error.certificate)
        if (server.print != null && shown != null && printOf(shown) == server.print) handler.proceed() else handler.cancel()
    }

    override fun onRenderProcessGone(
        view: WebView,
        detail: RenderProcessGoneDetail,
    ): Boolean {
        leave()
        return true
    }
}

private fun x509(certificate: SslCertificate): X509Certificate? {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) return certificate.x509Certificate
    val bytes = SslCertificate.saveState(certificate).getByteArray("x509-certificate") ?: return null
    return CertificateFactory.getInstance("X.509").generateCertificate(ByteArrayInputStream(bytes)) as X509Certificate
}
