// The bots, the groups, the folders and the other subjects, as the list of conversations of a phone
// (web/src/shell/Contacts.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.BotStack
import anarchy.app.ui.Button
import anarchy.app.ui.Count
import anarchy.app.ui.Dots
import anarchy.app.ui.IconButton
import anarchy.app.ui.NameSheet
import anarchy.app.ui.Say
import anarchy.app.ui.comingAt
import anarchy.app.ui.lineOf
import anarchy.shared.contract.Agent
import anarchy.shared.contract.Commands
import anarchy.shared.contract.ConversationSummary
import anarchy.shared.contract.Folder
import anarchy.shared.contract.FolderCommands
import anarchy.shared.generated.DarkPalette
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.LightPalette
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.Mark
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import anarchy.shared.state.inOrder
import anarchy.shared.state.newId
import anarchy.shared.state.stateOf
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

/** The height of the screen from which the scene stands at the top of the menu. */
private val TALL = 700.dp
private val TOP_HEIGHT = 196.dp
private val BAND_HEIGHT = 200.dp
private val FADE = 48.dp
private val HEADER = 52.dp
private const val HALF = 0.5f

/** Where the menu shades to its second colour and back, as in the web. */
private const val SHADED_FROM = 0.5f
private const val SHADED_MOST = 0.88f
private const val SHADED_TO = 0.95f

/** What the list shows, in its order. */
private class Contacts(
    val state: TeamState,
) {
    private val order = state.arranged
    private val all = state.workspace?.conversations.orEmpty()
    private val listed = state.bots.filterNot { it.id in order.hidden }

    /** The folders the person keeps a bot of the list in, with their bots. The assistant stays out. */
    val shelves: List<Pair<Folder, List<Agent>>> =
        state.workspace?.folders.orEmpty().mapNotNull { folder ->
            val inside =
                order.shelved
                    .filter { it.folder == folder.id }
                    .map { it.id }
                    .toSet()
            val bots = listed.filter { it.id != state.assistantId && it.id in inside }
            if (bots.isEmpty()) null else folder to bots
        }
    private val shelved = shelves.flatMap { it.second }.toSet()
    val bots = listed.filterNot { it in shelved }
    val hidden = state.bots.filter { it.id in order.hidden }

    /** The conversation touching a bot opens: its latest one alone. */
    val latest: Map<String, ConversationSummary> =
        state.bots.mapNotNull { bot -> all.find { it.agentIds == listOf(bot.id) }?.let { bot.id to it } }.toMap()

    private val loose = all.filter { it.folderId == null }
    val groups = loose.filter { it.agentIds.size > 1 }.inOrder(order.groups) { it.id }
    val folders = state.workspace?.folders.orEmpty()
    val older = loose.filter { it.agentIds.size <= 1 && it !in latest.values }

    fun inside(folder: Folder) = all.filter { it.folderId == folder.id }

    val pinned =
        order.bots
            .filter { it.pinned }
            .map { it.id }
            .toSet() + order.groups
}

