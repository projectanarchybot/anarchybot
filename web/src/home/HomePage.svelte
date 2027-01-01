<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Only for who has several waiting.
  const requestGroup = lazy(() => import('../requests/RequestGroup.svelte'))
  // Only for who has something offered or numbers chosen.
  const helpCard = lazy(() => import('./HelpCard.svelte'))
  const weekCard = lazy(() => import('./WeekCard.svelte'))
  // The first weeks only, and the last day of a month with the two after.
  const firstSteps = lazy(() => import('./FirstSteps.svelte'))
  const monthCard = lazy(() => import('./MonthCard.svelte'))
  const standIns = lazy(() => import('./StandIns.svelte'))
  // Only for who arranges the home screen.
  const arrangeHome = lazy(() => import('./ArrangeHome.svelte'))
  const restoreCard = lazy(() => import('./RestoreCard.svelte'))
</script>

<script lang="ts">
  import { tick } from 'svelte'
  import { stripOf } from '../flows/flow'
  import { underWay } from '../flows/under-way'
  import { narrow, useApp, wide } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { together } from '../conversation/describe'
  import { roughNow } from '../lib/clock.svelte'
  import { since } from '../lib/format'
  import { comingIn, dateOf } from '../lib/page-format'
  import type { Home, Item, Month, Workspace } from '../lib/protocol'
  import { conversationHref, newConversationHref, ROUTINES } from '../lib/route'
  import { remembered } from '../lib/storage'
  import { t } from '../lib/page-texts'
  import RequestCard from '../requests/RequestCard.svelte'
  import Tabs from '../shell/Tabs.svelte'
  import Bot from '../ui/Bot.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import NoBot from '../ui/NoBot.svelte'
  import Strip from '../ui/Strip.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import AskBox from './AskBox.svelte'
  import AwayCard from './AwayCard.svelte'
  import { arrangedCards, AT_THE_SIDE, standardOf, type CardKey } from './cards'
  import { enough, monthShown } from './month'
  import Today from './Today.svelte'
  import WorkCard from './WorkCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  /** What was last seen here, shown at once while the server is asked. */
  const KEPT = 'anarchy.home'
  /** Beside each suggestion, in the order of the words. */
  const SUGGESTED = [more.plane, 'mail', more.receipt] as const

  const today = $derived(dateOf(roughNow()))
  const last = kept()
  let home = $state.raw<Home | undefined>(last.home)
  let due = $state.raw<Item[]>(last.due)
  let field = $state<HTMLTextAreaElement>()
  let heading = $state<HTMLElement>()
  let asking = $state<HTMLElement>()
  // Asked again after an answer, so that what was answered leaves at once.
  let answered = $state(0)
  /** Closed here: it leaves at once, without waiting for the server. */
  let stepsClosed = $state(false)
  let month = $state.raw<{ from: number; numbers: Month }>()
  let arranging = $state(false)

  $effect(() => {
    void today
    const span = monthShown(roughNow())
    month = undefined
    if (!span) return
    app.ask({ type: 'month', ...span }).then(
      (numbers) => (month = enough(numbers) ? { from: span.from, numbers } : undefined),
      () => {},
    )
  })

  function closeSteps() {
    stepsClosed = true
    heading?.focus()
    void app.ask({ type: 'closeFirstSteps' }).then(() => answered++, () => (stepsClosed = false))
  }

  // Anything that happens may have changed it, and so may midnight.
  $effect(() => {
    const project = workspace.project?.id
    const day = today
    void answered
    Promise.all([app.ask({ type: 'home' }), app.ask({ type: 'items', from: day, to: day, done: false })]).then(
      ([latest, things]) => {
        home = latest
        // A meal of the menu is no thing to do today.
        due = things.filter((one) => one.kind !== 'meal')
        remembered.write(KEPT, JSON.stringify([project, latest, day, due]))
      },
      () => {},
    )
  })

  function kept(): { home?: Home; due: Item[] } {
    try {
      const [project, latest, day, things] = JSON.parse(remembered.read(KEPT) ?? '[]') as [string?, Home?, string?, Item[]?]
      if (project !== workspace.project?.id) return { due: [] }
      return { home: latest, due: (day === dateOf(Date.now()) && things) || [] }
    } catch {
      return { due: [] }
    }
  }

  const bots = $derived(
    choosable(workspace.agents).filter((one) => !app.order.hidden?.includes(one.id) || app.stateOf(one.id) === 'waiting').toSorted((a, b) => Number(b.id === app.assistantId) - Number(a.id === app.assistantId)),
  )
  const main = $derived(bots[0])
  // On a phone the main bot is already at the top: the row is of the others, whoever waits first.
  const others = $derived(bots.slice(1).toSorted((a, b) => Number(app.stateOf(b.id) === 'waiting') - Number(app.stateOf(a.id) === 'waiting')))
  const busy = $derived(bots.filter((bot) => ['waiting', 'working', 'thinking'].includes(app.stateOf(bot.id))))
  // The main bot waits too while its question about the routines has no answer.
  const asksAway = $derived(home?.away !== undefined && main !== undefined && app.stateOf(main.id) !== 'waiting')
  const waiting = $derived(busy.filter((bot) => app.stateOf(bot.id) === 'waiting').length + Number(asksAway))
  const working = $derived(busy.filter((bot) => app.stateOf(bot.id) !== 'waiting' && !(asksAway && bot.id === main?.id)).length)
  const going = $derived((workspace.runs ?? []).filter((run) => run.state === 'running'))
  // Who works on a flow shown whole does not get a card of its own as well.
  const inFlows = $derived(new Set(going.flatMap((run) => underWay(run).map((step) => step.agentId))))
  const apart = $derived(busy.filter((bot) => !inFlows.has(bot.id) || app.stateOf(bot.id) === 'waiting'))
  const quiet = $derived(busy.length === 0 && workspace.requests.length === 0 && going.length === 0 && !home?.away)
  const several = $derived(app.participates && workspace.requests.filter((one) => together(one.approval)).length > 1)
  const hour = $derived(new Date(roughNow()).getHours())
  const greeting = $derived(t.homePage.greeting(hour, home?.callsMe || app.myName))
  const cards = $derived(arrangedCards(app.order.way?.home, standardOf(!wide.current && !narrow.current)))
  // Where there is a column at the side, each card stays in its own.
  const inMain = $derived(wide.current ? cards.filter((one) => !AT_THE_SIDE.includes(one)) : cards)

  // A request that leaves with the focus on it hands the focus to what took its place.
  $effect.pre(() => {
    void workspace.requests
    void home?.away
    const cards = [...(asking?.querySelectorAll('article, [data-waits]') ?? [])]
    const at = cards.findIndex((card) => card.contains(document.activeElement))
    if (at < 0) return
    void tick().then(() => {
      if (asking?.contains(document.activeElement)) return
      const left = asking?.querySelectorAll('article, [data-waits]') ?? []
      const card = left[Math.min(at, left.length - 1)]
      // Never on the button that allows: the next Enter would say yes to what was not read.
      const next = card?.querySelector<HTMLElement>('[data-safe]') ?? card?.querySelector('button')
      ;(next ?? heading)?.focus()
    })
  })

  function suggest(text: string) {
    app.newRequest = text
    field?.focus()
  }
