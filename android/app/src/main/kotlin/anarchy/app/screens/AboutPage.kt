// What the bots know of the person, on a phone (web/src/about): the sentences by subject, the
// documents and what was forgotten. None of it stays in screenshots.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Choice
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Menu
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Tag
import anarchy.shared.contract.Command
import anarchy.shared.contract.Fact
import anarchy.shared.contract.Finding
import anarchy.shared.contract.Findings
import anarchy.shared.contract.KeptFile
import anarchy.shared.contract.MemoryOverview
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.Proposal
import anarchy.shared.contract.Side
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.after
import anarchy.shared.state.answered
import anarchy.shared.state.decided
import anarchy.shared.things.dateOrNull
import anarchy.shared.things.dayLabel
import anarchy.shared.things.dayOfMonthSaid
import anarchy.shared.things.endingOf
import anarchy.shared.things.field
import anarchy.shared.things.fileSize
import anarchy.shared.things.monthSaid
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonPrimitive
import java.time.LocalDate

/** How long the way back from forgetting stays in sight. */
private const val UNDO_STAYS_MS = 8_000L

/** How many of the latest days of the diary are shown, and how far back they are looked for. */
private const val DIARY_SHOWN = 3
private const val DIARY_DAYS = 30L

private val SUBJECTS = listOf("family", "way", "home", "work", "health", "money", "other")

internal fun PageWords.subject(of: String): String =
    when (of) {
        "family" -> about_subjects_family
        "way" -> about_subjects_way
        "home" -> about_subjects_home
        "work" -> about_subjects_work
        "health" -> about_subjects_health
        "money" -> about_subjects_money
        else -> about_subjects_other
    }

