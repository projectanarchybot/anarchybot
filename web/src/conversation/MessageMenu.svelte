<script lang="ts">
  import { onMount } from 'svelte'
  import { touch, useApp } from '../lib/app.svelte'
  import { canCopy, copy } from '../lib/clipboard'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { blocksText } from '../lib/markdown-text'
  import { SIGNS, type Sign } from '../lib/protocol'
  import { lazy } from '../lib/lazy'
  import type { Agent, Attachment } from '../lib/protocol'
  import { conversationHref, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { favouriteItem, pinItem } from '../inside/pin'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import { openOnArrival } from '../ui/openOnArrival'
  import RowMenu from '../ui/RowMenu.svelte'
  import { listenTo } from '../voice/listen'
  import { linkItems } from './linkItems'
  import { photoItems } from './photoItems'
  import QuotePicker from './QuotePicker.svelte'
  import SendOn from './SendOn.svelte'
  import { excerpt, piecesOf, quote, selectedIn } from './quoting'

  /** `row`: the message on screen, where its words are read. `held`: asked for by a held finger. */
  type Props = { agent: Agent; conversation: ConversationView; message: MessageView; row: HTMLElement; listens: boolean; held: boolean; onwhy: () => void }
  let { agent, conversation, message, row, listens, held, onwhy }: Props = $props()

  // Only when asked to learn from an answer.
  const learnDialog = lazy(() => import('./LearnDialog.svelte'))
  const exampleDialog = lazy(() => import('./ExampleDialog.svelte'))
  const reportDialog = lazy(() => import('./ReportDialog.svelte'))
  const markDialog = lazy(() => import('./MarkDialog.svelte'))

  const app = useApp()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let own = $state<HTMLElement>()
  let picking = $state<string[]>()
  let learning = $state(false)
  let sending = $state(false)
  let reporting = $state(false)
  let marking = $state.raw<Attachment>()
  /** What was asked before this answer, while it is being kept as an example. */
  let example = $state<string>()
  /** What was selected when the menu opened: pressing its button lets go of it. */
  let selected = ''
  /** What was last copied, said to who cannot see that the menu did it. */
  let copied = $state('')

  /** With words selected, only them; else the whole answer, its lists and tables readable. */
  async function copyAnswer() {
    if (await copy(selected || blocksText(message.blocks))) copied = t.conversing.copied
  }

  // A request is answered by its own buttons. While an answer is open, only one asking to send an
  // e-mail has this menu, for the thumbs up that says yes to it.
  const signs = $derived(!app.participates ? [] : message.open ? SIGNS.slice(0, 1) : message.approval ? [] : SIGNS)
  const given = $derived(app.signOf(message))
  const from = $derived(conversation.beside.from)

  const react = (sign: Sign) => app.react(conversation, message, sign, t.conversing.yes)

  function say(piece: string) {
    quote(conversation, message.id, piece)
    // Where one writes; on a touch screen moving there would open the keyboard.
    if (!touch.current) row.closest('main')?.querySelector('textarea')?.focus()
  }

  /** A refusal is already logged by the connection, and everything stays where it was. */
  async function takeAside() {
    const to = newId()
    await app.ask({ type: 'takeAside', conversationId: conversation.id, messageId: message.id, newConversationId: to }).then(
      () => (location.hash = conversationHref(to)),
      () => {},
    )
  }

  async function bringBack(parent: string) {
    await app.ask({ type: 'bringBack', conversationId: conversation.id, messageId: message.id }).then(
      () => (location.hash = conversationHref(parent)),
      () => {},
    )
  }

  /** What the person wrote last before this answer. */
  function askedBefore(): MessageView | undefined {
    const before = conversation.messages.slice(0, conversation.messages.indexOf(message))
    return before.findLast((one) => one.agentId === undefined)
  }
  const asked = () => askedBefore()?.plainText

  /** Only what a routine brought has something written of why it came. */
  const brought = () => askedBefore()?.routine !== undefined

  const all = $derived([
    ...(app.participates
      ? [
          { name: t.conversing.reply, icon: more.cornerUpLeft, chosen: () => say(excerpt(row)) },
          { name: t.conversing.quote, icon: more.textQuote, chosen: () => (selected ? say(selected) : (picking = piecesOf(row))) },
          { name: t.conversing.aside, icon: more.gitBranch, chosen: () => void takeAside() },
          ...(from ? [{ name: t.conversing.back, icon: more.cornerDownLeft, chosen: () => void bringBack(from.id) }] : []),
        ]
      : []),
    ...(canCopy ? [{ name: t.conversing.copy, icon: more.copy, chosen: () => void copyAnswer() }] : []),
    // One that keeps nothing has no list to find it in, nor an address to give.
    ...(app.participates && conversation.title !== ''
      ? [
          { ...favouriteItem(app, conversation, message.id), icon: more.bookmark },
          { ...pinItem(app, conversation, message.id), icon: more.pin },
          { name: t.sendOn.title, icon: 'send' as const, chosen: () => (sending = true) },
          ...linkItems(conversation.id, message.id, () => (copied = t.kept.linkCopied)),
        ]
      : []),
    ...(app.participates ? photoItems(conversation, message.id, (photo) => (marking = photo)) : []),
    ...(listens ? [{ name: t.voice.listen, icon: more.volume, chosen: () => listenTo(app, message.id, selected) }] : []),
    // What is not kept leaves nothing behind, so nothing is learned from it.
    ...(app.participates && conversation.title !== '' ? [{ name: t.sharing.learn, icon: 'bookOpen' as const, chosen: () => (learning = true) }] : []),
    ...(app.participates && conversation.title !== '' && asked() ? [{ name: t.skills.keepAsExample, icon: 'listChecks' as const, chosen: () => (example = asked()) }] : []),
    ...(app.participates && message.agentId !== undefined && brought() ? [{ name: t.notices.why, icon: 'bell' as const, chosen: onwhy }] : []),
    ...(message.agentId !== undefined ? [{ name: t.report.menu, icon: more.triangleAlert, chosen: () => (reporting = true) }] : []),
  ])

  // What is still being written has nothing to reply to, quote or keep.
  const items = $derived(message.open ? [] : all)

  export const open = () => menu?.open()

  onMount(() => openOnArrival(held, open, own))
</script>

<span class="contents" bind:this={own}>
  <RowMenu
    bind:this={menu}
    label={t.messageOptions}
    {items}
    width={288}
    stays={touch.current}
    onopen={() => {
      selected = selectedIn(row)
      copied = ''
    }}
  >
    {#snippet trigger(id)}
      <IconButton icon="ellipsis" label={t.messageOptions} look="field" size={32} popovertarget={id} />
    {/snippet}
    {#snippet above(close)}
      {#if signs.length > 0}
        <div class={['flex justify-between gap-1 px-1', items.length > 0 && 'mb-1.5 border-b border-line pb-1.5']} role="group" aria-label={t.conversing.signs}>
          {#each signs as sign (sign)}
            <button
              type="button"
              class={['flex size-11 flex-none items-center justify-center rounded-full font-emoji text-20 hover:bg-field', given === sign && 'bg-field']}
              aria-label={t.conversing.sign(sign)}
              aria-pressed={given === sign}
              onclick={() => {
                close()
                react(sign)
              }}>{sign}</button
            >
          {/each}
        </div>
      {/if}
    {/snippet}
  </RowMenu>
</span>
<span class="sr-only" role="status">{copied}</span>
{#if sending}
  <SendOn {conversation} messageId={message.id} onclose={() => (sending = false)} onsent={() => (copied = t.sendOn.sent)} />
{/if}
{#if picking}<QuotePicker pieces={picking} onpick={say} onclose={() => (picking = undefined)} />{/if}
{#if marking}
  {#await markDialog() then { default: MarkDialog }}<MarkDialog {conversation} photo={marking} onclose={() => (marking = undefined)} />{/await}
{/if}
{#if learning}
  {#await learnDialog() then { default: LearnDialog }}
    <LearnDialog {agent} conversationId={conversation.id} messageId={message.id} onclose={() => (learning = false)} />
  {/await}
{/if}
{#if reporting}
  {#await reportDialog() then { default: ReportDialog }}
    <ReportDialog conversationId={conversation.id} messageId={message.id} onclose={() => (reporting = false)} />
  {/await}
{/if}
{#if example}
  {#await exampleDialog() then { default: ExampleDialog }}
    <ExampleDialog {agent} conversationId={conversation.id} request={example} onclose={() => (example = undefined)} />
  {/await}
{/if}
