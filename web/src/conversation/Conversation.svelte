<script module lang="ts">
  import { later, lazy } from '../lib/lazy'
  import type { MessageView } from '../lib/conversation.svelte'

  const attachmentsSheet = later(() => import('./AttachmentsSheet.svelte'))
  // Only when asked for, from the name of the conversation.
  const botDetails = lazy(() => import('../inside/Details.svelte'))
  const detailsSheet = lazy(() => import('../inside/DetailsSheet.svelte'))
  const changesDrawer = later(() => import('./ChangesDrawer.svelte'))
  const sideCards = later(() => import('./SideCards.svelte'))
  // Only while a meeting of the group goes on.
  const meetingSide = lazy(() => import('../meetings/Side.svelte'))
  const meetingStrip = lazy(() => import('../meetings/Strip.svelte'))
  // Only where a flow runs.
  const runStrip = later(() => import('./RunStrip.svelte'))
  const teamTabs = later(() => import('../teams/TeamTabs.svelte'))
  const stopRun = later(() => import('../flows/StopRun.svelte'))
  // Only while two or more requests wait.
  const joinedRequests = later(() => import('./JoinedRequests.svelte'))
  // Only where there is a call, or one was made, or a meeting ended.
  const phoneButton = lazy(() => import('../calls/PhoneButton.svelte'))
  const cardThread = lazy(() => import('./CardThread.svelte'))
  // Only in a group, which is where meetings are held.
  const meetingButton = lazy(() => import('../meetings/MeetingButton.svelte'))
  const moreMenu = lazy(() => import('./MoreMenu.svelte'))
  // Who is of one group has no Configurações, and erases their account from here.
  const eraseAccount = lazy(() => import('../settings/EraseAccount.svelte'))
  // Only once what was said is scrolled away from.
  const toEnd = later(() => import('./ToEnd.svelte'))
  // Only while a bot answers and something is being written.
  const segmented = later(() => import('../ui/Segmented.svelte'))
  // Only in a conversation with one bot: its other subjects, under the name.
  const nameMenu = later(() => import('../inside/NameMenu.svelte'))
  // Only while a file is being sent.
  const uploads = later(() => import('./Uploads.svelte'))
  // Only in the conversation of a routine.
  const learnedNotice = lazy(() => import('../routines/LearnedNotice.svelte'))
  const pausedNotice = lazy(() => import('./PausedNotice.svelte'))
  // Only on a server that speaks.
  const readAloud = lazy(() => import('../voice/ReadAloud.svelte'))
  // Only in a conversation that keeps nothing.
  const unkeptHeader = lazy(() => import('./UnkeptHeader.svelte'))
  const unkeptNotice = lazy(() => import('./UnkeptNotice.svelte'))
  /** Messages in the page past which only what is near the screen is drawn. */
  const LONG = 30
</script>