@Composable
fun AboutScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    Secret(activity)
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val today = LocalDate.now()
    var part by rememberSaveable { mutableStateOf("known") }
    var searching by rememberSaveable { mutableStateOf(false) }
    var words by rememberSaveable { mutableStateOf("") }
    var importing by rememberSaveable { mutableStateOf(false) }
    var correcting by remember { mutableStateOf<Fact?>(null) }
    var menu by remember { mutableStateOf<Fact?>(null) }
    var gone by remember { mutableStateOf<String?>(null) }
    val known = PageQuestions.facts(false)
    val archive = PageQuestions.facts(true)
    val documents = PageQuestions.things("document")
    val diary = PageQuestions.diary(today.minusDays(DIARY_DAYS).toString())
    LaunchedEffect(state.workspace?.memoryRev) {
        activity.graph.tell {
            read(known)
            read(archive)
            read(PageQuestions.memory)
            read(PageQuestions.findings)
        }
    }
    LaunchedEffect(state.workspace?.itemsRev) {
        activity.graph.tell {
            read(documents)
            read(PageQuestions.documentFiles)
            read(diary)
        }
    }
    LaunchedEffect(gone) {
        if (gone != null) {
            delay(UNDO_STAYS_MS)
            gone = null
        }
    }
    val wanted = if (searching) words.trim().lowercase() else ""

    fun holds(vararg said: String?) = said.any { it != null && it.lowercase().contains(wanted) }

    fun factsOf(
        name: String,
        archived: Boolean,
    ): List<Fact>? =
        state
            .readAs(name, ListSerializer(Fact.serializer()))
            ?.after(state.writes, archived)
            ?.filter { wanted.isEmpty() || holds(it.text, it.former?.text, pages.subject(it.subject)) }

    val facts = remember(state.read[known.name], state.writes, wanted) { factsOf(known.name, false) }
    val forgotten = remember(state.read[archive.name], state.writes, wanted) { factsOf(archive.name, true) }
    val kept =
        remember(state.read[documents.name], state.writes, wanted) {
            state.things(documents.name).filter { it.kind == "document" && holds(it.title) }
        }
    val files =
        remember(state.read[PageQuestions.documentFiles.name]) {
            state.readAs(PageQuestions.documentFiles.name, ListSerializer(KeptFile.serializer())).orEmpty().associateBy { it.itemId }
        }
    val adding = rememberAdding(activity) { name, body -> keepDocument(name, body) }
    val revealed = remember { mutableStateMapOf<String, String>() }

    fun write(command: Command) = activity.graph.tell { write(command) }

    fun forget(id: String) {
        write(PageCommands.removeMemoryNote(id))
        gone = id
    }

    fun origin(fact: Fact): String = originOf(fact, w, pages, state, today)

    val actions =
        @Composable {
            IconButton(Icons.search, pages.about_search, {
                searching = !searching
                words = ""
            }, Modifier.testTag("searchAbout"), size = 44.dp)
            if (part == "documents" && state.participates) AddButton(pages.about_keepDocument, "keepDocument", adding.choose)
        }
    PageList(activity, state, way, "sobre", "about", actions, 10) {
        item {
            val parts = listOf("known" to pages.about_known, "documents" to pages.about_documents, "forgotten" to pages.about_forgotten)
            Segmented(pages.about_parts, parts, part, { part = it })
        }
        if (searching) item { Field(words, { words = it }, pages.about_searchFor, leading = Icons.search) }
        gone?.let { id ->
            item {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    Say(pages.about_forgot, Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite })
                    Button(pages.things_undo, {
                        write(PageCommands.restoreFact(id))
                        gone = null
                    }, look = Look.Quiet, height = 44.dp)
                }
            }
        }
        if (part == "known" && wanted.isEmpty()) questions(activity, state)
        if (wanted.isNotEmpty() && facts?.isEmpty() == true && forgotten?.isEmpty() == true && kept.isEmpty()) {
            item { Say(pages.about_nothingFound, color = colors.muted) }
        }
        if (facts != null && (if (wanted.isEmpty()) part == "known" else facts.isNotEmpty())) {
            if (wanted.isNotEmpty()) item { Heading(pages.about_known) }
            if (facts.isEmpty() && wanted.isEmpty()) item { Say(pages.about_nothingKnown, color = colors.muted) }
            SUBJECTS.forEach { subject ->
                val of = facts.filter { it.subject == subject }
                if (of.isNotEmpty()) {
                    item(key = "subject-$subject") {
                        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                            Heading(pages.subject(subject))
                            Card {
                                of.forEach { fact ->
                                    FactRow(
                                        pages,
                                        fact,
                                        origin(fact),
                                        { write(PageCommands.pinFact(fact.id, !fact.pinned)) },
                                    ) { menu = fact }
                                }
                            }
                        }
                    }
                }
            }
        }
        if (if (wanted.isEmpty()) part == "documents" else kept.isNotEmpty()) {
            if (wanted.isNotEmpty()) item { Heading(pages.about_documents) }
            if (adding.busy) item { Say(pages.about_keeping, size = LetterSizes.s13, color = colors.muted) }
            item { Failure(adding.failure.let { if (it == "offline") w.pill_offline else w.refusal[it] ?: it }) }
            if (kept.isEmpty()) item { Say(pages.about_noDocuments, color = colors.muted) }
            kept.forEach { item ->
                item(key = "document-${item.id}") {
                    val file = files[item.id]
                    val ends = endingOf(item)
                    val expires = dateOrNull(item.field("expires").ifEmpty { null })
                    val number = revealed[item.id]
                    val said =
                        listOfNotNull(
                            number?.let(pages::about_numberIs) ?: ends?.let(pages::about_numberEnds),
                            expires?.let {
                                val day = w.dayOfMonthSaid(it)
                                if (it.isBefore(today)) pages.about_expired(day) else pages.about_expires(day)
                            },
                            file
                                ?.takeIf { ends == null && expires == null }
                                ?.let { "${kindOf(pages, it)}, ${w.fileSize(it.bytes)}" },
                        )
                    val open = file?.let { { openKept(activity, "/documents/${item.id}", it.name) } }
                    Card(Modifier.then(if (open == null) Modifier else Modifier.clickable(role = Role.Button, onClick = open))) {
                        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                            Icon(
                                if (ends != null) {
                                    Icons.contact
                                } else if (expires != null) {
                                    Icons.calendarClock
                                } else {
                                    Icons.fileText
                                },
                                colors.muted,
                                size = 24.dp,
                            )
                            Column(Modifier.weight(1f)) {
                                Say(item.title, weight = FontWeight.SemiBold, lines = 2)
                                if (said.isNotEmpty()) Say(said.joinToString(". "), size = LetterSizes.s13, color = colors.muted)
                            }
                            if (ends != null) {
                                IconButton(Icons.eye, pages.about_showNumber(item.title), {
                                    if (revealed.remove(item.id) == null) {
                                        activity.graph.tell {
                                            ask(PageCommands.revealItemField(item.id, "number")) { reply ->
                                                (reply.body["revealed"] as? JsonPrimitive)?.let { revealed[item.id] = it.content }
                                            }
                                        }
                                    }
                                }, size = 44.dp)
                            }
                        }
                    }
                }
            }
        }
        if (forgotten != null && (if (wanted.isEmpty()) part == "forgotten" else forgotten.isNotEmpty())) {
            if (wanted.isEmpty()) {
                item { Say(pages.about_forgottenNote, size = LetterSizes.s13, color = colors.muted) }
                if (forgotten.isEmpty()) item { Say(pages.about_nothingForgotten, color = colors.muted) }
            } else {
                item { Heading(pages.about_forgotten) }
            }
            forgotten.forEach { fact ->
                item(key = "forgotten-${fact.id}") {
                    Card {
                        Say(fact.text, weight = FontWeight.SemiBold)
                        Say(pages.about_unusedSince(w.monthSaid(fact.usedAt, today)), size = LetterSizes.s13, color = colors.muted)
                        Button(
                            pages.about_bringBack,
                            { write(PageCommands.restoreFact(fact.id)) },
                            Modifier.semantics { contentDescription = "${pages.about_bringBack}: ${fact.text}" },
                            height = 44.dp,
                        )
                    }
                }
            }
        }
        if (part == "known" && wanted.isEmpty()) {
            val days =
                state
                    .things(diary.name)
                    .filter { it.kind == "diary" }
                    .sortedByDescending { it.day.orEmpty() }
                    .take(DIARY_SHOWN)
            if (days.isNotEmpty()) {
                item {
                    Card {
                        Say(pages.about_diary, size = LetterSizes.s16, weight = FontWeight.SemiBold)
                        days.forEach { day ->
                            Column(Modifier.fillMaxWidth().heightIn(min = 44.dp)) {
                                Say(day.title, lines = 3)
                                dateOrNull(day.day)?.let {
                                    Say(dayLabel(w, pages, it, today), size = LetterSizes.s13, color = colors.muted)
                                }
                            }
                        }
                    }
                }
            }
            if (state.participates) {
                item { Button(pages.about_bring, { importing = true }, Modifier.fillMaxWidth().testTag("bring")) }
            }
        }
    }
    menu?.let { fact ->
        val choices =
            listOfNotNull(
                Choice(pages.about_thatsIt, Icons.check) { write(PageCommands.confirmFact(fact.id)) }.takeIf { !fact.confirmed },
                Choice(pages.about_correct, Icons.pencil) { correcting = fact },
                Choice(if (fact.pinned) pages.about_stopRemembering else pages.about_remember, Icons.pin) {
                    write(PageCommands.pinFact(fact.id, !fact.pinned))
                },
                fact.conversation?.let { source ->
                    Choice(pages.about_seeConversation, Icons.messageCircle) { way.go(Place.Chat(source.id)) }
                },
                Choice(pages.about_forget, Icons.trash, danger = true) { forget(fact.id) },
            )
        Menu(fact.text, choices, { menu = null }) {
            Say(fact.text, size = LetterSizes.s18, weight = FontWeight.SemiBold)
            Say(origin(fact), size = LetterSizes.s13, color = colors.muted)
        }
    }
    correcting?.let { fact ->
        CorrectSheet(activity, fact, facts.orEmpty(), { forget(fact.id) }) { correcting = null }
    }
    if (importing) ImportSheet(activity, state) { importing = false }
}

