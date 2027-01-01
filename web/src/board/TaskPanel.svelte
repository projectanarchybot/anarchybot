<script lang="ts">
  import { useApp, wide } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { stopwatch } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import type { Agent, Item, ItemInput, Priority, Workspace } from '../lib/protocol'
  import { BOARD, conversationHref } from '../lib/route'
  import { STATE_TINTS, type BotState } from '../lib/state'
  import { t } from '../lib/page-texts'
  import Initial from '../people/Initial.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Segments from '../ui/Segments.svelte'
  import { mayChange, onTaskName, partState, withBot } from './board'
  import PartDialog from './PartDialog.svelte'
  import TaskTeam from './TaskTeam.svelte'

  type Props = { workspace: Workspace; bots: Agent[]; item: Item; parts: Item[]; suggested: Item[] }
  let { workspace, bots, item, parts, suggested }: Props = $props()

  const app = useApp()
  const doing = new Asking()
  /** Who only reads, or was only added to the task, is given nothing to change it with. */
  const changes = $derived(app.participates && mayChange(item, app.person))
  const priorities: Priority[] = ['low', 'normal', 'urgent']
  const states: Record<NonNullable<Item['stage']>, BotState> = { todo: 'resting', doing: 'working', waiting: 'waiting', done: 'done' }
  const done = $derived(parts.filter((part) => part.stage === 'done').length)
  const helper = $derived(bots.find((bot) => bot.id === app.assistantId) ?? bots[0])
  const chosen = $derived(bots.find((bot) => bot.id === item.agentId))
  let adding = $state(false)

  // Asked again whenever any task changes.
  const asked = latest(() => {
    void workspace.itemsRev
    const id = item.id
    return () => app.ask({ type: 'taskTeam', id })
  })
  const team = $derived(asked.value)
  /** With more than one on the task, "Quem faz" is who answers for it. */
  const lead = $derived(team?.people.find((one) => one.leads))
  const answering = $derived(lead ? (lead.bot ? app.agent(lead.who) : undefined) : chosen)
  const answeringName = $derived(lead ? onTaskName(lead, answering) : (chosen?.name ?? t.board.free))
  const answeringNote = $derived(answering?.role ?? (lead ? t.board.team.lead : t.board.freeNote))

  function choose(value: string) {
    if (lead) void doing.run(() => app.ask({ type: 'leadTask', id: item.id, who: value }))
    else void change(item, { agent: bots.find((one) => one.id === value)?.name ?? 'none' })
  }

  const change = (one: Item, written: ItemInput) =>
    doing.run(() => app.ask({ type: 'saveItem', item: { id: one.id, version: one.version, ...written } }))
  const remove = (one: Item) => void doing.inTurn(one.id, () => app.ask({ type: 'removeItem', id: one.id }))
  const finish = (part: Item) => void doing.inTurn([part.id, part.stage], () => app.ask({ type: 'finishItem', id: part.id, done: part.stage !== 'done' }))
  const running = (part: Item): string | undefined => {
    const live = workspace.live.find((one) => one.conversationId === part.conversationId && one.activity.agentId === part.agentId)
    return live?.activity.state === 'working' ? stopwatch(now() - live.activity.since) : undefined
  }
  async function accept() {
    for (const part of suggested) await change(part, { proposed: false })
  }
  const actions = (part: Item) =>
    [
      part.conversationId !== undefined && { name: t.board.open, chosen: () => (location.hash = conversationHref(part.conversationId!)) },
      { name: t.board.remove, danger: true, chosen: () => remove(part) },
    ].filter((one) => one !== false)
</script>