@Composable
fun ChatsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val theme = LocalColors.current
    val contacts = Contacts(state)
    var menu by rememberSaveable(stateSaver = wired(Movable.serializer())) { mutableStateOf<Movable?>(null) }
    var folderIn by rememberSaveable { mutableStateOf<String?>(null) }
    val choices = activity.graph.choices
    val ground = rememberGround(activity, state)
    val list = rememberLazyListState()

    val density = LocalDensity.current
    val window = with(density) { LocalWindowInfo.current.containerSize.let { it.width.toDp() to it.height.toDp() } }
    val insetTop = with(density) { WindowInsets.safeDrawing.getTop(this).toDp() }
    // On a low screen the headings would stand over the sky.
    val sky = ground.shows && ground.choice.way == "top" && window.second >= TALL
    val flowers = flowers(state, ground.scene)
    val top = if (sky) scenePicture(ground, sceneFrame("top"), window.first, TOP_HEIGHT, ground.palette, flowers) else null
    val band =
        if (ground.shows && ground.choice.way != "top") {
            scenePicture(ground, sceneFrame("band"), window.first, BAND_HEIGHT, ground.palette, flowers)
        } else {
            null
        }
    val ink = if (sky) ground.look.ink else ground.palette.ink
    val underSky by remember(sky, insetTop) {
        val reach = with(density) { (TOP_HEIGHT - insetTop).roundToPx() }
        derivedStateOf { sky && list.firstVisibleItemIndex == 0 && list.firstVisibleItemScrollOffset < reach }
    }
    val dark = theme === DarkPalette
    val darkMenu = if (ground.shows) ground.look.light else !dark
    BarIcons(activity, if (underSky) ink.luminance() < HALF else darkMenu, darkMenu, dark)
    val insets = WindowInsets.safeDrawing
    // The height of the first line of the list, kept to place the scene once that line is gone.
    val first = remember { IntArray(1) }

    // Dark on the orange of a count over the menu, as drawn.
    val countInk = if (ground.shows) LightPalette.ink else Color.White

    fun line(
        bot: Agent,
        among: List<Agent>,
    ) = Movable("bot", bot.id, bot.name, contacts.latest[bot.id]?.id, among.filter { it.id != state.assistantId }.map { it.id })

    @Composable
    fun bot(
        bot: Agent,
        among: List<Agent>,
    ) {
        val conversation = contacts.latest[bot.id]
        BotContact(
            state,
            bot,
            conversation,
            pinned = bot.id in contacts.pinned,
            count = countInk,
            options = { menu = line(bot, among) }.takeIf { bot.id != state.assistantId },
        ) { way.go(if (conversation == null) Place.Chat(null, listOf(bot.id)) else Place.Chat(conversation.id)) }
    }

    Box(Modifier.fillMaxSize().semantics { paneTitle = w.conversations }) {
        // A layer of its own: what moves behind the list as it scrolls draws nothing of the list again.
        Spacer(Modifier.matchParentSize().graphicsLayer().menuBehind(ground, list, top, band, insets, first))
        CompositionLocalProvider(LocalColors provides ground.palette) {
            val colors = LocalColors.current
            Column(Modifier.fillMaxSize()) {
                LazyColumn(
                    Modifier.weight(1f).padding(horizontal = 12.dp).testTag("contacts"),
                    list,
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    item {
                        Column {
                            MenuHeader(ink) { way.go(Place.Search) }
                            // What the scene at the top is seen through.
                            Spacer(Modifier.height(if (sky) (TOP_HEIGHT + 8.dp - insetTop - HEADER).coerceAtLeast(8.dp) else 8.dp))
                        }
                    }
                    item { CompositionLocalProvider(LocalColors provides theme) { Line(state) } }
                    item {
                        Heading(w.groupsTitle) {
                            val project = state.workspace?.project
                            if (!state.watches && project != null) {
                                IconButton(Icons.folderPlus, w.newFolder, { folderIn = project.id }, drawn = 16.dp)
                            }
                            if (!state.watches) IconButton(Icons.plus, w.newConversation, { way.go(Place.New()) }, drawn = 16.dp)
                        }
                    }
                    items(contacts.groups, key = { it.id }) { group ->
                        ChannelContact(
                            state,
                            group,
                            pinned = group.id in contacts.pinned,
                            options = { menu = Movable("group", group.id, group.title, group.id, contacts.groups.map { it.id }) },
                        ) { way.go(Place.Chat(group.id)) }
                    }
                    items(contacts.folders, key = { "folder-${it.id}" }) { folder ->
                        FolderCard(folder, contacts.inside(folder)) { way.go(Place.Folder(folder.id)) }
                    }
                    item {
                        Heading(w.apps["agentes"].orEmpty()) {
                            if (!state.watches) IconButton(Icons.plus, w.createBot, { way.go(Place.NewBot) }, drawn = 16.dp)
                        }
                    }
                    if (state.workspace != null && state.bots.isEmpty()) {
                        item { Say(w.app_noBots, Modifier.padding(8.dp), color = colors.muted) }
                    }
                    items(contacts.bots, key = { "bot-${it.id}" }) { bot(it, contacts.bots) }
                    contacts.shelves.forEach { (folder, bots) ->
                        val shut = folder.id in choices.shut
                        item(key = "shelf-${folder.id}") {
                            ShelfHeading(state, folder, bots, shut, countInk) { choices.shut(folder.id, !shut) }
                        }
                        if (!shut) items(bots, key = { "bot-${it.id}" }) { bot(it, bots) }
                    }
                    if (contacts.hidden.isNotEmpty()) {
                        item(key = "hidden") {
                            KeptAway(w.teamCare_hiddenCount(contacts.hidden.size), contacts.hidden.joinToString(", ") { it.name }) {
                                activity.graph.tell { write(Commands.hide(contacts.hidden.map { it.id }, false)) }
                            }
                        }
                    }
                    if (contacts.older.isNotEmpty()) {
                        item { Heading(w.olderSubjects) {} }
                        items(contacts.older, key = { it.id }) { one ->
                            Box(
                                Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 48.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .clickable(role = Role.Button) { way.go(Place.Chat(one.id)) }
                                    .padding(horizontal = 10.dp),
                                Alignment.CenterStart,
                            ) { Say(one.title, color = colors.muted, lines = 2) }
                        }
                    }
                }
                Tabs(way, state.workspace?.requests?.size ?: 0)
            }
        }
    }
    menu?.let { ArrangeMenu(activity, state, it) { menu = null } }
    folderIn?.let { project ->
        NameSheet(w.newFolder, "", { folderIn = null }) { name ->
            activity.graph.tell { write(FolderCommands.put(project, newId(), name)) }
        }
    }
}

