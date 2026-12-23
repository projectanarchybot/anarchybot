<script module lang="ts">
  /** Whose line takes the focus back once its list is in the new order. */
  let moving: string | undefined
</script>

<script lang="ts">
  import { tick } from 'svelte'
  import { narrow, touch, useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Arrangeable, Move } from '../lib/protocol'
  import { hangUnder } from '../ui/hang'
  import IconButton from '../ui/IconButton.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import { movesOf, positionOf, say, wire } from './arranging'

  /** `conversationId`: what is marked as not read. Absent for an app and for a bot never spoken to. */
  type Props = { kind: Arrangeable; id: string; name: string; conversationId?: string }
  let { kind, id, name, conversationId }: Props = $props()

  const app = useApp()
  /** A line of the list has a button for its menu; an app of the bar only the right button. */
  const hasButton = $derived(kind !== 'app')
  let anchor = $state<HTMLElement>()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let items = $state.raw<{ name: string; chosen: () => void }[]>([])

  const row = (): HTMLElement => anchor!.closest('li')!

  function move(to: Move & { at: number }, pinnedChanged: boolean): void {
    const pin = to.pinned ? t.adjust.pinned : t.adjust.unpinned
    say(`${name}: ${pinnedChanged && kind !== 'app' ? pin : t.adjust.inList(positionOf(row(), to))}`)
    moving = id
    void app.arrange(kind, id, { pinned: to.pinned, before: to.before })
  }

  function fill(): void {
    const moves = movesOf(kind, row())
    items = [
      { name: t.arrange.pin, to: moves.pin, pins: true },
      { name: t.arrange.unpin, to: moves.unpin, pins: true },
      { name: t.board.up, to: moves.up, pins: false },
      { name: t.board.down, to: moves.down, pins: false },
    ].flatMap(({ name, to, pins }) => (to ? [{ name, chosen: () => move(to, pins) }] : []))
    if (conversationId !== undefined) {
      const unread = app.order.unread?.includes(conversationId) ?? false
      const mark = () => void app.arrange('unread', conversationId, { pinned: !unread })
      items = [...items, { name: unread ? t.arrange.seen : t.arrange.unread, chosen: mark }]
    }
    if (kind === 'bot' && app.participates) {
      items = [...items, { name: t.teamCare.hide, chosen: () => void app.ask({ type: 'hide', agentIds: [id], hidden: true }) }]
    }
  }

  /** Beside the icon of the bar, or under the button of a line, and always whole on screen. */
  function place(popover: HTMLElement, opener: HTMLElement): void {
    const box = opener.getBoundingClientRect()
    if (hasButton) hangUnder(popover, opener)
    else popover.style.setProperty('--left', `${box.right + 8}px`)
    /** What its items take: 48 each, 4 between them and 8 around. */
    const height = items.length * 52 + 12
    const top = Math.min(hasButton ? box.bottom + 10 : box.top, innerHeight - height - 16)
    popover.style.setProperty('--top', `${Math.max(16, top)}px`)
  }

  $effect(() =>
    wire({
      kind,
      row: row(),
      drags: !(touch.current && narrow.current),
      open: (how) => menu?.open(how === 'keys'),
      moved: (to) => move(to, to.pinned !== (row().dataset.pinned !== undefined)),
    }),
  )

  $effect(() => {
    void app.order
    if (moving !== id) return
    moving = undefined
    void tick().then(() => row().querySelector<HTMLElement>(hasButton ? '[data-more] button' : ':scope > a')?.focus())
  })
</script>

<span bind:this={anchor} class={['absolute flex', hasButton ? 'top-[15px] right-2.5' : 'top-0 right-0']}>
  <RowMenu bind:this={menu} label={t.arrange.more(name)} {items} onopen={fill} {place} stays={touch.current}>
    {#snippet trigger(menuId)}
      {#if hasButton}
        <span data-more><IconButton icon="ellipsis" look="field" size={32} label={t.arrange.more(name)} popovertarget={menuId} /></span>
      {/if}
    {/snippet}
  </RowMenu>
</span>

<style>
  :global([data-more]) {
    display: flex;
    opacity: 0;
    pointer-events: none;
  }

  :global(li:has(:focus-visible) [data-more]) {
    opacity: 1;
    pointer-events: auto;
  }

  :global(li[data-arrange]:has(:popover-open) > a) {
    background: var(--card);
    box-shadow: 0 1px 3px #0000001a;
  }

  :global(li:has([data-more]):has(:focus-visible) > a) {
    padding-right: 52px;
    background: var(--card);
    box-shadow: 0 1px 3px #0000001a;
  }

  :global(li:has([data-more]):has(:focus-visible) > a [data-when]) {
    display: none;
  }

  @media (pointer: fine) {
    :global(li:hover [data-more]),
    :global(li:has(:popover-open) [data-more]) {
      opacity: 1;
      pointer-events: auto;
    }

    :global(li:has([data-more]):is(:hover, :has(:popover-open)) > a) {
      padding-right: 52px;
      background: var(--card);
      box-shadow: 0 1px 3px #0000001a;
    }

    :global(li:has([data-more]):is(:hover, :has(:popover-open)) > a [data-when]) {
      display: none;
    }
  }

  /* A finger that holds a line must not select its words nor open the menu of the browser. */
  @media (pointer: coarse) {
    :global(li[data-arrange]) {
      user-select: none;
      -webkit-touch-callout: none;
    }
  }

  :global(li[data-held] > :not([data-spot])) {
    display: none;
  }

  :global([data-in-hand]) {
    position: fixed;
    z-index: 50;
    margin: 0;
    pointer-events: none;
    background: var(--card);
    color: var(--ink);
    box-shadow: 0 14px 34px #0000002e;
  }
</style>
