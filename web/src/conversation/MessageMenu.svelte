<script lang="ts">
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { SIGNS, type Sign } from '../lib/protocol'
  import { conversationHref, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import QuotePicker from './QuotePicker.svelte'
  import { excerpt, piecesOf, quote, selectedIn } from './quoting'

  /** `row`: the message on screen, where its words are read and a held finger is felt. */
  type Props = { conversation: ConversationView; message: MessageView; row: HTMLElement }
  let { conversation, message, row }: Props = $props()

  /** For how long a finger is held still to open the menu. */
  const HELD_MS = 500
  /** A finger that moved this far is scrolling. */
  const SLIPPED = 10

  const app = useApp()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let picking = $state<string[]>()
  /** What was selected when the menu opened: pressing its button lets go of it. */
  let selected = ''

  // A request is answered by its own buttons only.
  const signs = $derived(!message.approval)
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

  const items = $derived([
    { name: t.conversing.reply, icon: more.cornerUpLeft, chosen: () => say(excerpt(row)) },
    { name: t.conversing.quote, icon: more.textQuote, chosen: () => (selected ? say(selected) : (picking = piecesOf(row))) },
    { name: t.conversing.aside, icon: more.gitBranch, chosen: () => void takeAside() },
    ...(from ? [{ name: t.conversing.back, icon: more.cornerDownLeft, chosen: () => void bringBack(from.id) }] : []),
  ])

  // Held on the words, a finger selects them, as it always did: the menu opens when held on the rest.
  $effect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined
    let start = { x: 0, y: 0 }
    const stop = () => clearTimeout(timer)
    const down = (event: PointerEvent) => {
      stop()
      if (event.pointerType !== 'touch' || (event.target as Element).closest('.markdown, button, a, input')) return
      start = { x: event.clientX, y: event.clientY }
      timer = setTimeout(() => menu?.open(), HELD_MS)
    }
    const move = (event: PointerEvent) => {
      if (Math.hypot(event.clientX - start.x, event.clientY - start.y) > SLIPPED) stop()
    }
    const listening = new AbortController()
    const options = { signal: listening.signal, passive: true }
    row.addEventListener('pointerdown', down, options)
    row.addEventListener('pointermove', move, options)
    row.addEventListener('pointerup', stop, options)
    row.addEventListener('pointercancel', stop, options)
    return () => {
      stop()
      listening.abort()
    }
  })
</script>

<!-- In sight when the pointer is on the message or the focus is in it, and always under fingers. -->
<span class="ml-auto flex flex-none opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 has-[:popover-open]:opacity-100 pointer-coarse:opacity-100">
  <RowMenu bind:this={menu} label={t.conversing.more} {items} width={288} stays={touch.current} onopen={() => (selected = selectedIn(row))}>
    {#snippet trigger(id)}
      <IconButton icon="ellipsis" label={t.conversing.more} look="field" size={32} popovertarget={id} />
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
