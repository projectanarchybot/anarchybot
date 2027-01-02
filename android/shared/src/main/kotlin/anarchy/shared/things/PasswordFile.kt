// The passwords in the file that Chrome, Edge, Firefox or Safari exports, one for each site and name
// (web/src/sites/csv.ts): read here, so that only what the person picks is sent.
package anarchy.shared.things

import anarchy.shared.contract.Brought
import java.net.URI

private val BANK = Regex("banco|bank|itau|bradesco|santander|caixa\\.|sicredi|sicoob|btgpactual|(^|\\.)bb\\.com|paypal|wise\\.com")

/** Banks are left to be chosen one by one. */
fun isBank(site: String) = BANK.containsMatchIn(site)

/** The rows of a file of values split by commas, with quotes around the ones that need them. */
private fun csvRows(text: String): List<List<String>> {
    val all = mutableListOf<List<String>>()
    var row = mutableListOf<String>()
    val cell = StringBuilder()
    var quoted = false
    var at = 0

    fun close() {
        row.add(cell.toString())
        cell.clear()
    }
    while (at < text.length) {
        val one = text[at]
        when {
            quoted && one != '"' -> cell.append(one)
            quoted && text.getOrNull(at + 1) == '"' -> cell.append(text[at++])
            quoted -> quoted = false
            one == '"' -> quoted = true
            one == ',' -> close()
            one == '\n' -> {
                close()
                all.add(row)
                row = mutableListOf()
            }

            one != '\r' -> cell.append(one)
        }
        at++
    }
    if (cell.isNotEmpty() || row.isNotEmpty()) {
        close()
        all.add(row)
    }
    return all
}

/** The address as the screens say it, or nothing where a password would travel unprotected. */
private fun hostOf(address: String): String? {
    val url = runCatching { URI(address.trim()) }.getOrNull() ?: return null
    val host = url.host ?: return null
    val local = host == "localhost" || host == "127.0.0.1"
    val scheme = url.scheme?.lowercase()
    if (scheme != "https" && !(scheme == "http" && local)) return null
    val port = url.port.takeIf { it >= 0 && it != if (scheme == "https") 443 else 80 }
    val shown = (if (port == null) host else "$host:$port").lowercase().removePrefix("www.")
    return if (local) "$scheme://$shown" else shown
}

/** Nothing where the file is none of those. */
fun passwordsIn(text: String): List<Brought>? {
    val rows = csvRows(text.removePrefix("\uFEFF"))
    val names = rows.firstOrNull().orEmpty().map { it.trim().lowercase() }
    val address = names.indexOf("url")
    val user = names.indexOf("username")
    val password = names.indexOf("password")
    if (address < 0 || user < 0 || password < 0) return null
    val found = LinkedHashMap<String, Brought>()
    for (line in rows.drop(1)) {
        val site = hostOf(line.getOrNull(address).orEmpty()) ?: continue
        val secret = line.getOrNull(password)?.takeIf { it.isNotEmpty() } ?: continue
        val name = line.getOrNull(user).orEmpty()
        found["$site\n$name"] = Brought(site, name, secret)
    }
    return found.values.toList()
}
