<script lang="ts">
  import { tick } from 'svelte'
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import type { NewMessage } from '../lib/protocol'
  import { newId } from '../lib/route'
  import RowMenu from '../ui/RowMenu.svelte'
  import { heldOf, writtenIn } from './held.svelte'
  import LaterDialog from './LaterDialog.svelte'
  import { tell } from './tell'

  /**
   * Holding the button that sends, or asking for its menu by the right button, the menu key or the arrow up,
   * keeps what is written to be sent later. `asked`: what goes with what is written.
   */
  type Props = { conversation: ConversationView; field?: HTMLTextAreaElement; asked: () => Pick<NewMessage, 'quotes' | 'uses'> }
  let { conversation, field, asked }: Props = $props()

  /** As long as a finger is held still anywhere else to ask for a menu. */
  const HELD_MS = 500
  const HOUR_MS = 3_600_000

  const app = useApp()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let button: HTMLButtonElement | undefined
  /** The menu was asked for with the button pressed: letting go must not close it. */
  let held = $state(false)
  let picking = $state.raw<number>()
  let now = $state(0)

  const at = (days: number, hour: number) => {
    const moment = new Date(now)
    moment.setDate(moment.getDate() + days)
    return moment.setHours(hour, 0, 0, 0)
  }

  // They go with whatever is said next: said before keeping, as another message may be sent first.
  const withFiles = $derived(conversation.attachments.some((file) => !file.made && !file.saidIn && !file.messageId))

  const items = $derived([
    ...(now < at(0, 18) ? [{ name: t.later.tonight, detail: '18:00', icon: 'clock' as const, chosen: () => schedule(at(0, 18)) }] : []),
    { name: t.later.morning, detail: '8:00', icon: 'clock' as const, chosen: () => schedule(at(1, 8)) },
    { name: t.later.pick, icon: 'calendar' as const, chosen: () => (picking = Date.now() + HOUR_MS) },
  ])

  function schedule(when: number, text = conversation.draft.trim()) {
    const held = heldOf(conversation)
    if (text === '' || held.now) return
    held.send(text, writtenIn(conversation, 'draft'), (going) => keep(when, going))
  }

  function keep(when: number, text: string) {
    const { quotes, uses } = asked()
    const message = { id: newId(), text, ...(quotes?.length && { quotes }), ...(uses?.length && { uses }) }
    conversation.draft = ''
    // What could not be kept comes back to where it was written.
    void tell(app, conversation, { type: 'schedule', conversationId: conversation.id, message, at: when }).then((done) => {
      if (!done) conversation.draft ||= text
    })
    // On a touch screen, moving on to the text would open the keyboard.
    if (!touch.current) field?.focus()
  }

  $effect(() => {
    const form = field?.form
    if (!form) return
    const events = new AbortController()
    const { signal } = events
    let timer: ReturnType<typeof setTimeout> | undefined
    let down = false
    /** The click that ends a hold sends nothing. */
    let swallow = false

    const sender = (event: Event) => (event.target as Element).closest<HTMLButtonElement>('button[type=submit]')

    async function ask(on: HTMLButtonElement) {
      if (conversation.draft.trim() === '') return false
      button = on
      held = down
      now = Date.now()
      await tick()
      menu?.open(true)
      return true
    }

    form.addEventListener(
      'pointerdown',
      (event) => {
        swallow = false
        const pressed = sender(event)
        if (!pressed) return
        down = true
        if (event.button !== 0) return
        timer = setTimeout(() => void ask(pressed).then((asked) => (swallow = asked)), HELD_MS)
      },
      { signal },
    )
    for (const over of ['pointerup', 'pointercancel'] as const) {
      addEventListener(
        over,
        () => {
          clearTimeout(timer)
          down = false
        },
        { signal },
      )
    }
    form.addEventListener(
      'contextmenu',
      (event) => {
        const pressed = sender(event)
        if (!pressed) return
        event.preventDefault()
        clearTimeout(timer)
        void ask(pressed)
      },
      { signal },
    )
    form.addEventListener(
      'click',
      (event) => {
        if (swallow && sender(event)) event.preventDefault()
        swallow = false
      },
      { signal, capture: true },
    )
    form.addEventListener(
      'keydown',
      (event) => {
        swallow = false
        const pressed = sender(event)
        const asks = event.key === 'ContextMenu' || event.key === 'ArrowUp' || (event.shiftKey && event.key === 'F10')
        if (!pressed || !asks) return
        event.preventDefault()
        void ask(pressed)
      },
      { signal },
    )
    // Said by screen readers, where there is no holding to discover.
    form.addEventListener('focusin', (event) => sender(event)?.setAttribute('aria-description', t.later.hold), { signal })
    return () => {
      clearTimeout(timer)
      events.abort()
    }
  })

  /** Over the button that was held, their ends lined up. */
  function place(element: HTMLElement) {
    const { top, right } = button!.getBoundingClientRect()
    element.style.setProperty('--bottom', `${document.documentElement.clientHeight - top + 14}px`)
    element.style.setProperty('--right', `${document.documentElement.clientWidth - right}px`)
  }
</script>

<svelte:window
  onpointerdown={(event) => {
    if (held && !(event.target as Element).closest('[popover]')) menu?.close()
  }}
/>

<!-- Out of the flow: it takes no room above the field. -->
<div class="absolute">
  <RowMenu bind:this={menu} label={t.later.menu} {items} stays={held} {place}>
    {#snippet trigger()}{/snippet}
    {#snippet above()}
      {#if withFiles}<p class="px-3.5 pb-2 text-13 text-muted">{t.later.files}</p>{/if}
    {/snippet}
  </RowMenu>
</div>

{#if picking}
  <LaterDialog
    title={t.later.menu}
    submitLabel={t.later.confirm}
    text={conversation.draft.trim()}
    at={picking}
    onclose={() => (picking = undefined)}
    onsave={(text, when) => {
      picking = undefined
      schedule(when, text)
    }}
  />
{/if}
