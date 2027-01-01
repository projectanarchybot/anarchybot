<script module lang="ts">
  import { later, lazy } from '../lib/lazy'

  // Only while an answer is on its way, and there before the first message is likely to be sent.
  const answering = later(() => import('./Answering.svelte'))
  // Only while an agent asks for something.
  const approvalCard = later(() => import('./ApprovalCard.svelte'))
  const answeredLine = later(() => import('./AnsweredLine.svelte'))
  // Only under an answer that changed a setting, or offers to.
  const adjustmentRows = later(() => import('./Adjustments.svelte'))
  // Only under an answer whose work was shared out.
  const plan = later(() => import('./Plan.svelte'))
  // Only where something was recorded, or the voice is on.
  const audioMessage = later(() => import('../voice/AudioMessage.svelte'))
  const listen = later(() => import('../voice/Listen.svelte'))
  // Only under an answer that read something of somebody.
  const sourceRows = lazy(() => import('./Sources.svelte'))
  // Only under a message whose answerer the server chose.
  const chosenLine = lazy(() => import('./ChosenLine.svelte'))
  // Only under an answer of a watch, or one with a file the bot made.
  const newsCard = lazy(() => import('./NewsCard.svelte'))
  const madeFiles = lazy(() => import('./MadeFiles.svelte'))
  // Only where a form opened by a link brought something.
  const formCard = lazy(() => import('./FormCard.svelte'))
  const coveredRow = lazy(() => import('./Covered.svelte'))
  /** What the server writes where it covers a password or a key. */
  const SECRET_MARK = '●●●●●●'
  // Only under an answer whose notice was asked about.
  const whyNotice = lazy(() => import('./WhyNotice.svelte'))
  // Only under a task that has just ended.
  const noticeOffer = lazy(() => import('./NoticeOffer.svelte'))
  // Only under an answer that offers to link a service.
  const serviceOffer = lazy(() => import('../shop/open').then((shop) => shop.openOffer()))
  /** Characters under which no answer is folded, so that nothing is downloaded to say so. */
  const SHORT = 600
  /** The box of what a person said, which a message that did not go wears too. */
  export const SAID = 'max-w-[500px] rounded-[22px] rounded-br-lg px-4.5 py-[13px] text-15 [overflow-wrap:anywhere] max-mid:max-w-[84%] max-mid:px-4 max-mid:py-3'
  export const SAID_PLAIN = 'bg-field max-mid:bg-strong max-mid:text-on-strong'
</script>

