<script lang="ts">
  import { onMount } from 'svelte'
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { SIGNS, type Sign } from '../lib/protocol'
  import { lazy } from '../lib/lazy'
  import type { Agent } from '../lib/protocol'
  import { conversationHref, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { pinItem } from '../inside/pin'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import { openOnArrival } from '../ui/openOnArrival'
  import RowMenu from '../ui/RowMenu.svelte'
  import { listenTo } from '../voice/listen'
  import QuotePicker from './QuotePicker.svelte'
  import { excerpt, piecesOf, quote, selectedIn } from './quoting'

  /** `row`: the message on screen, where its words are read. `held`: asked for by a held finger. */
  type Props = { agent: Agent; conversation: ConversationView; message: MessageView; row: HTMLElement; listens: boolean; held: boolean }
  let { agent, conversation, message, row, listens, held }: Props = $props()

  // Only when asked to learn from an answer.
  const learnDialog = lazy(() => import('./LearnDialog.svelte'))
  const exampleDialog = lazy(() => import('./ExampleDialog.svelte'))

  const app = useApp()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let own = $state<HTMLElement>()
  let picking = $state<string[]>()
  let learning = $state(false)
  /** What was asked before this answer, while it is being kept as an example. */
  let example = $state<string>()
  /** What was selected when the menu opened: pressing its button lets go of it. */
  let selected = ''

  // A request is answered by its own buttons only.
  const signs = $derived(app.participates && !message.approval)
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
  function asked(): string | undefined {
    const before = conversation.messages.slice(0, conversation.messages.indexOf(message))
    return before.findLast((one) => one.agentId === undefined)?.plainText
  }

  const items = $derived([
    ...(app.participates
      ? [
          { name: t.conversing.reply, icon: more.cornerUpLeft, chosen: () => say(excerpt(row)) },
          { name: t.conversing.quote, icon: more.textQuote, chosen: () => (selected ? say(selected) : (picking = piecesOf(row))) },
          { name: t.conversing.aside, icon: more.gitBranch, chosen: () => void takeAside() },
          ...(from ? [{ name: t.conversing.back, icon: more.cornerDownLeft, chosen: () => void bringBack(from.id) }] : []),
        ]
      : []),
    // One that keeps nothing has no list to find it in.
    ...(app.participates && conversation.title !== '' ? [{ ...pinItem(app, conversation, message.id), icon: more.pin }] : []),
    ...(listens ? [{ name: t.voice.listen, icon: more.volume, chosen: () => listenTo(app, message.id) }] : []),
    // What is not kept leaves nothing behind, so nothing is learned from it.
    ...(app.participates && conversation.title !== '' ? [{ name: t.sharing.learn, icon: 'bookOpen' as const, chosen: () => (learning = true) }] : []),
    ...(app.participates && conversation.title !== '' && asked() ? [{ name: t.skills.keepAsExample, icon: 'listChecks' as const, chosen: () => (example = asked()) }] : []),
  ])

  export const open = () => menu?.open()

  onMount(() => openOnArrival(held, open, own))
</script>

<span class="contents" bind:this={own}>
  <RowMenu bind:this={menu} label={t.messageOptions} {items} width={288} stays={touch.current} onopen={() => (selected = selectedIn(row))}>
    {#snippet trigger(id)}
      <IconButton icon="ellipsis" label={t.messageOptions} look="field" size={32} popovertarget={id} />
    {/snippet}
    {#snippet above(close)}
      {#if signs}
        <div class="mb-1.5 flex justify-between gap-1 border-b border-line px-1 pb-1.5" role="group" aria-label={t.conversing.signs}>
          {#each SIGNS as sign (sign)}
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
{#if picking}<QuotePicker pieces={picking} onpick={say} onclose={() => (picking = undefined)} />{/if}
{#if learning}
  {#await learnDialog() then { default: LearnDialog }}
    <LearnDialog {agent} conversationId={conversation.id} messageId={message.id} onclose={() => (learning = false)} />
  {/await}
{/if}
{#if example}
  {#await exampleDialog() then { default: ExampleDialog }}
    <ExampleDialog {agent} conversationId={conversation.id} request={example} onclose={() => (example = undefined)} />
  {/await}
{/if}