/**
 * The menu, behind the status and navigation bars too: its colour, the scene at its top, which goes up with the list,
 * or the scene in what the list leaves free at its foot.
 */
private fun Modifier.menuBehind(
    ground: Ground,
    list: LazyListState,
    top: ImageBitmap?,
    band: ImageBitmap?,
    insets: WindowInsets,
    first: IntArray,
): Modifier =
    drawBehind {
        val above = insets.getTop(this).toFloat()
        val below = insets.getBottom(this).toFloat()
        val left = insets.getLeft(this, layoutDirection).toFloat()
        val right = insets.getRight(this, layoutDirection).toFloat()
        val whole = Size(size.width + left + right, size.height + above + below)
        val from = Offset(-left, -above)
        // Most menus are of one colour, which costs far less to fill than a shading.
        if (ground.menu == ground.end) {
            drawRect(ground.menu, from, whole)
        } else {
            val shading =
                Brush.verticalGradient(
                    SHADED_FROM to ground.menu,
                    SHADED_MOST to ground.end,
                    SHADED_TO to ground.menu,
                    startY = -above,
                    endY = size.height + below,
                )
            drawRect(shading, from, whole)
        }
        val shown = list.layoutInfo.visibleItemsInfo
        if (top != null) {
            val head = shown.firstOrNull { it.index == 0 }
            if (head != null) first[0] = head.size
            val y = head?.offset ?: shown.firstOrNull { it.index == 1 }?.let { it.offset - first[0] }
            if (y != null) drawImage(top, Offset(-left, y - above))
        }
        val last = shown.lastOrNull()
        if (band != null && last != null && last.index == list.layoutInfo.totalItemsCount - 1) {
            val foot = list.layoutInfo.viewportEndOffset.toFloat()
            val free = minOf(foot - last.offset - last.size, band.height.toFloat())
            if (free > 1f) {
                val place = Rect(Offset(-left, foot - free), Size(whole.width, free))
                faded(band, place, ground.menuAt((place.top + above) / whole.height))
            }
        }
    }

/** The colour of the menu at a share of its height. */
private fun Ground.menuAt(share: Float): Color =
    when {
        share <= SHADED_FROM -> menu
        share <= SHADED_MOST -> lerp(menu, end, (share - SHADED_FROM) / (SHADED_MOST - SHADED_FROM))
        share <= SHADED_TO -> lerp(end, menu, (share - SHADED_MOST) / (SHADED_TO - SHADED_MOST))
        else -> menu
    }

/**
 * The foot of the picture in `place`, coming out of `under`, the colour of the menu there. Painted over instead of cut
 * out of a layer, which would be drawn apart on each frame.
 */
private fun DrawScope.faded(
    picture: ImageBitmap,
    place: Rect,
    under: Color,
) {
    clipRect(place.left, place.top, place.right, place.bottom) {
        drawImage(picture, Offset(place.left, place.bottom - picture.height))
        val over = Brush.verticalGradient(listOf(under, under.copy(alpha = 0f)), place.top, place.top + FADE.toPx())
        drawRect(over, place.topLeft, Size(place.width, FADE.toPx()))
    }
}

