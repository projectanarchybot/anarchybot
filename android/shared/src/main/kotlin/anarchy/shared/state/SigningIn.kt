// Coming in through the account, from the password to the server: what the screens of a telephone
// show of it. It lives with the process, so that turning the phone or looking at the e-mail loses
// nothing, and the token is kept, so that neither does the app being closed.
package anarchy.shared.state

import anarchy.shared.cache.Signed
import anarchy.shared.link.Account
import anarchy.shared.link.Computer
import anarchy.shared.link.Door
import anarchy.shared.link.Said
import anarchy.shared.link.Server
import anarchy.shared.link.Standing
import anarchy.shared.link.Why
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What the app keeps of the account. */
interface Vault {
    fun signed(): Signed?

    fun sign(signed: Signed?)
}

sealed interface Problem {
    class Failed(
        val why: Why,
        /** Seconds to wait, when there were too many tries. */
        val wait: Long = 0,
    ) : Problem

    /** On a device already in, the answer was that this was not the person. */
    data object Refused : Problem

    /** The wait ended with no answer. */
    data object Over : Problem
}

sealed interface Step {
    /** The e-mail and the password. */
    data class Form(
        val email: String = "",
        val problem: Problem? = null,
        val busy: Boolean = false,
    ) : Step

    /** Signed in, and the computers are being asked for. */
    data object Looking : Step

    /** More than one computer, none yet, or one that is off. `opening` is the one being opened. */
    data class Choose(
        val computers: List<Computer>,
        val opening: Long? = null,
        val problem: Problem? = null,
    ) : Step

    /** Waiting for the person to say it is them, in the e-mail (`byMail`) or on a device already in. */
    data class Waiting(
        val computer: String,
        val email: String,
        val byMail: Boolean,
    ) : Step
}

/** How often the home is asked, how often the site, and how often the computers. */
class Pauses(
    val door: Long = 2_000,
    val mail: Long = 5_000,
    val list: Long = 5_000,
)

