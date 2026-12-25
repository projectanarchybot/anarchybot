// The client of the app against the real server with the imitated engine, as the End to end workflow has it.
// ANARCHY_ORIGIN and ANARCHY_CODE say where it is.
package anarchy.shared

import anarchy.shared.contract.AccountLimit
import anarchy.shared.contract.Arrangement
import anarchy.shared.contract.Automation
import anarchy.shared.contract.AutomationPast
import anarchy.shared.contract.BotCommands
import anarchy.shared.contract.BotDownload
import anarchy.shared.contract.BotPageCommands
import anarchy.shared.contract.BotPeople
import anarchy.shared.contract.BotSource
import anarchy.shared.contract.BotsRead
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Deed
import anarchy.shared.contract.Flow
import anarchy.shared.contract.Frame
import anarchy.shared.contract.Home
import anarchy.shared.contract.KindCount
import anarchy.shared.contract.ListChange
import anarchy.shared.contract.Listed
import anarchy.shared.contract.Made
import anarchy.shared.contract.Missing
import anarchy.shared.contract.MoneyOfMonth
import anarchy.shared.contract.MonthUsage
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.PathStep
import anarchy.shared.contract.People
import anarchy.shared.contract.Routine
import anarchy.shared.contract.RunBack
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.SettingsCommands
import anarchy.shared.contract.Trust
import anarchy.shared.contract.Wire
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
import anarchy.shared.things.Slim
import anarchy.shared.things.newAutomation
import anarchy.shared.things.newRoutine
import anarchy.shared.things.planOf
import anarchy.shared.things.slim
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
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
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
import org.junit.Assert.assertTrue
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
                missing = Missing("week", 5, 9),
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
        thePageOfABotIsAnswered(session, bot, kept)
        theFileOfABotComesBack(session, bot)
    }

    private suspend fun Session.reply(command: Command): Frame.Reply {
        val told = CompletableDeferred<Frame.Reply>()
        run { ask(command) { told.complete(it) } }
        return withTimeout(PATIENCE_MS) { told.await() }.also { assertNull(command.type, it.error) }
    }

    private suspend fun <T> Session.told(
        command: Command,
        field: String,
        serializer: KSerializer<T>,
    ): T = Wire.decodeFromJsonElement(serializer, requireNotNull(reply(command).body[field]) { "no $field" })

    private suspend fun thePageOfABotIsAnswered(
        session: Session,
        bot: String,
        automation: Automation,
    ) {
        val chosen = Trust(areas = mapOf("mail" to "looks", "calendar" to "does"), sites = listOf("example.com"))
        session.reply(BotPageCommands.setTrust(bot, chosen))
        assertEquals(chosen.areas, session.told(BotPageCommands.trust(bot), "trust", Trust.serializer()).areas)
        session.told(BotPageCommands.botPeople(bot), "botPeople", BotPeople.serializer())
        session.told(BotPageCommands.deeds(bot), "deeds", ListSerializer(Deed.serializer()))
        session.told(BotPageCommands.madeBy(bot), "made", ListSerializer(Made.serializer()))
        // Two switches, one after the other without waiting: the second does not lose the first.
        session.run {
            ask(SettingsCommands.setShare("shopping", true))
            ask(SettingsCommands.setShare("bills", true))
        }
        val shares = session.told(SettingsCommands.shares(), "shares", ListSerializer(String.serializer()))
        assertTrue(shares.toString(), shares.containsAll(listOf("shopping", "bills")))
        session.told(PageCommands.automationPast(planOf(automation)), "automationPast", AutomationPast.serializer())
        session.told(PageCommands.automationRuns(automation.id), "automationRuns", ListSerializer(RunBack.serializer()))
    }

    private suspend fun theFileOfABotComesBack(
        session: Session,
        bot: String,
    ) {
        suspend fun fileOf(id: String) = session.told(BotCommands.botFile(listOf(id)), "botDownload", BotDownload.serializer())

        suspend fun read(file: BotDownload): Pair<Slim, BotsRead> {
            val slimmed = slim(BotSource("bot.bot.json", file.text))
            return slimmed to session.told(BotCommands.readBots(listOf(slimmed.source)), "botsRead", BotsRead.serializer())
        }
        val (slimmed, out) = read(fileOf(bot))
        assertNull(out.problem)
        val copy = newId()
        session.reply(BotCommands.acceptBots(listOf(slimmed.kept()), listOf(0), copy))
        session.until("has the bot that came") { state -> state.bots.any { it.id == copy } }
        val again = read(fileOf(copy)).second
        assertEquals(out.bots.map { it.copy(name = "") }, again.bots.map { it.copy(name = "") })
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