/** The logo, the name and the way into the search, over the menu. */
@Composable
private fun MenuHeader(
    ink: Color,
    search: () -> Unit,
) {
    val colors = LocalColors.current
    Row(
        Modifier.fillMaxWidth().heightIn(min = HEADER).padding(start = 10.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        Mark(ink, colors::named, size = 30.dp)
        Say("anarchy", Modifier.weight(1f).semantics { heading() }, LetterSizes.s22, ink, FontWeight.Bold, lines = 1)
        IconButton(Icons.search, LocalWords.current.openSearch, search, ink = ink)
    }
}

@Composable
private fun Heading(
    title: String,
    action: @Composable () -> Unit,
) {
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Say(title, Modifier.weight(1f).semantics { heading() }, LetterSizes.s13, LocalColors.current.muted, FontWeight.Medium)
        action()
    }
}

/** A folder over the bots it holds; shut, their faces and how many wait. */
@Composable
private fun ShelfHeading(
    state: TeamState,
    folder: Folder,
    bots: List<Agent>,
    shut: Boolean,
    count: Color,
    turn: () -> Unit,
) {
    val colors = LocalColors.current
    val ids = bots.map { it.id }.toSet()
    val waiting =
        state.workspace
            ?.requests
            .orEmpty()
            .count { it.agentId in ids }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(14.dp))
            .clickable(role = Role.Button, onClick = turn)
            .padding(horizontal = 4.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        Icon(if (shut) Icons.chevronRight else Icons.chevronDown, colors.muted, size = 16.dp)
        Say(folder.name, Modifier.weight(1f), LetterSizes.s13, weight = FontWeight.SemiBold, lines = 1)
        if (shut) {
            BotStack(bots.take(3), 24.dp)
            if (waiting > 0) Count(waiting, ink = count)
        } else {
            Say(bots.size.toString(), size = LetterSizes.s13, color = colors.muted)
        }
    }
}

/** The bots that are not listed, with the way back. */
@Composable
private fun KeptAway(
    title: String,
    names: String,
    show: () -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Icon(Icons.eye, colors.muted, size = 18.dp)
        Column(Modifier.weight(1f)) {
            Say(title, weight = FontWeight.SemiBold)
            Say(names, size = LetterSizes.s13, color = colors.muted, lines = 2)
        }
        Button(w.teamCare_show, show, Modifier.semantics { contentDescription = "${w.teamCare_show}: $names" }, height = 44.dp)
    }
}

/** A folder of conversations, before the loose ones. */
@Composable
private fun FolderCard(
    folder: Folder,
    inside: List<ConversationSummary>,
    open: () -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val shape = RoundedCornerShape(22.dp)
    val waits = inside.any { it.waiting > 0 }
    Row(
        Modifier
            .fillMaxWidth()
            .padding(top = 4.dp)
            .heightIn(min = 64.dp)
            .clip(shape)
            .background(colors.panel)
            .border(1.dp, colors.line, shape)
            .clickable(role = Role.Button, onClick = open)
            .semantics { if (waits) stateDescription = w.waitingForYou }
            .padding(horizontal = 14.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Icon(Icons.folder, colors.muted, size = 36.dp)
        Say(folder.name, Modifier.weight(1f), weight = FontWeight.SemiBold, lines = 1)
        if (waits) News()
        Say(inside.size.toString(), size = LetterSizes.s13, color = colors.muted)
        Icon(Icons.chevronRight, colors.muted, size = 18.dp)
    }
}

/** One bot or one channel, on one line. A long press opens what can be done with it. */
@Composable
private fun ContactRow(
    name: String,
    strong: Boolean,
    pinned: Boolean,
    /** What TalkBack says of it after the name. */
    says: List<String>,
    options: (() -> Unit)?,
    open: () -> Unit,
    lead: @Composable () -> Unit,
    end: @Composable RowScope.() -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(14.dp))
            .combinedClickable(
                role = Role.Button,
                onLongClickLabel = options?.let { w.arrange_more(name) },
                onLongClick = options,
                onClick = open,
            ).semantics { stateDescription = says.filter { it.isNotEmpty() }.joinToString(". ") }
            .padding(horizontal = 9.dp, vertical = 4.dp),
        Arrangement.spacedBy(11.dp),
        Alignment.CenterVertically,
    ) {
        lead()
        Say(name, Modifier.weight(1f), weight = if (strong) FontWeight.SemiBold else FontWeight.Medium, lines = 1)
        if (pinned) Icon(Icons.pin, colors.muted, Modifier.semantics { contentDescription = w.adjust_pinned }, 13.dp)
        end()
    }
}

