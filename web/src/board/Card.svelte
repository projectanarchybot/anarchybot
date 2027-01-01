<script lang="ts">
  import { asking, doing, sends } from '../conversation/describe'
  import { reasonOf } from '../conversation/reason'
  import { narrow, useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { stopwatch } from '../lib/format'
  import type { Item, Stage, Workspace } from '../lib/protocol'
  import { conversationHref, partsHref, taskHref } from '../lib/route'
  import { STATE_TINTS, type BotState } from '../lib/state'
  import { t } from '../lib/page-texts'
  import RequestAnswer from '../requests/RequestAnswer.svelte'
  import Bot from '../ui/Bot.svelte'
  import BotStack from '../ui/BotStack.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import Segments from '../ui/Segments.svelte'
  import { beside, dayFor, finishedAt, KEYS_HINT, mayChange, planMove, reorder, withBot } from './board'
  import { cardDrag } from './drag'

  type Props = {
    workspace: Workspace
    item: Item
    /** The cards of its column, in order. */
    column: Item[]
    /** The parts of the task, when it is done in parts. */
    parts?: Item[]
    /** Shown beside the board. */
    selected?: boolean
    /** Where it waits among the cards that begin one after the other; -1 outside them. */
    place: number
    online: (on: boolean) => void
    onmove: (id: string, stage: Stage, before?: string) => void
    onpick: (item: Item) => void
    onremove: (item: Item) => void
  }
  let { workspace, item, parts = [], selected = false, column, place, online, onmove, onpick, onremove }: Props = $props()

  const app = useApp()
  const changes = $derived(app.participates && mayChange(item, app.person))
  const stage = $derived(item.stage ?? 'todo')
  const agent = $derived(item.agentId === undefined ? undefined : app.agent(item.agentId))
  const states: Record<Stage, BotState> = { todo: 'resting', doing: 'working', waiting: 'waiting', done: 'done' }
  const activity = $derived(
    workspace.live.find((one) => one.conversationId === item.conversationId && one.activity.agentId === item.agentId)?.activity,
  )
  const request = $derived(
    stage === 'waiting' ? workspace.requests.find((one) => one.conversationId === item.conversationId) : undefined,
  )
  const done = $derived(parts.filter((part) => part.stage === 'done').length)
  /** Who does the parts still to be done, or did them all, each once. */
  const doers = $derived.by(() => {
    const open = parts.filter((part) => part.stage !== 'done')
    return app.agentsOf([...new Set((open.length > 0 ? open : parts).flatMap((part) => part.agentId ?? []))])
  })
  const waits = $derived(stage === 'todo' && place >= 0 ? (place === 1 ? t.teamCare.next : t.teamCare.inLine(place + 1)) : undefined)
  const sub = $derived.by(() => {
    if (waits) return waits
    if (parts.length > 0) return t.board.partsCount(done, parts.length)
    if (stage === 'doing') return activity?.state === 'working' && activity.step ? doing(activity.step) : item.text || undefined
    if (stage !== 'waiting') return undefined
    return request ? (reasonOf(request.approval) ?? asking(request.approval)) : item.text || undefined
  })
  const time = $derived.by(() => {
    if (stage === 'done') return item.doneAt === undefined ? undefined : finishedAt(item.doneAt, now())
    if (stage === 'todo') return item.day === undefined ? undefined : dayFor(item.day, now())
    if (stage === 'doing' && activity?.state === 'working') return stopwatch(now() - activity.since)
    return parts.length > 0 && item.day !== undefined ? dayFor(item.day, now()) : undefined
  })
  const lit = $derived(item.progress ? Array.from({ length: item.progress.total }, (_, index) => index < item.progress!.done) : undefined)

  /** Open where the person answers, on a computer. A phone has the answers on the card. */
  let answering = $state(false)
  let dragging = $state(false)

  const go = (to: Stage, before?: string) => onmove(item.id, to, before)
  const shift = (by: -1 | 1) => {
    const place = reorder(column, item.id, by)
    if (place) go(stage, place.before)
  }

  const items = $derived.by(() => {
    const parted = !item.repeat && { name: t.board.seeParts, chosen: () => (location.hash = partsHref(item.id)) }
    // Who was only added to it opens it, and is offered nothing else.
    if (!mayChange(item, app.person)) return [parted].filter((one) => one !== false)
    const busy = withBot(item)
    const open = item.conversationId !== undefined && { name: t.board.open, chosen: () => (location.hash = conversationHref(item.conversationId!)) }
    return [
      !busy && { name: t.board.start, chosen: () => go('doing') },
      busy && { name: t.board.stopBack, chosen: () => go('todo') },
      stage !== 'done' && { name: busy ? t.board.stopFinish : t.board.finish, chosen: () => go('done') },
      stage === 'done' && { name: t.board.back, chosen: () => go('todo') },
      { name: t.board.up, chosen: () => shift(-1) },
      { name: t.board.down, chosen: () => shift(1) },
      !busy && { name: t.board.pick, chosen: () => onpick(item) },
      place >= 0 && { name: t.teamCare.unline, chosen: () => online(false) },
      place < 0 && stage === 'todo' && !busy && agent !== undefined && !item.repeat && { name: t.teamCare.line, chosen: () => online(true) },
      open,
      parted,
      { name: t.board.change, chosen: () => (location.hash = taskHref(item.id)) },
      // A card a bot is on is stopped first.
      !busy && { name: t.board.remove, danger: true, chosen: () => onremove(item) },
    ].filter((one) => one !== false)
  })

  function keys(event: KeyboardEvent) {
    if (!event.altKey || !changes) return
    const to = event.key === 'ArrowLeft' ? beside(item, -1) : event.key === 'ArrowRight' ? beside(item, 1) : undefined
    const by = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : undefined
    if (to === undefined && by === undefined) return
    event.preventDefault()
    if (to !== undefined && planMove(item, to).kind !== 'none') go(to)
    else if (by !== undefined) shift(by)
  }
</script>

{#snippet title()}
  {#if app.participates}
    <RowMenu label={item.title} {items}>
      {#snippet trigger(popover: string)}
        <!-- The whole card is pressed: what is drawn above it takes its own presses. -->
        <button
          type="button"
          class={['min-w-0 text-left after:absolute after:inset-0', narrow.current ? 'truncate after:rounded-[22px]' : 'after:rounded-[20px]']}
          popovertarget={popover}
          aria-describedby={KEYS_HINT}
          onkeydown={keys}
        >
          {item.title}
        </button>
      {/snippet}
    </RowMenu>
  {:else if item.conversationId}
    <a href={conversationHref(item.conversationId)}>{item.title}</a>
  {:else}
    {item.title}
  {/if}
{/snippet}

{#snippet face(size: number)}
  {#if doers.length > 0}
    <BotStack agents={doers} {size} />
  {:else if agent}
    <Bot {agent} {size} state={states[stage]} />
  {:else}
    <span class="flex flex-none items-center justify-center rounded-full border border-outline text-muted" style:width="{size}px" style:height="{size}px">
      <Icon name="users" size={16} />
    </span>
  {/if}
{/snippet}

{#snippet who()}
  {#if doers.length > 0}
    <span class="sr-only">{doers.map((one) => one.name).join(', ')}</span>
  {:else if agent}
    {agent.name}
  {:else if changes && !withBot(item)}
    <button type="button" class="relative z-10 text-muted" aria-label="{t.board.anyone}: {t.board.pick}" onclick={() => onpick(item)}>{t.board.anyone}</button>
  {:else}
    <span class="text-muted">{t.board.anyone}</span>
  {/if}
{/snippet}

<article
  class={[
    'relative flex flex-col gap-3 border p-4',
    narrow.current ? 'rounded-[22px] bg-panel' : 'rounded-[20px] bg-card',
    selected ? 'border-2 border-blue' : stage === 'waiting' ? 'border-[1.5px] border-orange' : 'border-line',
  ]}
  draggable={changes}
  ondragstart={(event) => {
    cardDrag.carry(event, item.id)
    // Told after the drag began, so that the picture carried is the card as it was.
    setTimeout(() => (dragging = true))
  }}
  ondragend={() => (dragging = false)}
  {@attach cardDrag.takes((id) => onmove(id, stage, item.id))}
>
  {#if item.priority === 'urgent' && stage !== 'done'}
    <p class="flex h-6 items-center self-start rounded-full bg-red-soft px-2.5 text-12 font-semibold text-red-ink">{t.board.urgent}</p>
  {/if}
  {#if narrow.current}
    <div class="flex items-center gap-3">
      {@render face(44)}
      <div class="flex min-w-0 flex-1 flex-col">
        <h3 class="flex min-w-0 text-16 leading-[22px] font-semibold">{@render title()}</h3>
        <p class={['truncate text-13', STATE_TINTS[states[stage]]]}>
          {#if sub}{sub}{:else}{@render who()}{/if}
        </p>
      </div>
      {#if time}<span class="flex-none text-13 text-muted tabular-nums">{time}</span>{/if}
    </div>
    {#if lit}<Segments {lit} />{/if}
    {#if request && app.participates}
      <div class="relative z-10 flex flex-col gap-2"><RequestAnswer {request} /></div>
    {/if}
  {:else}
    <h3 class="flex min-w-0 text-15 leading-[21px] font-semibold">{@render title()}</h3>
    {#if sub}<p class="line-clamp-2 text-13 text-muted">{sub}</p>{/if}
    {#if lit}<Segments {lit} />{/if}
    <div class="flex min-h-8 items-center gap-2">
      {@render face(32)}
      <span class="min-w-0 flex-1 truncate text-13 leading-[18px] font-medium">{@render who()}</span>
      {#if request && app.participates}
        <Button look="strong" class="relative z-10 h-10 px-4.5" aria-expanded={answering} onclick={() => (answering = !answering)}>
          {sends(request.approval) ? t.board.see : t.board.reply}
        </Button>
      {:else if time}
        <span class={['flex-none text-13 tabular-nums', stage === 'doing' && parts.length === 0 ? 'font-medium text-green-ink' : 'text-muted']}>{time}</span>
      {/if}
    </div>
    {#if answering && request}
      <div class="relative z-10 flex flex-col gap-2">
        {#if request.approval.command ?? request.approval.target}
          <p class="max-h-40 overflow-y-auto rounded-[14px] bg-field px-4 py-3 text-13 [overflow-wrap:anywhere] whitespace-pre-wrap">
            {request.approval.command ?? request.approval.target}
          </p>
        {/if}
        <RequestAnswer {request} />
      </div>
    {/if}
  {/if}
  {#if dragging && withBot(item)}
    <p class="text-13 text-orange-ink" role="status">{t.board.leaving}</p>
  {/if}
</article>