@Composable
private fun FactRow(
    pages: PageWords,
    fact: Fact,
    origin: String,
    pin: () -> Unit,
    more: () -> Unit,
) {
    val colors = LocalColors.current
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f).heightIn(min = 52.dp), Arrangement.spacedBy(2.dp, Alignment.CenterVertically)) {
            Say(fact.text, size = LetterSizes.s16)
            Say(origin, size = LetterSizes.s13, color = colors.muted)
            if (!fact.confirmed) Tag(pages.about_supposed, "yellow")
        }
        if (fact.pinned) IconButton(Icons.pin, pages.about_pinned(fact.text), pin, size = 44.dp)
        IconButton(Icons.ellipsis, pages.about_more(fact.text), more, size = 44.dp)
    }
}

/** What waits for an answer: what a bot would keep, and what repeats or clashes. */
private fun LazyListScope.questions(
    activity: MainActivity,
    state: TeamState,
) {
    val overview = state.readAs(PageQuestions.memory.name, MemoryOverview.serializer())
    val proposals =
        overview
            ?.proposals
            .orEmpty()
            .answered(state.writes)
            .filter { it.origin != "imported" }
    proposals.forEach { proposal ->
        item(key = "proposal-${proposal.id}") { ProposalAsked(activity, state, proposal) }
    }
    val findings = state.readAs(PageQuestions.findings.name, Findings.serializer())?.list.orEmpty()
    findings.decided(state.writes).forEach { finding ->
        item(key = "finding-${finding.id}") { FindingAsked(activity, state, finding) }
    }
}