/** The orange point of what asks to be looked at. */
@Composable
private fun News() {
    Box(Modifier.size(8.dp).background(LocalColors.current.orange, CircleShape))
}

@Composable
private fun BotContact(
    state: TeamState,
    bot: Agent,
    conversation: ConversationSummary?,
    pinned: Boolean,
    count: Color,
    options: (() -> Unit)?,
    open: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val now = System.currentTimeMillis()
    val doing = state.stateOf(bot.id, now)
    val waiting =
        state.workspace
            ?.requests
            .orEmpty()
            .count { it.agentId == bot.id }
    val working =
        state.workspace
            ?.live
            .orEmpty()
            .any { it.activity.agentId == bot.id && it.activity.state == "working" }
    val pause = bot.pausedUntil?.takeIf { waiting == 0 && it > now }
    val idle = if (doing == "listening" && bot.id == state.assistantId) w.askMe else conversation?.title
    val line = if (pause != null) w.pill_pausedLine(comingAt(pause)) else state.lineOf(w, bot.id, doing, idle)
    val unread = conversation?.id in state.arranged.unread
    val role = bot.role.ifEmpty { if (bot.id == state.assistantId) w.mainBot else "" }
    ContactRow(
        bot.name,
        strong = false,
        pinned,
        listOfNotNull(w.botState[doing], line, w.unread.takeIf { unread }, w.waitingForYou.takeIf { waiting > 0 }),
        options,
        open,
        lead = { BotFace(bot.shape, colors.named(bot.color), size = 36.dp, state = doing) },
    ) {
        if (unread) News()
        when {
            waiting > 0 -> Count(waiting, ink = count)
            working -> Dots(colors.greenInk)
            // Gives way to the name, which is what tells one bot from another.
            else -> Say(role, Modifier.widthIn(max = 96.dp), LetterSizes.s13, colors.muted, lines = 1)
        }
    }
}

/** A conversation of several bots, which the screen calls a channel. */
@Composable
private fun ChannelContact(
    state: TeamState,
    group: ConversationSummary,
    pinned: Boolean,
    options: () -> Unit,
    open: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val asking = state.workspace?.requests?.find { it.conversationId == group.id }
    val answering =
        state.workspace
            ?.live
            .orEmpty()
            .any { it.conversationId == group.id && it.activity.state == "working" }
    val unread = group.id in state.arranged.unread
    val waiting = group.waiting > 0 || asking != null
    ContactRow(
        group.title,
        strong = unread || waiting,
        pinned,
        listOfNotNull(
            w.botState["working"].takeIf { answering },
            w.unread.takeIf { unread },
            asking?.let { "${state.agent(it.agentId).name} ${w.waitingForYou}" },
            group.latest,
        ),
        options,
        open,
        lead = { Say("#", Modifier.width(19.dp), LetterSizes.s18, colors.muted, FontWeight.Medium, align = TextAlign.Center) },
    ) {
        if (answering) Dots(colors.greenInk)
        if (unread || waiting) News()
    }
}

/** A conversation in a list of a phone, as web/src/folders/ConversationCard.svelte. */
@Composable
fun ConversationCard(
    state: TeamState,
    conversation: ConversationSummary,
    open: () -> Unit,
) {
    val colors = LocalColors.current
    val w = LocalWords.current
    val shape = RoundedCornerShape(22.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 76.dp)
            .clip(shape)
            .background(colors.panel)
            .border(1.dp, colors.line, shape)
            .clickable(role = Role.Button, onClick = open)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        BotStack(conversation.agentIds.map(state::agent), 34.dp)
        Column(Modifier.weight(1f)) {
            Say(conversation.title, weight = FontWeight.SemiBold, lines = 1)
            Say(conversation.latest, size = LetterSizes.s13, color = colors.muted, lines = 1)
        }
        if (conversation.waiting > 0) {
            Count(conversation.waiting, Modifier.semantics { contentDescription = "${conversation.waiting} ${w.waitingForYou}" })
        }
    }
}
