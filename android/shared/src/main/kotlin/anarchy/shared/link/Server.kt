// The server the app is in, however it came into it.
package anarchy.shared.link

/** `origin` and the cookie prove who asks; the rest is of a server entered through the account. */
data class Server(
    val origin: String,
    val cookie: String,
    val print: String? = null,
    /** The computer in the account, which says where it is when that changes. */
    val computer: Long? = null,
    /** What the person calls it there. */
    val label: String = "",
    /** Where it is in the network of its home, as `host:port`. */
    val house: String? = null,
) {
    /**
     * What says which server this is for what is kept on the device: the computer of the account
     * stays the same when its name or its port changes.
     */
    val key: String get() = computer?.let { "account:$it" } ?: origin
}
