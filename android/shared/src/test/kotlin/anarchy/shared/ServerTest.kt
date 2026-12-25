// The client of the app against the real server with the imitated engine, as the End to end workflow has it.
// ANARCHY_ORIGIN and ANARCHY_CODE say where it is.
package anarchy.shared

import anarchy.shared.contract.AccountLimit
import anarchy.shared.contract.Arrangement
import anarchy.shared.contract.Automation
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Flow
import anarchy.shared.contract.Home
import anarchy.shared.contract.KindCount
import anarchy.shared.contract.ListChange
import anarchy.shared.contract.Listed
import anarchy.shared.contract.MoneyOfMonth
import anarchy.shared.contract.MonthUsage
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.PathStep
import anarchy.shared.contract.People
import anarchy.shared.contract.Routine
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.SettingsCommands
import anarchy.shared.contract.Workspace
import anarchy.shared.link.Address
import anarchy.shared.link.Door
import anarchy.shared.link.Entry
import anarchy.shared.link.LinkState
import anarchy.shared.link.Server
import anarchy.shared.link.addressOf
import anarchy.shared.state.Kept
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.Session
import anarchy.shared.state.Store
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.things.newAutomation
import anarchy.shared.things.newRoutine
import anarchy.shared.things.planOf
import anarchy.shared.things.stepsOf
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.time.LocalDate
import java.time.YearMonth

private const val PATIENCE_MS = 30_000L

internal class Memory : Store {
    private val waiting = mutableListOf<Command>()

    override fun load() = Kept(null, null, emptyList(), null, emptyMap())

    override fun keep(workspace: Workspace) = Unit

    override fun keep(home: Home) = Unit

    override fun keep(conversation: Conversation) = Unit

    override fun keep(order: Arrangement) = Unit

    override fun keep(
        name: String,
        read: JsonElement,
    ) = Unit

    override fun keepOnly(conversationIds: Set<String>) = Unit

    override fun erase() = waiting.clear()

    override fun all() = waiting.toList()

    override fun put(command: Command) {
        if (waiting.none { it.key == command.key }) waiting.add(command)
    }