class SigningIn(
    private val account: Account,
    private val vault: Vault,
    private val door: (Server) -> Door,
    private val scope: CoroutineScope,
    private val enter: (Server) -> Unit,
    private val pauses: Pauses = Pauses(),
    private val away: CoroutineDispatcher = Dispatchers.IO,
) {
    private val mutable = MutableStateFlow<Step>(Step.Form())
    val step: StateFlow<Step> = mutable.asStateFlow()

    private var job: Job? = null

    /** Whoever signed in before and did not get to a server goes on from where they were. */
    fun resume() {
        if (vault.signed() == null || job?.isActive == true) return
        work { look() }
    }

    /** The server no longer knows this device: the account of before is let go of, unless one is coming in. */
    fun expired() {
        if (job?.isActive != true) vault.sign(null)
    }

    fun signIn(
        email: String,
        password: String,
    ) {
        work {
            mutable.value = Step.Form(email, busy = true)
            when (val said = asked { account.signIn(email, password) }) {
                is Said.Got -> {
                    vault.sign(Signed(said.value, email.trim()))
                    look()
                }
                is Said.Failed -> mutable.value = Step.Form(email, Problem.Failed(said.why, said.wait))
            }
        }
    }

    fun choose(computer: Computer) {
        val from = mutable.value as? Step.Choose ?: return
        work {
            mutable.value = from.copy(opening = computer.id, problem = null)
            open(computer, from.computers)
        }
    }

    /** "Cancelar" of the wait: back to the computers, or out of the account when there is no choice to make. */
    fun cancel() {
        val signed = vault.signed()
        job?.cancel()
        if (computers.size > 1) {
            work { look() }
        } else {
            forget()
            signed?.let { scope.launch(away) { account.signOut(it.token) } }
            mutable.value = Step.Form(signed?.email.orEmpty())
        }
    }

    /** The person left the server or was put out of it: nothing of the account stays. */
    fun forget() {
        job?.cancel()
        computers = emptyList()
        vault.sign(null)
        mutable.value = Step.Form()
    }

    private var computers = emptyList<Computer>()

    private fun work(deed: suspend () -> Unit) {
        job?.cancel()
        job = scope.launch { deed() }
    }

    private suspend fun <T> asked(ask: () -> T): T = withContext(away) { ask() }

    /**
     * Asks for the computers until there is one to open or the person chooses: a single one that is
     * on opens by itself, and what is off or missing shows up as it comes.
     */
    private suspend fun look(problem: Problem? = null) {
        if (mutable.value !is Step.Choose) mutable.value = Step.Looking
        var seen = problem
        while (true) {
            val signed = vault.signed() ?: return
            when (val said = asked { account.computers(signed.token) }) {
                is Said.Got -> {
                    computers = said.value
                    val only = said.value.singleOrNull()
                    if (only != null && only.online && seen == null) {
                        open(only, said.value)
                        return
                    }
                    mutable.value = Step.Choose(said.value, problem = seen)
                    // What was said stays on the screen; the next list opens by itself again.
                    if (only == null || !only.online) seen = null
                }
                is Said.Failed -> {
                    if (said.why == Why.SignedOut) return signedOut()
                    mutable.value = Step.Choose(computers, problem = Problem.Failed(said.why, said.wait))
                }
            }
            delay(pauses.list)
        }
    }

    private suspend fun open(
        computer: Computer,
        all: List<Computer>,
    ) {
        computers = all
        val signed = vault.signed() ?: return
        val server =
            Server(computer.address, "", computer = computer.id, label = computer.label, house = computer.house)
        val door = door(server)
        val ticket =
            when (val said = asked { account.ticket(signed.token, computer.id) }) {
                is Said.Got -> said.value
                is Said.Failed -> {
                    if (said.why == Why.SignedOut) return signedOut()
                    return back(Problem.Failed(said.why, said.wait))
                }
            }
        var standing = asked { door.arrive(server, ticket) }
        var mailAt = 0L
        var waited = 0L
        while (true) {
            when (val now = standing) {
                is Standing.In -> return entered(now.server)
                Standing.Refused -> return back(Problem.Refused)
                Standing.Over -> return back(Problem.Over)
                // Before anything was heard from the home, there is no wait to go on with.
                Standing.Unreachable -> return back(Problem.Failed(Why.Away))
                is Standing.Waits -> {
                    mutable.value = Step.Waiting(now.computer.ifEmpty { computer.label }, signed.email, now.byMail)
                    if (now.byMail && waited >= mailAt) {
                        mailAt = waited + pauses.mail
                        val said = asked { account.sure(signed.token, computer.id) }
                        val sure = (said as? Said.Got)?.value?.ticket
                        if (sure != null) {
                            val answer = asked { door.arrive(server, sure) }
                            if (answer is Standing.In) return entered(answer.server)
                        }
                    }
                    delay(pauses.door)
                    waited += pauses.door
                    // A home not reached for a moment is asked again; the wait ends there by itself.
                    val next = asked { door.stands(server, now.held) }
                    standing = if (next == Standing.Unreachable) now else next
                }
            }
        }
    }

    private fun entered(server: Server) {
        mutable.value = Step.Form()
        enter(server)
    }

    private suspend fun back(problem: Problem) {
        // Whoever was said not to be the person starts over, from the password.
        if (problem == Problem.Refused) {
            val email = vault.signed()?.email.orEmpty()
            vault.sign(null)
            computers = emptyList()
            mutable.value = Step.Form(email, problem)
        } else {
            mutable.value = Step.Choose(computers, problem = problem)
            look(problem)
        }
    }

    private fun signedOut() {
        val email = vault.signed()?.email.orEmpty()
        vault.sign(null)
        mutable.value = Step.Form(email, Problem.Failed(Why.SignedOut))
    }
}