<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { narrow, short, touch, unsent, useApp, wide } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { choosable } from '../lib/agents'
  import { list } from '../lib/format'
  import { takesFiles } from '../lib/files'
  import { marks } from '../lib/thread'
  import { CHATS, newAgentHref, newConversationHref } from '../lib/route'
  import { t } from '../lib/texts'
  import { panelPart } from '../panels/load'

  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import LineCount from '../ui/LineCount.svelte'
  import Ongoing from '../shell/Ongoing.svelte'
  import Composer from './Composer.svelte'
  import { heldOf, writtenIn } from './held.svelte'
  import DayLine from './DayLine.svelte'
  import Groups from './Groups.svelte'
  import { yesOrNo } from './describe'
  import { loadConversing } from './loadConversing'
  import { loadHappened } from './loadHappened'
  import { loadLong } from './loadLong'
  import { Follower, whenNear } from './follow.svelte'
  import MessageRow from './MessageRow.svelte'
  import Pills from './Pills.svelte'
  import { requestCard } from './request'

  type Props = { conversation: ConversationView }
  let { conversation }: Props = $props()

  const app = useApp()
  // A phone gives each panel a screen of its own, and the preview takes the place of what is beside.
  const previewing = $derived(app.docked.preview && !narrow.current)
  const beside = $derived(wide.current && !previewing)
  const agents = $derived(app.agentsOf(conversation.agentIds))
  const names = $derived(list(agents.map((agent) => agent.name)))
  const totals = $derived.by(() => {
    const files = conversation.changes?.files ?? []
    return {
      added: files.reduce((sum, file) => sum + file.added, 0),
      removed: files.reduce((sum, file) => sum + file.removed, 0),
    }
  })

  const newest = $derived(conversation.messages.findLast((message) => message.agentId === undefined)?.id)
  /** Who is answering now, and can be told something without waiting. */
  const answering = $derived(
    conversation.activities.find((activity) => activity.state === 'working' || activity.state === 'waiting')?.agentId,
  )
  let when = $state<'now' | 'after'>('now')
  /** The message the recap goes under; empty when it was not loaded. */
  const recapAfter = $derived.by(() => {
    const told = conversation.beside.recap
    return told && (conversation.message(told.after)?.id ?? '')
  })

  const marked = $derived(marks(conversation.messages, conversation.hasOlder, conversation.beside.modelChanges))
  const follower = new Follower(() => untrack(() => conversation.messages[0]?.id))

  const run = $derived(app.workspace?.runs?.find((one) => one.conversationId === conversation.id))
  /** The group of a team has its panel beside the talk. */
  const team = $derived(app.workspace?.teams?.some((one) => one.conversationId === conversation.id))

  /** Two or more requests are answered together, above the field, instead of each in its message. */
  const joined = $derived.by(() => {
    const asked = (app.workspace?.requests ?? []).filter((one) => one.conversationId === conversation.id && yesOrNo(one.approval))
    return app.participates && asked.length > 1 ? asked : []
  })
  let asks = $state<HTMLElement>()

  // Answering takes the pressed button away. The focus goes to what still waits, never to a yes.
  $effect.pre(() => {
    void joined
    if (!asks?.contains(document.activeElement)) return
    void tick().then(() => {
      if (asks?.contains(document.activeElement)) return
      const single = app.workspace?.requests.find((one) => one.conversationId === conversation.id)
      const next = asks?.querySelector<HTMLElement>('[data-safe]') ?? (single && document.getElementById(`message-${single.messageId}`))
      if (next) next.focus()
      else if (!touch.current) field?.focus()
    })
  })

  let reviewing = $state(false)
  let listing = $state(false)
  /** The agent the person wants to ask for a change, once the drawer is out of the way. */
  let asking: string | undefined
  let field = $state<HTMLTextAreaElement>()
  let files = $state<HTMLInputElement>()
  // A file goes to a conversation the server knows.
  const attaches = $derived(app.canAttach && app.participates && !unsent(conversation))
  /** `accept` narrows what the picker of files shows, and `camera` asks the device for it. */
  function pick(accept = '', camera = false) {
    if (!files) return
    files.accept = accept
    files.toggleAttribute('capture', camera)
    files.click()
  }
  const attach = $derived(attaches ? () => pick() : undefined)
  const add = $derived(attaches ? (more: File[]) => app.attach(conversation, more) : undefined)
  const takeOut = (id: string) => app.removeAttachment(conversation, id)

  // What was let go over the bot in the list, sent as what is dropped here is.
  $effect(() => {
    const dropped = app.dropped
    if (!add || dropped?.conversationId !== conversation.id) return
    untrack(() => {
      app.dropped = undefined
      add(dropped.files)
    })
  })

  // A message found by a search may be older than what was loaded: it is asked for first.
  $effect(() => {
    const sought = app.sought
    if (sought?.conversationId !== conversation.id) return
    const here = conversation.message(sought.messageId)
    if (!here && conversation.hasOlder) return untrack(() => void app.loadOlder(conversation, sought.messageId))
    untrack(() => app.reached())
    if (here) void show(sought.messageId)
  })

  async function show(messageId: string) {
    await tick()
    const row = document.getElementById(`message-${messageId}`)
    if (!row) return
    follower.show(row)
    row.focus({ preventScroll: true })
    app.mark(messageId)
  }

  /** The pieces quoted and what was picked go with what is sent, and leave the field. */
  function asked() {
    const { quoting: quotes, using: uses } = conversation
    conversation.quoting = []
    conversation.using = []
    return { quotes, uses }
  }

  function stopAndSend() {
    const text = conversation.draft.trim()
    const held = heldOf(conversation)
    if (!answering || text === '' || held.now) return
    const current = conversation
    const stopped = answering
    held.send(text, writtenIn(current, 'draft'), (going) => {
      if (current.draft.trim() === going) current.draft = ''
      app.stopAndSend(current, going, stopped, asked())
      follower.toEnd()
      if (!touch.current) field?.focus()
    })
  }

  function send(text: string) {
    conversation.notice = undefined
    // Files still on their way reach an agent only in its next answer.
    const now = when === 'now' && conversation.uploads.length === 0
    app.send(conversation, text, now ? answering : undefined, undefined, asked())
    follower.toEnd()
  }

  function speak(recording: File) {
    const now = when === 'now' && conversation.uploads.length === 0
    follower.toEnd()
    return app.sendRecording(recording, conversation, now ? answering : undefined)
  }

  /** Starts a sentence for the person to finish, keeping what they had written. */
  async function startWith(text: string) {
    const draft = conversation.draft
    conversation.draft = draft === '' || draft.endsWith(' ') ? draft + text : `${draft} ${text}`
    await tick()
    field?.focus()
  }

  /** What the last answer suggests asking next, while nothing is being written. */
  const suggested = $derived.by(() => {
    const last = conversation.messages.at(-1)
    return conversation.draft === '' && !answering && (app.participates || app.guest) && last?.agentId !== undefined && !last.open ? last.next : undefined
  })
  /** A message this short, once answered, may have been only a greeting: the server says. */
  const greeted = $derived.by(() => {
    const [said, answer] = conversation.messages.slice(-2)
    if (!said || !answer || !app.participates || answering || answer.open) return undefined
    return said.agentId === undefined && answer.agentId !== undefined && said.plainText.length <= 40 ? said.id : undefined
  })

  /** As if the person had written it. */
  function sendUsual(text: string) {
    send(text)
    field?.focus()
  }

  const trips = $derived(conversation.beside.trips ?? [])
  /** In a group kept to some people, the others read and do not write. */
  const unheard = $derived(conversation.group?.writers !== undefined && !conversation.group.writers.includes(app.person))

  /** One that keeps nothing has no title, a header of its own and a notice before what is said. */
  const unkept = $derived(conversation.title === '')
  /** The one bot of a conversation with a name, whose other subjects it leads to. */
  const only = $derived(!unkept && !app.guest && agents.length === 1 ? agents[0] : undefined)

  /** With nobody to call yet, the way is to make the first agent. */
  function callSomeone() {
    if (choosable(app.workspace?.agents ?? []).length > 0) void startWith('@')
    else location.hash = newAgentHref()
  }

  function see(messageId: string) {
    const card = requestCard(messageId)
    card?.scrollIntoView({ block: 'nearest' })
    card?.querySelector('button')?.focus({ preventScroll: true })
  }

  function goToEnd() {
    follower.toEnd()
    // The button pressed is gone. On a touch screen, moving on to the text would open the keyboard.
    if (!touch.current) field?.focus()
  }