{#snippet face(part: Item)}
  {#if part.agentId}<Bot agent={app.agent(part.agentId)} size={32} state={states[part.stage ?? 'todo']} />{/if}
{/snippet}

{#snippet words(part: Item)}
  <span class={['block truncate font-medium', part.stage === 'done' && 'text-muted']}>{part.title}</span>
  <span class={['block truncate text-13', part.stage === 'done' ? 'text-muted' : STATE_TINTS[states[part.stage ?? 'todo']]]}>
    {partState(part, parts, running(part))}
  </span>
{/snippet}

<!-- Beside the board where both fit; elsewhere it is the whole screen. -->
<svelte:element
  this={wide.current ? 'aside' : 'main'}
  aria-label={t.board.chosenTask}
  class="flex h-full min-w-0 flex-col gap-3.5 overflow-y-auto p-5 max-mid:p-3 mid:rounded-[24px] mid:surface wide:w-85 wide:flex-none max-wide:flex-1"
>
  <header class="flex flex-none items-center gap-2">
    {#if !wide.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={BOARD} />{/if}
    <!-- Where this is the whole screen, its title is the screen's. -->
    <svelte:element this={wide.current ? 'h2' : 'h1'} class="min-w-0 flex-1 text-18 font-semibold">{item.title}</svelte:element>
    {#if wide.current}<IconButton icon="x" label={t.close} href={BOARD} />{/if}
  </header>
  {#if doing.failure}<Alert>{doing.failure}</Alert>{/if}

  <div class="flex flex-none flex-col gap-2">
    <p class="font-medium">{t.board.pressing}</p>
    {#if changes}
      <Segmented
        label={t.board.pressing}
        fill
        options={priorities.map((value) => ({ value, label: t.board.priorities[value] }))}
        bind:value={() => item.priority ?? 'normal', (priority) => void change(item, { priority })}
      />
    {:else}
      <p class="text-muted">{t.board.priorities[item.priority ?? 'normal']}</p>
    {/if}
  </div>

  <div class="flex flex-none flex-col gap-2">
    <p class="font-medium">{t.board.who}</p>
    <div class="relative flex h-15 items-center gap-3 rounded-[18px] border border-outline bg-field px-3 focus-within:outline-2 focus-within:outline-blue">
      {#if answering}
        <Bot agent={answering} size={32} state={app.stateOf(answering.id)} />
      {:else if lead && !lead.bot}
        <Initial name={answeringName} tone={0} person={lead.who} size={32} />
      {:else}
        <Icon name="users" size={20} class="text-muted" />
      {/if}
      <span class="min-w-0 flex-1">
        <span class="block truncate font-semibold">{answeringName}</span>
        <span class="block truncate text-13 text-muted">{answeringNote}</span>
      </span>
      {#if changes}<Icon name="chevronDown" size={18} class="text-muted" />{/if}
      <select
        class="absolute inset-0 cursor-pointer opacity-0"
        aria-label={t.board.who}
        value={lead?.who ?? item.agentId ?? ''}
        disabled={!changes || (!lead && withBot(item))}
        onchange={(event) => {
          const value = event.currentTarget.value
          event.currentTarget.value = lead?.who ?? item.agentId ?? ''
          choose(value)
        }}
      >
        {#if lead}
          {#each team?.people ?? [] as one (one.who)}<option value={one.who}>{onTaskName(one, app.agent(one.who))}</option>{/each}
        {:else}
          <option value="">{t.board.free}</option>
          {#each bots as bot (bot.id)}<option value={bot.id}>{bot.name}</option>{/each}
        {/if}
      </select>
    </div>
  </div>

  <TaskTeam {item} {team} failure={asked.failure} />

  <section class="flex flex-none flex-col gap-0.5" aria-label={t.board.parts}>
    <header class="flex min-h-8 items-center gap-2">
      <h2 class="flex-1 text-16 font-semibold">{t.board.parts}</h2>
      {#if parts.length > 0}<span class="text-13 text-muted tabular-nums">{t.board.partsDone(done, parts.length)}</span>{/if}
    </header>
    {#if parts.length > 0}<Segments lit={parts.map((_, index) => index < done)} />{/if}
    <ul class="flex flex-col gap-0.5">
      {#each parts as part (part.id)}
        <li class="flex h-14 items-center gap-2.5">
          {const ticked = $derived(['flex size-5.5 flex-none items-center justify-center rounded-full text-white', part.stage === 'done' ? 'bg-green' : 'border-[1.5px] border-outline'])}
          {#if changes}
            <button
              type="button"
              class={ticked}
              aria-pressed={part.stage === 'done'}
              aria-label={part.stage === 'done' ? t.board.markNotDone(part.title) : t.board.markDone(part.title)}
              onclick={() => finish(part)}
            >
              {#if part.stage === 'done'}<Icon name="check" size={14} />{/if}
            </button>
            <RowMenu label={part.title} items={actions(part)}>
              {#snippet trigger(popover: string)}
                <button type="button" class="min-w-0 flex-1 text-left" popovertarget={popover}>{@render words(part)}</button>
              {/snippet}
            </RowMenu>
          {:else}
            <span class={ticked} aria-hidden="true">{#if part.stage === 'done'}<Icon name="check" size={14} />{/if}</span>
            <span class="min-w-0 flex-1">{@render words(part)}</span>
          {/if}
          <span class="ml-auto flex-none">{@render face(part)}</span>
        </li>
      {/each}
    </ul>
  </section>

  {#if changes && suggested.length > 0}
    <section class="flex flex-none flex-col gap-1 rounded-[18px] bg-field p-3" aria-label={t.board.suggested}>
      <h2 class="font-semibold">{t.board.suggested}</h2>
      <ul class="flex flex-col">
        {#each suggested as part (part.id)}
          <li class="flex min-h-11 items-center gap-2">
            <span class="min-w-0 flex-1">{part.title}</span>
            {@render face(part)}
            <IconButton icon="x" label={t.form.removeConfirm(part.title)} size={44} onclick={() => remove(part)} />
          </li>
        {/each}
      </ul>
      <Button look="strong" class="h-11 px-4.5" onclick={() => void accept()}>
        {t.board.accept}
      </Button>
    </section>
  {/if}

  {#if changes}
    <Button look="quiet" class="flex h-11 items-center gap-2 self-start px-2" onclick={() => (adding = true)}>
      <Icon name="plus" size={16} />{t.board.newPart}
    </Button>
  {/if}

  {#if helper && changes}
    <p class="mt-auto flex flex-none items-center gap-2.5 pt-2 text-13 text-muted">
      <Bot agent={helper} size={32} />{t.board.askParts}
    </p>
  {/if}
</svelte:element>

{#if adding}<PartDialog {bots} task={item} {parts} onclose={() => (adding = false)} />{/if}