</script>

{#snippet waits()}
  <div class="flex flex-none flex-col gap-3 empty:hidden" bind:this={asking}>
    {#await standIns() then { default: StandIns }}<StandIns />{/await}
    {#if home?.away && main}<AwayCard agent={main} away={home.away} first={workspace.requests.length === 0} />{/if}
    {#if several}
      {#await requestGroup() then { default: RequestGroup }}<RequestGroup requests={workspace.requests} />{/await}
    {/if}
    {#each workspace.requests as request, index (request.approval.id)}
      <RequestCard {request} first={index === 0} />
    {/each}
    {#if main && (home?.stopped || home?.help)}
      {#await helpCard() then { default: HelpCard }}
        {#if home.help}<HelpCard help={home.help} main={main.id} onanswered={() => answered++} />{/if}
        {#if home.stopped}<HelpCard stopped={home.stopped} main={main.id} onanswered={() => answered++} />{/if}
      {/await}
    {/if}
  </div>
{/snippet}

<!-- One card of the home screen, which the person may hide or put elsewhere. -->
{#snippet card(key: CardKey)}
  {#if key === 'flows'}
    {#each going as run (run.id)}
      <section class="flex flex-none flex-col gap-4 rounded-[26px] surface p-5 max-mid:gap-3 max-mid:rounded-[22px] max-mid:p-4" aria-label={run.name}>
        <header class="flex items-center gap-2">
          <h2 class="min-w-0 flex-1 truncate text-[calc(17px*var(--letters,1))] font-semibold max-mid:text-16">{run.name}</h2>
          {#if narrow.current}
            <IconButton icon={more.chevronRight} label={t.homePage.open} size={44} href={conversationHref(run.conversationId)} />
          {:else}
            <a class="finger flex h-10 items-center rounded-full surface px-4 font-medium" href={conversationHref(run.conversationId)}>{t.homePage.open}</a>
          {/if}
        </header>
        <Strip items={stripOf(run, (id) => app.agent(id), t.strip, workspace.live)} label={run.name} small={narrow.current} />
      </section>
    {/each}
  {:else if key === 'working'}
    {#if apart.length > 0}
      <ul class="grid flex-none gap-3 mid:grid-cols-2">
        {#each apart as agent (agent.id)}
          <li class="min-w-0"><WorkCard {workspace} {agent} /></li>
        {/each}
      </ul>
    {/if}
  {:else if key === 'today'}
    {#if due.length > 0}<Today {due} />{/if}
  {:else if key === 'firstSteps'}
    {#if home?.firstSteps && !stepsClosed && app.participates}
      {#await firstSteps() then { default: FirstSteps }}<FirstSteps steps={home.firstSteps} {workspace} onclose={closeSteps} />{/await}
    {/if}
  {:else if key === 'month'}
    {#if month && main}
      {#await monthCard() then { default: MonthCard }}<MonthCard month={month.numbers} from={month.from} {main} />{/await}
    {/if}
  {:else if key === 'week'}
    {#if home?.week && main}
      {#await weekCard() then { default: WeekCard }}<WeekCard week={home.week} onchange={app.participates ? () => suggest(t.offering.changeAsk) : undefined} />{/await}
    {/if}
  {:else if key === 'ready'}
    {#if home && home.ready.length > 0}
      <section class="flex flex-col gap-1 rounded-3xl surface p-4" aria-labelledby="ready">
        <h2 class="text-16 font-semibold" id="ready">{t.homePage.ready}</h2>
        {#each home.ready as one (one.conversationId)}
          {const agent = $derived(app.agent(one.agentId))}
          <a class="flex min-h-14 items-center gap-3" href={conversationHref(one.conversationId)}>
            {#if one.files}<IconTile icon={more.fileText} tone="yellow" size={40} />{:else}<Bot {agent} size={40} />{/if}
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate leading-5 font-semibold">{one.title}</span>
              <span class="truncate text-13 text-muted">{agent.name}, {since(one.at, roughNow())}</span>
            </span>
          </a>
        {/each}
      </section>
    {/if}
  {:else if key === 'coming'}
    {#if home && home.coming.length > 0}
      <section class="flex flex-col gap-1 rounded-3xl surface p-4" aria-labelledby="coming">
        <h2 class="text-16 font-semibold" id="coming">{t.homePage.coming}</h2>
        {#each home.coming as one (`${one.agentId}${one.name}`)}
          <a class="flex min-h-11 items-center gap-2.5 py-1" href={ROUTINES}>
            <Bot agent={app.agent(one.agentId)} size={32} />
            <span class="min-w-0 flex-1 truncate font-medium">{one.name}</span>
            <span class="flex-none text-13 text-muted tabular-nums">{comingIn(one.at, roughNow())}</span>
          </a>
        {/each}
      </section>
    {/if}
  {:else if key === 'canDo'}
    {#if quiet && bots.length > 0}
      <section class="flex flex-col gap-1" aria-labelledby="can">
        <h2 class="text-16 font-semibold" id="can">{t.homePage.canDo}</h2>
        {#each bots as bot (bot.id)}
          <a class="flex min-h-14 items-center gap-3" href={newConversationHref(bot.id)}>
            <Bot agent={bot} size={40} />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="leading-5 font-semibold">{bot.name}</span>
              <span class="truncate text-13 text-muted">{bot.role}</span>
            </span>
          </a>
        {/each}
      </section>
    {/if}
  {/if}
{/snippet}

<div class="home-page flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full">
  <main class="flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
    <div class="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-8 py-7 max-mid:gap-4 max-mid:px-4 max-mid:py-3">
      <header class="flex items-center gap-4.5 max-mid:gap-3">
        {#if main}<Bot agent={main} size={narrow.current ? 60 : 84} state={app.stateOf(main.id)} />{/if}
        <div class="min-w-0 flex-1">
          <h1 class="text-[calc(32px*var(--letters,1))] leading-10 font-semibold text-balance max-mid:text-[calc(24px*var(--letters,1))] max-mid:leading-[30px]" tabindex="-1" bind:this={heading}>{greeting}</h1>
          <p class="text-16 text-muted max-mid:text-15" role="status">{t.homePage.summary(narrow.current && waiting > 0 ? 0 : working, waiting)}</p>
        </div>
        <span class="flex flex-none self-start">
          <RowMenu label={t.arrangeHome.more} items={[{ name: t.arrangeHome.arrange, chosen: () => (arranging = true) }]} />
        </span>
      </header>

      {#if !main}
        <NoBot />
        {#if app.owns && workspace.anywhere?.joined}
          {#await restoreCard() then { default: RestoreCard }}<RestoreCard />{/await}
        {/if}
      {/if}

      {#if narrow.current}
        <ul class="flex flex-none gap-3 overflow-x-auto" aria-label={t.yourBots}>
          {#each others as bot (bot.id)}
            <li>
              <a class="flex w-15 flex-col items-center gap-1 text-13" href={newConversationHref(bot.id)}>
                <Bot agent={bot} size={52} state={app.stateOf(bot.id)} />
                <span class="w-full truncate text-center">{bot.name}</span>
              </a>
            </li>
          {/each}
        </ul>
      {:else if app.participates && main}
        <AskBox who={main.id} bind:field />
      {/if}

      <!-- A phone has no room for them over what waits and what goes on. -->
      {#if app.participates && main && (!narrow.current || quiet)}
        <ul class="flex flex-none flex-wrap gap-2">
          {#each t.homePage.suggestions as one, index (one)}
            <li>
              <button type="button" class="flex h-11 items-center gap-2 rounded-full surface px-4 font-medium" onclick={() => suggest(one)}>
                <Icon name={SUGGESTED[index] ?? 'sparkle'} size={16} class="text-muted" />{one}
              </button>
            </li>
          {/each}
        </ul>
      {/if}

      {#if !wide.current}{@render waits()}{/if}
      {#each inMain as key (key)}{@render card(key)}{/each}
    </div>
    {#if narrow.current && app.participates && main}
      <div class="flex-none px-4 pt-2"><AskBox who={main.id} bind:field /></div>
    {/if}
  </main>
  {#if narrow.current}<Tabs />{/if}
</div>

{#if arranging}
  {#await arrangeHome() then { default: ArrangeHome }}<ArrangeHome onclose={() => (arranging = false)} />{/await}
{/if}

{#if wide.current}
  <aside class="flex min-h-0 w-81 flex-none flex-col gap-3 overflow-y-auto">
    {@render waits()}
    {#each cards.filter((one) => AT_THE_SIDE.includes(one)) as key (key)}{@render card(key)}{/each}
  </aside>
{/if}
