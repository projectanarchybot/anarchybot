<script lang="ts">
  import { choosable } from '../lib/agents'
  import { narrow, useApp, wide } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import type { Agent, Item, Stage, Workspace } from '../lib/protocol'
  import { BOARD, NEW_TASK_ID, PERFORMANCE, taskHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import AddLink from '../ui/AddLink.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Icon from '../ui/Icon.svelte'
  import WindowedList from '../ui/WindowedList.svelte'
  import { byUrgency, KEYS_HINT, partsByTask, planMove, STAGES } from './board'
  import Card from './Card.svelte'
  import Column from './Column.svelte'
  import { loadBoard } from './load'
  import { STAGE_CHOSEN } from './look'
  import PickDialog from './PickDialog.svelte'
  import NoBot from '../ui/NoBot.svelte'
  import TaskDialog from './TaskDialog.svelte'
  import TaskPanel from './TaskPanel.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  const rev = $derived(workspace.itemsRev)
  const cards = latest(() => {
    void rev
    return () => loadBoard(app, Date.now())
  })
  const bots = $derived(choosable(workspace.agents))

  /** The cards that wait for one another, the next first. */
  let line = $state.raw<string[]>([])
  $effect(() => {
    void rev
    app.ask({ type: 'boardLine' }).then(
      (ids) => (line = ids),
      () => {},
    )
  })

  function lineUp(ids: string[]) {
    const project = workspace.project?.id
    if (!project) return
    void doing.inTurn(ids, async () => {
      await app.ask({ type: 'lineUp', projectId: project, ids })
      line = ids
    })
  }

  /** Whose cards are shown; without one, everybody's. */
  let only = $state<string>()
  let chosen = $state<Stage>()
  /** What is asked of the person before a card goes on. */
  let picking = $state<{ item: Item; start: boolean }>()
  let removing = $state<Item>()
  let refused = $state<string>()
  /** What a screen reader is told of what moved. */
  let told = $state('')
  /** The title an example begins a new task with. */
  let example = $state('')

  const tasks = $derived(partsByTask(cards.value?.parts ?? []))
  const shown = $derived(
    (cards.value?.cards ?? []).filter(
      (item) => only === undefined || item.agentId === only || tasks.get(item.id)?.taken.some((part) => part.agentId === only),
    ),
  )
  const columns = $derived.by(() => {
    const byStage = Object.fromEntries(STAGES.map((stage) => [stage, shown.filter((item) => item.stage === stage)])) as Record<Stage, Item[]>
    byStage.todo = byUrgency(byStage.todo)
    return byStage
  })
  const stage = $derived(chosen ?? (columns.waiting.length > 0 ? 'waiting' : 'todo'))

  const route = $derived(app.route.page === 'board' ? app.route.id : undefined)
  const changed = $derived(cards.value?.cards.find((item) => item.id === route))
  const beside = $derived(app.route.page === 'board' && app.route.parts ? changed : undefined)
  const close = () => (location.hash = BOARD)

  /** `agent` is who was chosen to do it: a name, or `none` for whoever is free. */
  async function start(item: Item, agent?: string) {
    refused = undefined
    await doing.inTurn(['start', item.id], async () => {
      if (agent !== undefined) await app.ask({ type: 'saveItem', item: { id: item.id, agent, version: item.version } })
      await app.ask({ type: 'startItem', id: item.id })
      told = t.board.moved(item.title, t.board.columns.doing)
    })
  }

  function move(id: string, to: Stage, before?: string) {
    const item = cards.value?.cards.find((one) => one.id === id)
    if (!item || !app.participates) return
    refused = undefined
    const plan = planMove(item, to, before)
    if (plan.kind === 'repeats') refused = t.board.repeats
    else if (plan.kind === 'start') {
      if (item.agentId === undefined && !tasks.get(item.id)?.taken.length) picking = { item, start: true }
      else void start(item)
    } else if (plan.kind === 'move') {
      void doing.inTurn([id, plan], async () => {
        await app.ask({ type: 'moveItem', id, stage: plan.stage, before: plan.before })
        told = t.board.moved(item.title, t.board.columns[plan.stage])
      })
    }
  }

  function pick(item: Item) {
    refused = item.repeat ? t.board.repeats : undefined
    if (!item.repeat) picking = { item, start: false }
  }

  function picked(bot: Agent | undefined) {
    const asked = picking
    picking = undefined
    if (!asked) return
    const agent = bot?.name ?? (asked.item.agentId === undefined ? undefined : 'none')
    if (asked.start) void start(asked.item, agent)
    else if (agent !== undefined) void doing.inTurn([asked.item.id, agent], () => app.ask({ type: 'saveItem', item: { id: asked.item.id, agent, version: asked.item.version } }))
  }

  function begin(title: string) {
    example = title
    location.hash = taskHref(NEW_TASK_ID)
  }
</script>

{#snippet add()}
  <!-- Whoever only reads adds nothing. -->
  {#if app.participates}
    <a
      class={['flex h-10 flex-none items-center justify-center gap-2 rounded-full font-medium surface', narrow.current ? 'w-11' : 'px-4.5']}
      href={PERFORMANCE}
      aria-label={t.performance.title}
    >
      <Icon name="chartColumn" size={16} />{#if !narrow.current}{t.performance.title}{/if}
    </a>
    <AddLink label={t.board.add} href={taskHref(NEW_TASK_ID)} />
  {/if}
{/snippet}

{#snippet card(item: Item)}
  <Card
    {workspace}
    {item}
    parts={tasks.get(item.id)?.taken}
    selected={beside?.id === item.id}
    column={columns[item.stage ?? 'todo']}
    place={line.indexOf(item.id)}
    online={(on) => lineUp(on ? [...line, item.id] : line.filter((id) => id !== item.id))}
    onmove={move}
    onpick={pick}
    onremove={(one) => (removing = one)}
  />
{/snippet}

<!-- A board with nothing at all shows how to begin. -->
{#snippet examples()}
  {#if cards.value?.cards.length === 0 && app.participates}
    {#if bots.length === 0}<NoBot />{/if}
    <ul class="flex flex-col gap-2" aria-label={t.board.examplesTitle}>
      {#each t.board.examples as title (title)}
        <li class="flex items-center gap-3 rounded-[20px] border border-line bg-card p-4">
          <span class="min-w-0 flex-1 text-15 font-medium">{title}</span>
          <Button class="h-10 px-4" aria-label={t.useNamed(title)} onclick={() => begin(title)}>{t.use}</Button>
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

<!-- Where both do not fit, what is beside the board takes its place. -->
{#if wide.current || !beside}
<SectionPage app="quadro" aside={add} close>
  <div class="flex h-full min-h-0 flex-col gap-3.5 mid:-mx-2 mid:-mb-2 mid:h-[calc(100%+8px)] mid:gap-4.5">
    <p class="sr-only" aria-live="polite">{told}</p>
    <p class="hidden" id={KEYS_HINT}>{t.board.keys}</p>
    {#if cards.failure ?? doing.failure ?? refused}<Alert>{cards.failure ?? doing.failure ?? refused}</Alert>{/if}
    {#if narrow.current}
      <div class="flex flex-none gap-1.5" role="group" aria-label={t.board.columnsName}>
        {#each STAGES as one (one)}
          <button
            type="button"
            class={['flex h-14 flex-1 flex-col items-center justify-center rounded-[18px]', stage === one ? STAGE_CHOSEN[one] : 'surface']}
            aria-pressed={stage === one}
            onclick={() => (chosen = one)}
          >
            <span class="text-[calc(17px*var(--letters,1))] leading-[22px] font-semibold tabular-nums">{columns[one].length}</span>
            <span class={['text-12 font-medium', stage !== one && 'text-muted']}>{t.board.short[one]}</span>
          </button>
        {/each}
      </div>
      <p class="flex-none text-muted">{t.board.hints[stage]}</p>
      <WindowedList items={columns[stage]} label={t.board.columns[stage]} gap={14} row={card} after={stage === 'todo' ? examples : undefined} />
    {:else}
      <div class="flex flex-none gap-2 overflow-x-auto p-0.5 mid:px-2" role="group" aria-label={t.board.filter}>
        <button
          type="button"
          class={['h-11 flex-none rounded-full px-4 font-medium', only === undefined ? 'bg-strong text-on-strong' : 'border border-line']}
          aria-pressed={only === undefined}
          onclick={() => (only = undefined)}
        >
          {t.board.all}
        </button>
        {#each bots as bot (bot.id)}
          <button
            type="button"
            class={['flex h-11 flex-none items-center gap-2 rounded-full pr-3.5 pl-2 font-medium', only === bot.id ? 'bg-strong text-on-strong' : 'border border-line']}
            aria-pressed={only === bot.id}
            onclick={() => (only = only === bot.id ? undefined : bot.id)}
          >
            <Bot agent={bot} size={30} state={app.stateOf(bot.id)} />{bot.name}
          </button>
        {/each}
      </div>
      <div class="flex min-h-0 flex-1 gap-3">
        {#each STAGES as one (one)}
          <Column stage={one} items={columns[one]} {card} after={one === 'todo' ? examples : undefined} ondrop={(id) => move(id, one)} />
        {/each}
      </div>
    {/if}
  </div>
</SectionPage>
{/if}
{#if beside}
  {#key beside.id}
    <TaskPanel {workspace} {bots} item={beside} parts={tasks.get(beside.id)?.taken ?? []} suggested={tasks.get(beside.id)?.suggested ?? []} />
  {/key}
{/if}

{#if route === NEW_TASK_ID && app.participates}
  <TaskDialog {bots} title={example} onclose={() => ((example = ''), close())} />
{:else if changed && !beside && app.participates}
  {#key changed.id}<TaskDialog {bots} item={changed} onclose={close} />{/key}
{/if}
{#if picking}
  <PickDialog {bots} submitLabel={picking.start ? t.board.start : t.board.choose} onclose={() => (picking = undefined)} onpick={picked} />
{/if}
{#if removing}
  <Confirm
    icon="trash"
    title={t.form.removeTitle(removing.title)}
    text={t.board.removeText}
    confirmLabel={t.form.removeConfirm(removing.title)}
    onconfirm={() => {
      const id = removing!.id
      removing = undefined
      void doing.inTurn(id, () => app.ask({ type: 'removeItem', id }))
    }}
    oncancel={() => (removing = undefined)}
  />
{/if}