    override fun remove(command: Command) {
        waiting.removeAll { it.key == command.key }
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class ServerTest {
    private val one = Dispatchers.Default.limitedParallelism(1)
    private val scope = CoroutineScope(SupervisorJob() + one)

    private suspend fun Session.until(
        what: String,
        holds: (TeamState) -> Boolean,
    ): TeamState =
        runCatching { withTimeout(PATIENCE_MS) { state.first(holds) } }
            .getOrElse { throw AssertionError("never $what; last: ${state.value}", it) }

    private suspend fun <T> Session.run(deed: Session.() -> T): T = withContext(one) { deed() }

    private fun TeamState.answer(id: String) =
        conversations[id]
            ?.messages
            ?.lastOrNull { it.agentId != null && !it.open }
            ?.text
            ?.trim()

    private val address = addressOf(requireNotNull(System.getenv("ANARCHY_ORIGIN")) { "set ANARCHY_ORIGIN" }) as Address.Good
    private val code = requireNotNull(System.getenv("ANARCHY_CODE")) { "set ANARCHY_CODE" }
    private val door = Door("anarchy-android (Android; test)")

    private suspend fun joined(server: Server): Session {
        val session = Session(door, server, Memory(), scope, "America/Sao_Paulo")
        session.run { start() }
        session.until("online") { it.link == LinkState.Online && it.workspace != null }
        return session
    }

    @Test
    fun theAppTalksWithTheRealServer(): Unit =
        runBlocking {
            assertEquals(Entry.Wrong, door.enter(address, if (code == "000000") "000001" else "000000"))
            val server = (door.enter(address, code) as Entry.In).server
            val session = joined(server)
            try {
                var refused: String? = "unanswered"
                session.run { addBot("Nina", "Ajuda no dia", "arch", "orange") { refused = it } }
                val bot = session.until("with a bot") { state -> state.bots.any { it.name == "Nina" } }.bots.first()
                assertNull(refused)

                val talk = session.run { create(listOf(bot.id), "echo bom dia") }
                session.until("answered") { it.answer(talk) == "bom dia" }

                session.run { send(talk, "use bash make") }
                val request =
                    session
                        .until("asked") { it.workspace?.requests?.isNotEmpty() == true }
                        .workspace!!
                        .requests
                        .single()
                session.run { answer(request.approval.id, "once") }
                session.until("allowed") { it.answer(talk) == "yes" && it.workspace?.requests?.isEmpty() == true }

                session.run { send(talk, "slow") }
                session.until("answering") {
                    it.conversations[talk]
                        ?.messages
                        ?.last()
                        ?.text
                        ?.startsWith("..") == true
                }
                session.run { stop(talk, bot.id) }
                session.until("stopped") { state ->
                    state.conversations[talk]
                        ?.messages
                        ?.last()
                        ?.open == false
                }

                // Falling and coming back loses and repeats nothing; what was written meanwhile goes once.
                session.run { stop() }
                session.run { send(talk, "echo depois") }
                session.run { start() }
                val back = session.until("back") { it.answer(talk) == "depois" && it.queued.isEmpty() }
                val said =
                    back.conversations[talk]!!
                        .messages
                        .filter { it.agentId == null }
                        .map { it.text }
                assertEquals(listOf("echo bom dia", "use bash make", "slow", "echo depois"), said)

                thePagesAreAnswered(session)

                session.run { attach(talk, listOf("nota.txt" to "uma nota".toByteArray().toRequestBody())) }
                // The server may tell of the file before it answers who sent it.
                session.until("attached") { state ->
                    state.conversations[talk]?.attachments?.any { it.name == "nota.txt" } == true && state.sending.isEmpty()
                }
            } finally {
                session.run { stop() }
                scope.cancel()
            }
        }

    /** What the pages write and read is taken and answered by the server as the app reads it. */
    private suspend fun thePagesAreAnswered(session: Session) {
        val entry =
            buildJsonObject {
                put("id", newId())
                put("version", 0)
                put("kind", "entry")
                put("title", "Café")
                put("list", "Mercado")
            }
        session.run {
            write(Commands.saveItem(entry))
            read(PageQuestions.lists)
            read(PageQuestions.things("entry", "Mercado"))
            read(PageQuestions.changes("entry", "Mercado"))
        }
        val read =
            session.until("read what was noted") { state ->
                state.denied == null &&
                    state.things("things:entry:Mercado").any { it.title == "Café" } &&
                    "itemLists" in state.read &&
                    "changes:entry:Mercado" in state.read
            }
        val counted = read.readAs("itemLists", ListSerializer(KindCount.serializer()))
        assertEquals(listOf("Mercado"), counted.orEmpty().filter { it.kind == "entry" }.map { it.list })
        val changes = read.readAs("changes:entry:Mercado", ListSerializer(ListChange.serializer()))
        assertEquals(
            "added",
            changes
                .orEmpty()
                .single()
                .what,
        )
        thePagesOfTheLifeAreAnswered(session)
        theRoutinesAreAnswered(session)
    }

    private suspend fun thePagesOfTheLifeAreAnswered(session: Session) {
        val spent =
            buildJsonObject {
                put("id", newId())
                put("version", 0)
                put("kind", "expense")
                put("title", "Padaria")
                put(
                    "data",
                    buildJsonObject {
                        put(
                            "amount",
                            buildJsonObject {
                                put("cents", 1250)
                                put("currency", "BRL")
                            },
                        )
                    },
                )
                put("date", LocalDate.now().toString())
            }
        val month = PageQuestions.money(YearMonth.now().toString())
        val asked =
            listOf(
                month,
                PageQuestions.facts(false),
                PageQuestions.memory,
                PageQuestions.findings,
                PageQuestions.documentFiles,
                PageQuestions.files,
                PageQuestions.mailAccounts,
            )
        session.run {
            write(Commands.saveItem(spent))
            asked.forEach(::read)
            write(PageCommands.putFileFolder(newId(), "Contas"))
        }
        val read =
            session.until("read the pages of the life") { state ->
                state.denied == null && asked.all { it.name in state.read }
            }
        val money = read.readAs(month.name, MoneyOfMonth.serializer())
        assertEquals(1250L, money?.months?.firstOrNull()?.total)
    }

    private suspend fun theRoutinesAreAnswered(session: Session) {
        val bot =
            session.state.value.bots
                .first()
        val routine = newRoutine(newId(), "America/Sao_Paulo").copy(name = "Resumo", agentId = bot.id, task = "echo resumo")
        session.run {
            write(PageCommands.putRoutine(planOf(routine)))
            read(PageQuestions.routines)
            read(PageQuestions.waits)
            read(PageQuestions.flows)
        }
        val read =
            session.until("read the routines") { state ->
                state.denied == null && listOf("routines", "waits", "flows").all { it in state.read }
            }
        val kept =
            read
                .readAs("routines", Listed.serializer(Routine.serializer()))
                ?.list
                .orEmpty()
                .single()
        assertEquals(planOf(routine), planOf(kept))
        theAutomationsAreAnswered(session, bot.id)
    }

    private suspend fun theAutomationsAreAnswered(
        session: Session,
        bot: String,
    ) {
        val automation =
            newAutomation(newId()).copy(
                name = "Avisar",
                missing =
                    buildJsonObject {
                        put("every", "week")
                        put("day", 5)
                        put("hour", 9)
                    },
                steps = listOf(PathStep(agentId = bot, task = "echo chegou")),
            )
        val steps = listOf(PathStep(agentId = bot, task = "echo um"), PathStep(task = "conferir"))
        val flow = newId()
        session.run {
            write(PageCommands.putAutomation(planOf(automation)))
            write(PageCommands.putFlow(flow, "Viagem", stepsOf(steps)))
            read(PageQuestions.automations)
            read(PageQuestions.flows)
        }
        val read =
            session.until("read the automations and the flows") { state ->
                state.denied == null &&
                    "automations" in state.read &&
                    state.readAs("flows", ListSerializer(Flow.serializer())).orEmpty().isNotEmpty()
            }
        val kept =
            read
                .readAs("automations", Listed.serializer(Automation.serializer()))
                ?.list
                .orEmpty()
                .single()
        assertEquals(planOf(automation), planOf(kept))
        assertEquals(
            steps,
            read
                .readAs("flows", ListSerializer(Flow.serializer()))
                .orEmpty()
                .single()
                .steps,
        )
        theSettingsAreAnswered(session)
    }

    private suspend fun theSettingsAreAnswered(session: Session) {
        val month = YearMonth.now().toString()
        val usage = PageQuestions.usage(month, 0)
        val asked = listOf(usage, PageQuestions.accountLimits, PageQuestions.people)
        session.run {
            ask(SettingsCommands.setLimit(20.0)) { read(PageQuestions.settings) }
            asked.forEach(::read)
        }
        val read =
            session.until("read the settings") { state ->
                state.denied == null && (asked.map { it.name } + "settings").all { it in state.read }
            }
        assertEquals(20.0, read.readAs("settings", ServerSettings.serializer())?.limitUsd)
        assertEquals(20.0, read.readAs(usage.name, MonthUsage.serializer())?.limitUsd)
        read.readAs("accountLimits", ListSerializer(AccountLimit.serializer()))
        val people = read.readAs("people", People.serializer())?.people.orEmpty()
        assertEquals(1, people.count { it.role == "owner" })
    }

    @Test
    fun whoOnlyReadsIsToldNoAndTheAppKnowsIt(): Unit =
        runBlocking {
            val owner = joined((door.enter(address, code) as Entry.In).server)
            var viewer: Session? = null
            try {
                val link = CompletableDeferred<String>()
                owner.run {
                    ask(SettingsCommands.invite("Bia", "viewer")) { link.complete(it.body["link"]!!.jsonPrimitive.content) }
                }
                val token = withTimeout(PATIENCE_MS) { link.await() }.substringAfter("#invite=")
                val joining =
                    Request
                        .Builder()
                        .url("${address.origin}/session")
                        .header("Origin", address.origin)
                        .post("""{"invite":"$token","name":"Bia"}""".toRequestBody("application/json".toMediaType()))
                        .build()
                val cookie =
                    withContext(Dispatchers.IO) {
                        OkHttpClient().newCall(joining).execute().use { reply ->
                            reply.headers("Set-Cookie").first { it.startsWith("anarchy") }.substringBefore(';')
                        }
                    }

                val reading = joined(Server(address.origin, cookie))
                viewer = reading
                val seen = reading.until("known as one who reads") { it.watches }
                assertEquals(false, seen.owns)

                val refused = CompletableDeferred<String?>()
                reading.run { addBot("Outro", "Ajuda", "arch", "orange") { refused.complete(it) } }
                assertEquals("role", withTimeout(PATIENCE_MS) { refused.await() })
            } finally {
                viewer?.run { stop() }
                owner.run { stop() }
                scope.cancel()
            }
        }
}