@Composable
private fun ProposalAsked(
    activity: MainActivity,
    state: TeamState,
    proposal: Proposal,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    val bot = state.agent(proposal.agentId)

    fun answer(keep: Boolean) = activity.graph.tell { write(PageCommands.answerProposal(proposal.id, keep, everyone = keep)) }

    Card(edge = colors.orange) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            BotFace(bot.shape, colors.named(bot.color), size = 44.dp)
            Column(Modifier.weight(1f)) {
                Say(proposal.title ?: pages.about_mayRemember, size = LetterSizes.s16, weight = FontWeight.SemiBold)
                Say(proposal.text)
            }
        }
        if (state.participates) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                Button(pages.about_no, { answer(false) }, Modifier.weight(1f))
                Button(pages.about_yes, { answer(true) }, Modifier.weight(1f), Look.Strong)
            }
        }
    }
}

@Composable
private fun FindingAsked(
    activity: MainActivity,
    state: TeamState,
    finding: Finding,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val today = LocalDate.now()
    val clash = finding.kind == "clash"
    // Both are sentences kept, so that one of them may be chosen or the two become one.
    val kept = finding.one.noteId != null && finding.other.noteId != null

    fun decide(verdict: String) = activity.graph.tell { write(PageCommands.answerFinding(finding.id, verdict)) }

    fun from(side: Side): String? {
        if (side.noteId == null) return pages.about_rules(state.agent(side.agentId).name)
        val origin = side.origin ?: return null
        val at = side.at ?: return null
        return originOf(Fact(id = side.noteId, text = side.text, origin = origin, at = at, agentId = side.agentId), w, pages, state, today)
    }

    Card {
        Say(if (clash) pages.about_which else pages.about_joinThese, size = LetterSizes.s16, weight = FontWeight.SemiBold)
        listOf(finding.one to "one", finding.other to "other").forEach { (side, verdict) ->
            val choose = if (clash && kept && state.participates) Modifier.clickable(role = Role.Button) { decide(verdict) } else Modifier
            Column(Modifier.fillMaxWidth().heightIn(min = 52.dp).then(choose), Arrangement.Center) {
                Say(side.text, weight = FontWeight.SemiBold)
                from(side)?.let { Say(it, size = LetterSizes.s13, color = colors.muted) }
            }
        }
        if (!state.participates) return@Card
        if (clash) {
            Button(pages.about_both, { decide("neither") }, look = Look.Quiet, height = 44.dp)
        } else {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                Button(pages.about_leave, { decide("neither") }, Modifier.weight(1f))
                if (kept) Button(pages.about_join, { decide("join") }, Modifier.weight(1f), Look.Strong)
            }
        }
    }
}

/** Where a sentence came from, or what it was before (web/src/about/origin.ts). */
private fun originOf(
    fact: Fact,
    w: Words,
    pages: PageWords,
    state: TeamState,
    today: LocalDate,
): String {
    fact.former?.let { return pages.about_wasUntil(it.text, w.monthSaid(it.until, today)) }
    return when (fact.origin) {
        "told" -> pages.about_told(w.monthSaid(fact.at, today))
        "calendar" -> pages.about_fromCalendar
        "correction" -> pages.about_fromCorrections
        "document" -> pages.about_fromDocument
        "imported" -> pages.about_imported
        else -> pages.about_noticed(state.agent(fact.agentId).name, "")
    }
}

private fun kindOf(
    pages: PageWords,
    file: KeptFile,
): String =
    when {
        file.extension == "pdf" -> "PDF"
        file.kind == "image" -> pages.about_image
        file.kind == "text" -> pages.about_textFile
        else -> pages.about_file
    }