<script lang="ts">
  import { narrow, touch, useApp } from '../lib/app.svelte'
  import { whole, type ConversationView, type MessageView } from '../lib/conversation.svelte'
  import type { BotState } from '../lib/state'
  import { timeOfDay } from '../lib/format'
  // Read only inside what is loaded later, which brings these words with it.
  import { t as words } from '../lib/page-texts'
  import { engineName, t } from '../lib/texts'
  import Bot from '../ui/Bot.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Icon from '../ui/Icon.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import Tag from '../ui/Tag.svelte'
  import Aside from './Aside.svelte'
  import { holding } from './holding'
  import { loadConversing } from './loadConversing'
  import { loadHappened } from './loadHappened'
  import { loadLong } from './loadLong'
  import Steps from './Steps.svelte'

  /**
   * `newest`: the last thing the person said. `joined`: what it asks is with the others, above the field.
   * `ended`: the routine this answer ended.
   */
  type Props = { conversation: ConversationView; message: MessageView; newest: boolean; joined: boolean; ended?: string }
  let { conversation, message, newest, joined, ended }: Props = $props()

  const app = useApp()
  const agent = $derived(message.agentId === undefined ? undefined : app.agent(message.agentId))
  const at = $derived(timeOfDay(message.at))
  const found = $derived(app.marked === message.id || undefined)
  const writer = $derived(agent || message.routine !== undefined ? undefined : app.otherPerson(message.by))
  // Who it asked is shown in the box of the parts, which says more than the step of asking.
  const shares = $derived(message.steps.some((step) => step.kind === 'ask'))
  const steps = $derived(shares ? message.steps.filter((step) => step.kind !== 'ask' || step.status !== 'done') : message.steps)
  // Once done, how long it took says it in one line, above the answer.
  const summed = $derived(!message.open && message.tookMs !== undefined)
  const told = $derived(summed ? [...new Set(message.steps.filter((step) => step.kind === 'ask' && step.status === 'done').map((step) => step.target))] : [])

  // One seen being written stays as it was drawn.
  const mayFold = $derived(!message.open && message.plainText.length > SHORT && !whole.has(message.id))

  const recording = $derived(conversation.attachments.find((one) => one.saidIn === message.id))
  // A bot is listened to once it is done writing. Asked aloud, the button is in sight.
  const listens = $derived(app.voice === 'on' && agent !== undefined && !message.open && message.blocks.length > 0)
  const spoken = $derived.by(() => {
    if (!listens) return false
    const before = conversation.messages.slice(0, conversation.messages.indexOf(message))
    const asked = before.findLast((one) => one.agentId === undefined)?.id
    return asked !== undefined && conversation.attachments.some((one) => one.saidIn === asked)
  })

  // The paper of a proof is opened from the proof.
  const made = $derived(conversation.attachments.filter((one) => one.made?.message === message.id && one.id !== message.card?.proof?.paper))
  // Only the answer being written moves, and one that has just ended: the older ones stay still.
  const face = $derived.by((): BotState | undefined => {
    if (message.open) {
      if (message.approval) return 'waiting'
      return message.coming || message.steps.some((step) => step.status === 'running') ? 'working' : 'thinking'
    }
    return conversation.justDone(message) ? 'done' : undefined
  })

  let row = $state<HTMLElement>()

  // A thumbs up says yes to an e-mail about to be sent, so that request has the menu while it waits.
  const sends = $derived(app.participates && message.approval?.target === 'mail_send' && !message.approval.answer)
  // Everybody who reads an answer may report it, so whoever only reads has the menu too.
  const menuable = $derived(sends || (!message.open && message.blocks.length > 0))
  // The menu is only built once asked for: in every row it would weigh on long conversations.
  let asked = $state<'press' | 'hold'>()
  let menu = $state<{ open: () => void }>()
  let why = $state(false)
  // A face says it is done only for a moment, and the offer made then stays.
  let offers = $state(false)
  $effect(() => {
    if (face === 'done' && message.steps.length > 0 && app.participates) offers = true
  })
  // What a person said can be pinned too, by a held finger or the button beside it.
  const pinnable = $derived(!agent && app.participates && conversation.title !== '')
  // While the box that mends it stands in its place, nothing else of the message does.
  const mending = $derived(conversation.mending === message.id)
  const held = holding(() => {
    if (!menuable && !pinnable) return
    if (menu) menu.open()
    else asked = 'hold'
  })

  // Under fingers, what the menu can reply to is replied to by dragging it too.
  const draggable = $derived(touch.current && app.participates && !message.open && message.blocks.length > 0)
  function dragging(node: HTMLElement) {
    let gone = false
    let stop: (() => void) | undefined
    void loadConversing().then(({ swipeToReply }) => {
      if (!gone) stop = swipeToReply(node, conversation, message.id)
    })
    return () => {
      gone = true
      stop?.()
    }
  }

  // Never while it is being written, nor in a conversation that keeps nothing.
  const link = $derived(message.open || conversation.title === '' ? undefined : /https?:\/\/[^\s<>()[\]"'`|*]+/.exec(message.said)?.[0].replace(/[.,;:!?]+$/, ''))
  const files = $derived(conversation.attachments.filter((one) => one.messageId === message.id && !one.saidIn))
  const all = $derived(`/files-of/${conversation.id}/${message.id}`)

  function forgetApproval() {
    // The button that had the focus is going away with the card.
    const hadFocus = row?.contains(document.activeElement)
    // A bot may ask for two things at once: the other still waits.
    const answered = message.approval
    message.settled = answered
    message.approval = app.workspace?.requests.find((one) => one.messageId === message.id && one.approval.id !== answered?.id)?.approval
    if (hadFocus) row?.focus({ preventScroll: true })
  }
</script>

{#snippet parts()}
  {#if shares}
    {#await plan() then { default: Plan }}<Plan {conversation} {message} />{/await}
  {/if}
{/snippet}

{#if agent}
  <article
    class="group grid grid-cols-[auto_1fr] gap-x-2 mid:gap-x-3.5"
    id="message-{message.id}"
    data-found={found}
    data-open={message.open || undefined}
    tabindex="-1"
    bind:this={row}
    {@attach draggable && dragging}
    {...held}
  >
    <div class="flex items-start mid:row-span-2"><Bot {agent} size={narrow.current ? 30 : 40} state={face} /></div>
    <header class="flex min-h-[30px] items-center gap-2 mid:min-h-6">
      <h2 class="font-semibold">{agent.name}</h2>
      {#if app.advanced}<span class="text-13 text-muted max-mid:hidden">{engineName(agent, app.workspace)}</span>{/if}
      <time class="text-13 text-muted tabular-nums">{at}</time>
      {#if menuable}
        <!-- In sight when the pointer is on the message or the focus is in it, and always under fingers. -->
        <span class="-my-1 ml-auto flex flex-none opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 has-[:popover-open]:opacity-100 pointer-coarse:opacity-100">
          {#snippet more()}
            <IconButton icon="ellipsis" label={t.messageOptions} look="field" size={32} onclick={() => (asked = 'press')} />
          {/snippet}
          {#if asked}
            {#await loadConversing()}
              {@render more()}
            {:then { MessageMenu }}
              <MessageMenu bind:this={menu} {agent} {conversation} {message} row={row!} listens={listens && !spoken} held={asked === 'hold'} onwhy={() => (why = !why)} />
            {/await}
          {:else}
            {@render more()}
          {/if}
        </span>
      {/if}
    </header>
    <div class="flex min-w-0 flex-col gap-2.5 pt-2.5 max-mid:col-span-2">
      {#if message.switched}
        <Aside icon="retry">{t.switched[message.switched.why](message.switched.account)}</Aside>
      {/if}
      {#if message.asked}
        {const from = $derived(app.agent(message.asked.agentId).name)}
        {const instead = $derived(message.asked.insteadOf)}
        <Aside icon="users">
          <span class="[overflow-wrap:anywhere]">{t.askedBy(from, message.asked.task)}</span>
          {#if instead !== undefined}<span>{t.insteadOf(app.agent(instead).name)}</span>{/if}
        </Aside>
      {/if}
      {#if summed && agent}
        {#if steps.length > 0}
          {#await loadHappened() then { Thought }}<Thought tookMs={message.tookMs!} {steps} spent={message.spent} />{/await}
        {/if}
        {@render parts()}
        {#each told as name (name)}
          {#await loadHappened() then { Happened }}
            <Happened agent={app.workspace?.agents.find((one) => one.name === name)} text={words.inside.told(agent.name)} strong={name} />
          {/await}
        {/each}
      {/if}
      {#if mayFold}
        {#await loadLong() then { LongAnswer }}<LongAnswer {conversation} {message} />{/await}
      {:else if message.blocks.length > 0}
        <Markdown blocks={message.blocks} caret={message.open && message.coming ? `var(--${agent.color})` : undefined} fresh={message.fresh} cards />
      {/if}
      {#if !message.open && message.said.includes(SECRET_MARK)}
        {#await coveredRow() then { default: Covered }}<Covered conversationId={conversation.id} messageId={message.id} />{/await}
      {/if}
      {#if link}
        {#key link}
          {#await loadConversing() then { LinkCard }}<LinkCard {conversation} messageId={message.id} url={link} />{/await}
        {/key}
      {/if}
      {#if message.reactions.length > 0}
        {#await loadConversing() then { Signs }}<Signs reactions={message.reactions} />{/await}
      {/if}
      {#if message.open && !message.approval}
        {#await answering() then { default: Answering }}<Answering {message} />{/await}
      {/if}
      {#if listens}
        {#await listen() then { default: Listen }}<Listen messageId={message.id} {spoken} />{/await}
      {/if}
      {#if made.length > 0}
        {#await madeFiles() then { default: MadeFiles }}<MadeFiles files={made} {all} />{/await}
      {/if}
      {#if message.news}
        {#await newsCard() then { default: NewsCard }}<NewsCard news={message.news} {agent} />{/await}
      {/if}
      {#if message.sourced && !message.open}
        {#await sourceRows() then { default: Sources }}<Sources {conversation} {message} />{/await}
      {/if}
      {#if !summed}
        {#if steps.length > 0}<Steps {steps} spent={message.spent} />{/if}
        {@render parts()}
      {/if}
      {#if message.card && !message.open}
        {#await loadConversing() then { Cards }}<Cards {conversation} {message} row={row!} />{/await}
      {/if}
      {#if message.adjustments.length > 0}
        {#await adjustmentRows() then { default: Adjustments }}<Adjustments {conversation} adjustments={message.adjustments} />{/await}
      {/if}
      <!-- Its card is still showing what was decided. -->
      {#if message.settled && message.settled.id !== message.approval?.id}
        {#await answeredLine() then { default: AnsweredLine }}
          {#if message.settled}<AnsweredLine approval={message.settled} />{/if}
        {/await}
      {/if}
      {#if offers}
        {#await noticeOffer() then { default: NoticeOffer }}<NoticeOffer messageId={message.id} />{/await}
      {/if}
      {#if why}
        {#await whyNotice() then { default: WhyNotice }}<WhyNotice conversationId={conversation.id} messageId={message.id} onclose={() => (why = false)} />{/await}
      {/if}
      {#if message.approval && !joined}
        {#key message.approval.id}
          {#await approvalCard() then { default: ApprovalCard }}
            {#if message.approval}<ApprovalCard approval={message.approval} {agent} onleave={forgetApproval} explainable />{/if}
          {/await}
        {/key}
      {/if}
      {#each conversation.beside.serviceOffers?.filter((one) => one.messageId === message.id) ?? [] as offered (offered.service)}
        {#await serviceOffer() then { default: ServiceOfferCard }}<ServiceOfferCard {conversation} offer={offered} />{/await}
      {/each}
      {#if ended !== undefined && !message.open}
        {#await loadHappened() then { Happened }}<Happened icon="alarmClock" text={words.inside.routineDone} strong={ended} />{/await}
      {/if}
    </div>
  </article>
{:else}
  <!-- What a form brought is from outside the house: it stands on the side of what comes in. -->
  <article class={['group flex flex-col gap-1.5', message.form ? 'items-start' : 'items-end']} id="message-{message.id}" data-found={found} tabindex="-1" bind:this={row} {...held}>
    <h2 class={writer && !message.form ? 'text-13 text-muted' : 'sr-only'}>{message.form?.title ?? writer ?? t.you}, {at}</h2>
    {#if message.routine !== undefined}<Tag><Icon name="calendarClock" size={14} />{t.fromRoutine(message.routine)}</Tag>{/if}
    {#if message.app !== undefined}<Tag><Icon name="plug" size={14} />{t.fromApp(message.app)}</Tag>{/if}
    {#if message.quotes.length > 0}
      {#await loadConversing() then { QuotedAbove }}<QuotedAbove quotes={message.quotes} />{/await}
    {/if}
    {#if message.uses.length > 0}
      {#await loadConversing() then { Used }}<Used uses={message.uses} />{/await}
    {/if}
    {#if message.form}
      {const form = $derived(message.form)}
      {#await formCard() then { default: FormCard }}
        <FormCard {form} at={message.at} running={app.workspace?.runs?.some((run) => run.conversationId === conversation.id && run.state === 'running') ?? false} />
      {/await}
    {:else if message.card?.vote && !app.guest}
      {#await loadConversing() then { Cards }}<Cards {conversation} {message} row={row!} />{/await}
    {:else}
      <div class="flex items-center justify-end gap-2.5 self-stretch">
        <!-- There from the start, so that screen readers hear the change. -->
        <span class="flex-none text-13 text-muted empty:hidden" role="status">{message.readBy ? t.readBy(app.agent(message.readBy).name) : ''}</span>
        {#if pinnable}
          <!-- Seen with the pointer on the message; under fingers it takes no room, and holding opens it. -->
          <!-- Hidden, not taken down: built again it would open its menu by itself. -->
          <span class={[mending ? 'hidden' : 'flex', 'flex-none opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 has-[:popover-open]:opacity-100 pointer-coarse:sr-only']}>
            {#snippet said()}
              <IconButton icon="ellipsis" label={t.saidOptions} size={32} onclick={() => (asked = 'press')} />
            {/snippet}
            {#if asked}
              {#await loadConversing()}
                {@render said()}
              {:then { PinMenu }}
                <PinMenu bind:this={menu} {conversation} messageId={message.id} held={asked === 'hold'} />
              {/await}
            {:else}
              {@render said()}
            {/if}
          </span>
        {/if}
        {#if mending}
          {#await loadConversing() then { MendBox }}<MendBox {conversation} {message} />{/await}
        {:else}
          <svelte:element
            this={recording || message.origin ? 'div' : 'p'}
            class={[SAID, !recording && !message.origin && 'whitespace-pre-wrap', message.readBy ? 'bg-blue-soft' : SAID_PLAIN]}
          >
            {#if message.origin}
              {#await loadConversing() then { Forwarded }}<Forwarded {message} />{/await}
            {:else if recording}
              {#await audioMessage() then { default: AudioMessage }}<AudioMessage {recording} />{/await}
              <p class="whitespace-pre-wrap">{message.plainText}</p>
            {:else}{message.plainText}{/if}
          </svelte:element>
        {/if}
      </div>
    {/if}
    {#if conversation.readers?.messageId === message.id}
      {#await loadConversing() then { ReadBy }}<ReadBy people={conversation.readers!.people} />{/await}
    {/if}
    {#if message.versions && !mending}
      {#await loadConversing() then { Versions }}<Versions {conversation} {message} {newest} />{/await}
    {/if}
    {#if files.length > 0}
      {#await loadConversing() then { SentFiles }}<SentFiles {files} {all} />{/await}
    {/if}
    {#if message.answered}
      {#await chosenLine() then { default: ChosenLine }}<ChosenLine {conversation} {message} {newest} />{/await}
    {/if}
  </article>
{/if}

<style>
  article {
    border-radius: 16px;
    transition:
      background-color 400ms,
      box-shadow 400ms,
      transform 200ms;
  }

  /* While a finger takes it, it stays under the finger. */
  article:global([data-dragged]) {
    transition: none;
  }

  article:focus {
    outline: none;
  }

  article[data-found],
  article:global([data-armed]) {
    background-color: var(--blue-soft);
    box-shadow: 0 0 0 8px var(--blue-soft);
  }
</style>