</script>

{#snippet tabs()}
  {#await teamTabs() then { default: TeamTabs }}<TeamTabs conversationId={conversation.id} value="conversation" />{/await}
{/snippet}

{#snippet pills()}<Pills {conversation} {joined} brief={!beside || short.current} onsee={see} />{/snippet}

<div class="flex h-full min-w-0 flex-1 flex-col gap-3">
  <main
    {@attach takesFiles(add)}
    class="flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface"
  >
    {#if unkept}
      {#await unkeptHeader() then { default: UnkeptHeader }}<UnkeptHeader {conversation} />{/await}
    {/if}
    <header class={['flex-none mid:border-b mid:border-line', run && 'border-b border-line', unkept && 'hidden']}>
      <div class={['flex items-center gap-2 px-6 max-mid:gap-2.5 max-mid:px-3', run ? 'pt-4.5 pb-4 max-mid:py-2' : 'h-[72px] max-mid:h-15']}>
      {#if narrow.current && !app.guest}
        <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={CHATS} />
      {/if}
      <div class="min-w-0 flex-1">
        {#snippet plain()}<h1 class="truncate text-18 font-semibold max-mid:text-16">{conversation.title}</h1>{/snippet}
        {#if only}
          {#await nameMenu()}
            {@render plain()}
          {:then { default: NameMenu }}
            <NameMenu {conversation} agent={only} />
          {/await}
        {:else}
          {@render plain()}
        {/if}
        <p class="truncate text-13 text-muted">
          {narrow.current || !app.advanced ? names : t.teamIn(names, app.workspace?.project?.name ?? '')}
        </p>
      </div>
      {#if run}
        {#await stopRun() then { default: StopRun }}<StopRun {run} short class="h-11 px-4 mid:h-10" />{/await}
      {/if}
      {#if !beside && conversation.changes}
        <Button class="h-11 px-3.5" onclick={() => (reviewing = true)}>
          <span class="sr-only">{t.changes}:</span>
          <LineCount {...totals} class="gap-1.5 font-semibold" />
        </Button>
      {/if}
      {#if team && !narrow.current}{@render tabs()}{/if}
      {#if app.participates && app.voice && agents.length === 1 && agents[0]}
        {const agentId = $derived(agents[0]!.id)}
        {#await phoneButton() then { default: PhoneButton }}<PhoneButton {conversation} {agentId} />{/await}
      {/if}
      {#if app.participates && agents.length > 1}
        {#await meetingButton() then { default: MeetingButton }}<MeetingButton {conversation} />{/await}
      {/if}
      {#if !narrow.current && app.participates}
        <IconButton icon="userPlus" label={t.callAgent} look="outline" onclick={callSomeone} />
      {/if}
      <!-- On a phone it is in the menu of the name. -->
      {#if app.participates && agents.length === 1 && agents[0] && !(narrow.current && only)}
        <IconButton icon="squarePen" label={t.newSubject} look="outline" href={newConversationHref(agents[0].id)} />
      {/if}
      {#if !app.guest}
        {#await moreMenu() then { default: MoreMenu }}<MoreMenu {conversation} onattachments={beside ? undefined : () => (listing = true)} />{/await}
      {:else}
        {#await eraseAccount() then { default: EraseAccount }}<EraseAccount look="quiet" class="h-11 flex-none px-3" />{/await}
      {/if}
      </div>
      {#if team && narrow.current}<div class="flex justify-center pb-2">{@render tabs()}</div>{/if}
      {#if run}
        {#await runStrip() then { default: RunStrip }}<RunStrip {run} />{/await}
      {/if}
      {#if conversation.going && !beside}
        {#await meetingStrip() then { default: MeetingStrip }}<MeetingStrip meeting={conversation.going!} />{/await}
      {/if}
    </header>

    <div class="relative flex min-h-0 flex-1 flex-col">
      {#key conversation}
        <div class="scroller" data-scroller {@attach follower.attach}>
          <div class="mx-auto flex min-h-full w-full max-w-[860px] flex-col justify-end gap-6 px-11 py-6 max-mid:gap-4 max-mid:px-4 max-mid:py-2">
            {#if unkept}
              <!-- It stays at the top, above what grows from the end. -->
              <div class="mb-auto">{#await unkeptNotice() then { default: UnkeptNotice }}<UnkeptNotice />{/await}</div>
            {/if}
            {#if conversation.hasOlder}
              {#key conversation.messages[0]}
                <p class="text-center text-13 text-muted" {@attach whenNear(() => void app.loadOlder(conversation))}>{t.loadingOlder}</p>
              {/key}
            {/if}
            {#if conversation.messages.length > LONG}
              {#await loadLong() then { LongKeeping }}<LongKeeping {conversation} {follower} />{/await}
            {/if}
            {#if conversation.beside.from && !conversation.hasOlder}
              {#await loadLong() then { CameFrom }}<CameFrom from={conversation.beside.from!} />{/await}
            {/if}
            <!-- Above what is new; above all that was loaded when that is all new. -->
            {#snippet recap(after: string)}
              {#if after === recapAfter}
                {#await loadLong() then { Recap }}<Recap recap={conversation.beside.recap!} />{/await}
              {/if}
            {/snippet}
            {@render recap('')}
            {@render modelLines('')}
            {#snippet messageRow(message: MessageView)}
              {#if marked.days.has(message.id) || marked.hours.has(message.id)}<DayLine at={message.at} hour={marked.hours.has(message.id)} />{/if}
              <MessageRow {conversation} {message} newest={message.id === newest} joined={joined.some((one) => one.approval.id === message.approval?.id)} ended={marked.ended.get(message.id)} />
              {@render modelLines(message.id)}
              {@render tripLines(message.id)}
              {@render apartLines(message.id)}
              {@render recap(message.id)}
            {/snippet}
            {#snippet modelLines(under: string)}
              {const changes = $derived(marked.models.get(under))}
              {#if changes}
                {#await loadHappened() then { ModelLines }}<ModelLines {changes} />{/await}
              {/if}
            {/snippet}
            {#snippet tripLines(after: string | undefined)}
              {const here = $derived(trips.filter((trip) => trip.after === after))}
              {#if here.length > 0}
                {#await loadConversing() then { TripLines }}<TripLines trips={here} />{/await}
              {/if}
            {/snippet}
            {#snippet apartLines(after: string | undefined)}
              {const here = $derived(conversation.apart.filter((one) => one.after === after))}
              {#if here.length > 0}
                {#await loadConversing() then { ApartCards }}<ApartCards {conversation} answers={here} />{/await}
              {/if}
            {/snippet}
            {#if conversation.cards.length > 0}
              {#await cardThread() then { default: CardThread }}<CardThread {conversation} row={messageRow} />{/await}
            {:else}
              <Groups rows={conversation.messages} groupOf={(message) => message.group} keyOf={(message) => message.id} row={messageRow} />
            {/if}
            {@render tripLines(undefined)}
            {@render apartLines(undefined)}
            {#if conversation.expected && app.link.state === 'online'}
              <MessageRow {conversation} message={conversation.expected.answer} newest={false} joined={false} />
            {/if}
            {#if conversation.failed.length > 0}
              {#await loadConversing() then { NotSent }}<NotSent {conversation} onleave={() => field?.focus()} />{/await}
            {/if}
          </div>
        </div>
      {/key}
      {#if follower.away}
        {#await toEnd() then { default: ToEnd }}<ToEnd {conversation} onend={goToEnd} onsee={see} />{/await}
      {/if}
    </div>

    <footer
      class="mx-auto flex w-full max-w-[908px] flex-none flex-col gap-2.5 px-6 pb-5 max-mid:px-3 max-mid:pt-2.5 max-mid:pb-[max(12px,env(safe-area-inset-bottom))]"
    >
      <!-- Who is at work now is said right above where one writes. -->
      {@render pills()}
      {#if conversation.notice}<Alert>{conversation.notice}</Alert>{/if}
      {#if joined.length > 0}
        <div bind:this={asks}>
          {#await joinedRequests() then { default: JoinedRequests }}<JoinedRequests requests={joined} />{/await}
        </div>
      {/if}
      <Ongoing conversationId={conversation.id} />
      {#if app.participates && app.workspace?.botsPaused}
        {#await pausedNotice() then { default: PausedNotice }}<PausedNotice />{/await}
      {/if}
      {#if app.participates && conversation.waiting.length > 0}
        {#await loadConversing() then { Queue }}<Queue {conversation} />{/await}
      {/if}
      {#if conversation.scheduled.length > 0}
        {#await loadConversing() then { Scheduled }}<Scheduled {conversation} />{/await}
      {/if}
      {#if conversation.uploads.length > 0}
        {#await uploads() then { default: Uploads }}<Uploads {conversation} />{/await}
      {/if}
      {#if answering && app.participates && conversation.draft.trim() !== ''}
        <div class="self-center">
          {#await segmented() then { default: Segmented }}
            <Segmented
              label={t.sayWhen}
              options={[
                { value: 'now', label: t.sayNow },
                { value: 'after', label: t.sayAfter },
              ]}
              bind:value={when}
            />
          {/await}
        </div>
        {#await loadConversing() then { StopAndSend }}<StopAndSend onstop={stopAndSend} />{/await}
      {/if}
      {#if conversation.messages.some((message) => message.routine !== undefined)}
        {#await learnedNotice() then { default: LearnedNotice }}<LearnedNotice conversationId={conversation.id} />{/await}
      {/if}
      {#if conversation.beside.offer}
        {#await loadLong() then { SubjectOffer }}<SubjectOffer {conversation} offer={conversation.beside.offer!} onleave={() => field?.focus()} />{/await}
      {/if}
      {#if app.participates && conversation.agentIds.length === 1 && conversation.agentIds[0] === app.assistantId}
        {#await loadConversing() then { BotOffered }}<BotOffered {conversation} />{/await}
      {/if}
      {#if conversation.missed && app.participates}
        {#await loadConversing() then { MissedCard }}<MissedCard {conversation} missed={conversation.missed!} />{/await}
      {/if}
      {#snippet suggestion()}
        {#if suggested}
          {#await loadConversing() then { Suggestion }}<Suggestion text={suggested} onuse={startWith} />{/await}
        {/if}
      {/snippet}
      {#if greeted && conversation.draft === ''}
        {#key greeted}
          {#await loadConversing() then { Usual }}<Usual conversationId={conversation.id} onuse={sendUsual} children={suggestion} />{/await}
        {/key}
      {:else}
        {@render suggestion()}
      {/if}
      {#if conversation.quoting.length > 0}
        {#await loadConversing() then { Quotes }}<Quotes {conversation} />{/await}
      {/if}
      {#if conversation.using.length > 0}
        {#await loadConversing() then { Using }}<Using {conversation} />{/await}
      {/if}
      {#if app.participates && !unheard && !unkept && !unsent(conversation)}
        {#await loadConversing() then { LaterSend }}<LaterSend {conversation} {field} {asked} />{/await}
      {/if}
      {#if unheard}
        {#await loadConversing() then { OnlySome }}<OnlySome />{/await}
      {:else if app.participates || app.guest}
        <Composer {conversation} bind:field onsend={send} onspeak={speak} plus={app.guest ? undefined : { pick: attaches ? pick : undefined, add }} />
      {:else}
        <p class="text-center text-13 text-muted">{t.onlyReading}</p>
      {/if}
    </footer>
  </main>
  {#if app.docked.terminal && !narrow.current}
    <div class="flex h-[330px] max-h-1/2 flex-none flex-col">
      {#await panelPart() then { default: Panel }}<Panel name="terminal" />{/await}
    </div>
  {/if}
</div>

{#if app.voice === 'on'}
  {#await readAloud() then { default: ReadAloud }}<ReadAloud {conversation} />{/await}
{/if}

{#snippet details(agentId: string)}
  {#await botDetails() then { default: Details }}
    {#key agentId}<Details {agentId} conversationId={conversation.id} onclose={() => (app.details = undefined)} />{/key}
  {/await}
{/snippet}

{#if previewing}
  {#await panelPart() then { default: Panel }}<Panel name="preview" />{/await}
{:else if beside && app.details !== undefined}
  <aside class="flex w-105 flex-none flex-col overflow-hidden rounded-[24px] surface" aria-label={t.live}>
    {@render details(app.details)}
  </aside>
{:else if beside}
  <aside class="flex w-74 flex-none flex-col gap-3 overflow-y-auto" aria-label={t.live}>
    {#if conversation.going}
      {#await meetingSide() then { default: MeetingSide }}<MeetingSide meeting={conversation.going!} />{/await}
    {:else}
      {#await sideCards() then { default: SideCards }}
        <SideCards {conversation} {totals} oncall={callSomeone} onreview={() => (reviewing = true)} onadd={attach} onremove={takeOut} />
      {/await}
    {/if}
  </aside>
{/if}

<input
  type="file"
  multiple
  hidden
  bind:this={files}
  onchange={(event) => {
    add?.([...(event.currentTarget.files ?? [])])
    event.currentTarget.value = ''
  }}
/>

{#if app.details !== undefined && !beside}
  {#await detailsSheet() then { default: DetailsSheet }}
    <DetailsSheet onclose={() => (app.details = undefined)}>{@render details(app.details!)}</DetailsSheet>
  {/await}
{/if}

{#if listing && !beside}
  {#await attachmentsSheet() then { default: AttachmentsSheet }}
    <AttachmentsSheet {conversation} onadd={attach} onremove={takeOut} onclose={() => (listing = false)} />
  {/await}
{/if}


{#if reviewing && conversation.changes}
  {#await changesDrawer() then { default: ChangesDrawer }}
    <ChangesDrawer
      {conversation}
      changes={conversation.changes}
      {...totals}
      onclose={() => (reviewing = false)}
      onaskchange={(name) => {
        asking = name
        reviewing = false
      }}
      onclosed={() => {
        if (asking) startWith(`@${asking} `)
        asking = undefined
      }}
    />
  {/await}
{/if}

<style>
  .scroller {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    scrollbar-color: var(--line) transparent;
    /* The follower decides where to stay. Two of them would fight. */
    overflow-anchor: none;
  }
</style>
