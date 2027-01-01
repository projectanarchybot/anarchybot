<script module lang="ts">
  import { later } from '../lib/lazy'

  const muteDialog = later(() => import('./MuteDialog.svelte'))
  const moveDialog = later(() => import('../folders/MoveDialog.svelte'))

  /** Whose line takes the focus back once its list is in the new order. */
  let moving: string | undefined
</script>

<script lang="ts">
  import { tick } from 'svelte'
  import { foldersOf } from '../folders/folders'
  import { narrow, touch, useApp } from '../lib/app.svelte'
  import { isMuted, shelvesOf } from '../lib/arranged'
  import { takesDrop } from '../lib/drop'
  import { t } from '../lib/page-texts'
  import type { Arrangeable } from '../lib/protocol'
  import { conversationHref, newConversationHref } from '../lib/route'
  import { hangUnder } from '../ui/hang'
  import IconButton from '../ui/IconButton.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import { movesOf, positionOf, say, wire, type Place } from './arranging'

  /**
   * `conversationId`: what is marked as not read. Absent for an app and for a bot never spoken to.
   * `fixed`: the main bot, which stays on top and is only muted or kept in a folder.
   */
  type Props = { kind: Arrangeable; id: string; name: string; conversationId?: string; fixed?: boolean }
  let { kind, id, name, conversationId, fixed = false }: Props = $props()

  const app = useApp()
  /** A line of the list has a button for its menu; an app of the bar only the right button. */
  const hasButton = $derived(kind !== 'app')
  let anchor = $state<HTMLElement>()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let items = $state.raw<{ name: string; chosen: () => void }[]>([])
  let asking = $state<'mute' | 'folder'>()
  const folders = $derived(kind === 'bot' && app.workspace ? foldersOf(app.workspace) : [])
  const folderId = $derived(shelvesOf(app.order).get(id))

  const row = (): HTMLElement => anchor!.closest('li')!

  function move(to: Place, pinnedChanged: boolean): void {
    const pin = to.pinned ? t.adjust.pinned : t.adjust.unpinned
    say(`${name}: ${pinnedChanged && kind !== 'app' ? pin : t.adjust.inList(positionOf(row(), to))}`)
    moving = id
    // Let go on another list, a bot goes to its folder too.
    if (to.folder !== undefined && to.folder !== (folderId ?? '')) shelve(to.folder || undefined)
    void app.arrange(kind, id, { pinned: to.pinned, before: to.before })
  }

  function shelve(into?: string): void {
    const folder = folders.find((one) => one.id === into)
    say(`${name}: ${folder ? t.contacts.keptIn(folder.name) : t.folders.none}`)
    moving = id
    // A refusal is already logged by the connection, and the bot stays where it was.
    void app.ask({ type: 'shelve', agentId: id, folderId: into }).catch(() => {})
  }

  function unmute(): void {
    say(`${name}: ${t.contacts.heard}`)
    void app.ask({ type: 'mute', kind: kind === 'group' ? 'group' : 'bot', id }).catch(() => {})
  }

  function fill(): void {
    const moves: Partial<ReturnType<typeof movesOf>> = fixed ? {} : movesOf(kind, row())
    items = [
      { name: t.arrange.pin, to: moves.pin, pins: true },
      { name: t.arrange.unpin, to: moves.unpin, pins: true },
      { name: t.board.up, to: moves.up, pins: false },
      { name: t.board.down, to: moves.down, pins: false },
    ].flatMap(({ name, to, pins }) => (to ? [{ name, chosen: () => move(to, pins) }] : []))
    if (conversationId !== undefined && !fixed) {
      const unread = app.order.unread?.includes(conversationId) ?? false
      const mark = () => void app.arrange('unread', conversationId, { pinned: !unread })
      items = [...items, { name: unread ? t.arrange.seen : t.arrange.unread, chosen: mark }]
    }
    if (kind === 'bot' || kind === 'group') {
      const silent = isMuted(app.order, id, Date.now())
      items = [...items, silent ? { name: t.contacts.unmute, chosen: unmute } : { name: t.contacts.mute, chosen: () => (asking = 'mute') }]
    }
    if (folders.length > 0) items = [...items, { name: t.contacts.keep, chosen: () => (asking = 'folder') }]
    if (kind === 'bot' && !fixed && app.participates) {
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
      drags: !fixed && !(touch.current && narrow.current),
      open: (how) => menu?.open(how === 'keys'),
      moved: (to) => move(to, to.pinned !== (row().dataset.pinned !== undefined)),
      shelved: shelve,
    }),
  )

  // A file let go over a bot goes to the field of its conversation, or of a new one.
  $effect(() => {
    if (kind !== 'bot' || !app.canAttach || !app.participates) return
    const events = new AbortController()
    takesDrop(row(), 'Files', give, events.signal)
    return () => events.abort()
  })

  function give(data: DataTransfer): void {
    app.dropped = { botId: id, conversationId, files: [...data.files] }
    location.hash = conversationId === undefined ? newConversationHref(id) : conversationHref(conversationId)
  }

  $effect(() => {
    void app.order
    if (moving !== id) return
    moving = undefined
    void tick().then(() => row().querySelector<HTMLElement>(hasButton ? '[data-more] button' : ':scope > a')?.focus())
  })
</script>

<span bind:this={anchor} class={['absolute flex', hasButton ? 'top-1/2 right-1.5 -mt-4' : 'top-0 right-0']}>
  <RowMenu bind:this={menu} label={t.arrange.more(name)} {items} onopen={fill} {place} stays={touch.current}>
    {#snippet trigger(menuId)}
      {#if hasButton}
        <span data-more><IconButton icon="ellipsis" look="field" size={32} label={t.arrange.more(name)} popovertarget={menuId} /></span>
      {/if}
    {/snippet}
  </RowMenu>
  {#if asking === 'mute' && (kind === 'bot' || kind === 'group')}
    {#await muteDialog() then { default: MuteDialog }}
      <MuteDialog {kind} {id} {name} onclose={() => (asking = undefined)} />
    {/await}
  {:else if asking === 'folder'}
    {#await moveDialog() then { default: MoveDialog }}
      <MoveDialog current={folderId} {folders} onmove={shelve} onclose={() => (asking = undefined)} />
    {/await}
  {/if}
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
    :global(li:is([data-arrange], :has([data-more]))) {
      user-select: none;
      -webkit-touch-callout: none;
    }
  }
</style>
