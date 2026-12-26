// What the webview of a phone has to be for the web of the server to work in it.
package anarchy.shared.link

/** What opens over a page of the web is a `popover`, which an older webview leaves on top of it for good. */
private const val SHOWS_THE_WEB = 114

/** Whether the webview of this version, as the system says it, shows the web of the server. */
fun showsTheWeb(webview: String?): Boolean = (webview?.substringBefore('.')?.toIntOrNull() ?: 0) >= SHOWS_THE_WEB
