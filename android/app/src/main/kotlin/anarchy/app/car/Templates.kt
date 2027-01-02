// The screens of the car itself, in trial and off until the person turns them on: the conversations,
// answered by voice, and the call. Google only takes these in closed tests. What is listed says what
// a notice would say, never the words of a conversation.
package anarchy.app.car

import anarchy.app.graph
import anarchy.app.notify.Notices
import anarchy.app.notify.botPerson
import anarchy.app.notify.me
import anarchy.app.notify.noticeOf
import anarchy.app.notify.saidOutcome
import anarchy.shared.contract.ConversationSummary
import anarchy.shared.generated.DarkPalette
import anarchy.shared.generated.Icons
import anarchy.shared.look.iconPicture
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import anarchy.shared.state.stateOf
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import androidx.car.app.CarAppService
import androidx.car.app.CarContext
import androidx.car.app.CarToast
import androidx.car.app.Screen
import androidx.car.app.Session
import androidx.car.app.SessionInfo
import androidx.car.app.messaging.model.CarMessage
import androidx.car.app.messaging.model.ConversationCallback
import androidx.car.app.messaging.model.ConversationItem
import androidx.car.app.model.Action
import androidx.car.app.model.CarIcon
import androidx.car.app.model.CarText
import androidx.car.app.model.Header
import androidx.car.app.model.ItemList
import androidx.car.app.model.ListTemplate
import androidx.car.app.model.Template
import androidx.car.app.validation.HostValidator
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.core.graphics.drawable.IconCompat
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import androidx.car.app.R as CarR

private const val PICTURE_PX = 128

/** As many as every car shows. */
private const val LISTED = 6
private const val ACTIONS_SINCE = 8

class Templates : CarAppService() {
    override fun createHostValidator(): HostValidator =
        if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) {
            HostValidator.ALLOW_ALL_HOSTS_VALIDATOR
        } else {
            HostValidator.Builder(applicationContext).addAllowedHosts(CarR.array.hosts_allowlist_sample).build()
        }

    override fun onCreateSession(sessionInfo: SessionInfo): Session =
        object : Session() {
            override fun onCreateScreen(intent: Intent): Screen = Talks(carContext)
        }

    companion object {
        /** The car only finds them while the person has the trial on. */
        fun offer(
            context: Context,
            on: Boolean,
        ) {
            val state =
                if (on) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DEFAULT
            context.packageManager.setComponentEnabledSetting(
                ComponentName(context, Templates::class.java),
                state,
                PackageManager.DONT_KILL_APP,
            )
        }
    }
}

/** The conversations of the server: the ones that keep nothing are not among them. */
private class Talks(
    carContext: CarContext,
) : Screen(carContext),
    DefaultLifecycleObserver {
    private var letGo: (() -> Unit)? = null
    private var watching: Job? = null

    init {
        lifecycle.addObserver(this)
    }

    override fun onStart(owner: LifecycleOwner) {
        val graph = carContext.graph
        val session = graph.session ?: return
        letGo = graph.hold()
        watching =
            lifecycleScope.launch {
                session.state
                    .map { it.workspace }
                    .distinctUntilChanged()
                    .collect { invalidate() }
            }
    }

    override fun onStop(owner: LifecycleOwner) {
        watching?.cancel()
        letGo?.invoke()
        letGo = null
    }

    override fun onGetTemplate(): Template {
        val graph = carContext.graph
        val words = graph.words()
        val header =
            Header
                .Builder()
                .setTitle("anarchy")
                .setStartHeaderAction(Action.APP_ICON)
                .build()
        val list = ListTemplate.Builder().setHeader(header)
        val state = graph.session?.state?.value
        val listed =
            state
                ?.workspace
                ?.conversations
                .orEmpty()
                .filter { it.agentIds.isNotEmpty() }
                .take(LISTED)
        if (state == null || listed.isEmpty()) {
            val none = ItemList.Builder().setNoItemsMessage(if (state == null) words.enter_title else words.app_noBots)
            return list.setSingleList(none.build()).build()
        }
        val items = ItemList.Builder()
        listed.forEach { items.addItem(row(state, it)) }
        return list.setSingleList(items.build()).build()
    }

    private fun row(
        state: TeamState,
        conversation: ConversationSummary,
    ): ConversationItem {
        val graph = carContext.graph
        val words = graph.words()
        val bot = state.agent(conversation.agentIds.first())
        val request = state.workspace?.requests?.find { it.conversationId == conversation.id }
        val line =
            if (request == null) {
                words.botState[state.stateOf(bot.id, System.currentTimeMillis())].orEmpty()
            } else {
                val notice = noticeOf(request, bot.name, words)
                "${notice.title}. ${if (notice.spoken) words.app_sayYesOrNo else words.app_waitsOnPhone}"
            }
        val sender = botPerson(bot)
        val message =
            CarMessage
                .Builder()
                .setSender(sender)
                .setBody(CarText.Builder(line).build())
                .setReceivedTimeEpochMillis(request?.at ?: System.currentTimeMillis())
                .setRead(request == null)
                .build()
        val title = if (conversation.agentIds.size > 1) conversation.title else bot.name
        val item =
            ConversationItem
                .Builder(conversation.id, CarText.Builder(title).build(), me(words), listOf(message), answers(conversation.id))
                .setIcon(CarIcon.Builder(requireNotNull(sender.icon)).build())
                .setGroupConversation(conversation.agentIds.size > 1)
        if (carContext.carAppApiLevel >= ACTIONS_SINCE) item.addAction(callOf(conversation.id, title))
        return item.build()
    }

    private fun callOf(
        conversationId: String,
        title: String,
    ): Action {
        val drawing = iconPicture(Icons.mic, DarkPalette.named("green"), PICTURE_PX).asAndroidBitmap()
        return Action
            .Builder()
            .setIcon(CarIcon.Builder(IconCompat.createWithBitmap(drawing)).build())
            .setOnClickListener { call(conversationId, title) }
            .build()
    }

    /** What a call still needs is asked by the system of the car, which shows it on the phone. */
    private fun call(
        conversationId: String,
        title: String,
    ) {
        val words = carContext.graph.words()
        val failed = { carContext.mainExecutor.execute { toast(words.unreachable) } }

        fun start() = CarCall.start(carContext, conversationId, title, failed)
        if (start()) return
        val missing = CALL_PERMISSIONS.filter { carContext.checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED }
        if (missing.isEmpty()) return toast(words.app_carDenied)
        carContext.requestPermissions(missing) { _, rejected ->
            if (rejected.isNotEmpty() || !start()) toast(words.app_carDenied)
        }
    }

    private fun toast(text: String) = CarToast.makeText(carContext, text, CarToast.LENGTH_LONG).show()

    private fun answers(conversationId: String) =
        object : ConversationCallback {
            override fun onMarkAsRead() {
                Notices.cancel(carContext, conversationId)
                carContext.graph.tell { markRead(conversationId) }
            }

            /** To a request, a yes or a no judged by the server; anything else is said to the bot. */
            override fun onTextReply(replyText: String) {
                val graph = carContext.graph
                val words = graph.words()
                val request =
                    graph.session
                        ?.state
                        ?.value
                        ?.workspace
                        ?.requests
                        ?.find { it.conversationId == conversationId }
                if (request == null) {
                    graph.tell { send(conversationId, replyText, driving = true) }
                    return
                }
                graph.tell {
                    answerSaid(request.approval.id, replyText, graph.spoken()) { said ->
                        carContext.mainExecutor.execute { toast("${words.app_understood(replyText)} ${saidOutcome(words, said)}") }
                    }
                }
            }
        }
}
